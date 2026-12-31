//! 7z/LZMA2, including standard 7-Zip numbered volumes. The engine owns
//! staging and publication; all extracted bytes pass through its shared Sink.
mod repeat;
mod solid;
mod text;
mod volumes;

use anyhow::{Context as _, Result, anyhow, ensure};
use sevenz_rust2::{
    Archive, ArchiveEntry, ArchiveWriter, BlockDecoder, EncoderConfiguration, EncoderMethod, Error,
    Password, SourceReader,
    encoder_options::{AesEncoderOptions, DeltaOptions, Lzma2Options},
};
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read};
use std::path::Path;
use zipbase::probe::{Packing, packing};
use zipbase::{Context, Level, Options, Sink, Source};

const BUFFER: usize = 256 << 10;
const MAX_BLOCK: u64 = 256 << 20;
const MAX_ENTRIES: usize = 4096;
// Limit the header with its parsed metadata and each individual decoder
// dictionary. The engine separately limits output bytes and file count.
const MEMORY_KIB: usize = 512 * 1024;

/// Open on the first read, release at EOF. A solid block can contain many
/// more files than the process file descriptor limit.
struct LazyInput<'a> {
    source: &'a Source,
    ctx: &'a Context,
    input: Option<BufReader<File>>,
    remaining: u64,
}

impl Read for LazyInput<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.ctx.check().map_err(io::Error::other)?;
        if buf.is_empty() || self.remaining == 0 {
            return Ok(0);
        }
        if self.input.is_none() {
            let file = volumes::regular(&self.source.path)?;
            if file.metadata()?.len() != self.remaining {
                return Err(io::Error::other(
                    "A forrásfájl mérete időközben megváltozott.",
                ));
            }
            self.input = Some(BufReader::with_capacity(
                BUFFER.min(self.remaining as usize),
                file,
            ));
        }
        let count = buf.len().min(self.remaining as usize);
        let n = self.input.as_mut().unwrap().read(&mut buf[..count])?;
        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "A forrásfájl megrövidült.",
            ));
        }
        self.ctx.progress(n as u64);
        self.remaining -= n as u64;
        if self.remaining == 0 {
            self.input = None
        }
        Ok(n)
    }
}

fn methods(
    level: Level,
    size: u64,
    entries: usize,
    kind: Packing,
    aes: Option<&AesEncoderOptions>,
    ctx: &Context,
) -> Vec<EncoderConfiguration> {
    // Limit simultaneous large dictionaries, independently of machine CPU count.
    let small = size / (entries.max(1) as u64) < 256 * 1024;
    let (preset, dict, chunk, max_threads) = match level {
        Level::Fast => (1, 1 << 20, 4 << 20, 16),
        Level::Balanced if small => (4, 4 << 20, 4 << 20, 16),
        Level::Balanced if matches!(kind, Packing::Delta(_)) => (1, 1 << 20, 1 << 20, 4),
        Level::Balanced if kind == Packing::Mixed => (3, 4 << 20, 4 << 20, 16),
        Level::Balanced => (3, 4 << 20, 16 << 20, 16),
        Level::Strong => (8, 32 << 20, 64 << 20, 4),
    };
    let threads = ctx
        .threads()
        .min(max_threads)
        .min(size.div_ceil(chunk) as usize);
    let mut lzma = if threads > 1 {
        Lzma2Options::from_level_mt(preset, threads as u32, chunk)
    } else {
        Lzma2Options::from_level(preset)
    };
    lzma.set_dictionary_size(size.clamp(4096, dict).next_power_of_two() as u32);
    if level == Level::Balanced && small {
        lzma.set_nice_len(32);
    }
    lzma.set_cancellation(ctx.cancel_flag());
    let mut methods = Vec::with_capacity(2);
    if let Some(aes) = aes {
        methods.push(aes.clone().into())
    }
    methods.push(lzma.into());
    methods
}

pub fn create(out: &Path, sources: &[Source], opts: &Options, ctx: &Context) -> Result<()> {
    ctx.check()?;
    ensure!(
        opts.password.as_deref() != Some(""),
        "A jelszó nem lehet üres."
    );
    let aes = opts
        .password
        .as_deref()
        .map(|p| AesEncoderOptions::new(Password::new(p)));
    let plan = packing(sources, opts.level, ctx, opts.format)?;
    let output = volumes::Output::new(out, opts.volume)?;
    if opts.level == Level::Balanced
        && aes.is_none()
        && opts.volume.is_none()
        && let Some(batch) = text::plan(sources, &plan)
    {
        return text::create(output, batch, ctx).context("A 7z-adatblokk írása sikertelen.");
    }
    let mut writer = ArchiveWriter::new(BufWriter::with_capacity(BUFFER, output))
        .context("A 7z-író előkészítése sikertelen.")?;
    // Applies to the encrypted header even for an archive of only empty files.
    writer.set_content_methods(methods(
        opts.level,
        0,
        0,
        Packing::Compress,
        aes.as_ref(),
        ctx,
    ));
    writer.set_encrypt_header(aes.is_some());
    for src in sources.iter().filter(|s| s.is_dir || s.size == 0) {
        ctx.check()?;
        let meta = src.path.symlink_metadata()?;
        ensure!(
            if src.is_dir {
                meta.is_dir()
            } else {
                meta.is_file() && meta.len() == 0
            },
            "A forrás megváltozott: {}",
            src.name
        );
        let entry = ArchiveEntry::from_path(&src.path, src.name.clone());
        writer
            .push_archive_entry(entry, None::<File>)
            .context("Az üres elem rögzítése sikertelen.")?;
    }

    // Keep small files together for throughput. Each larger file streams
    // directly into the encoder instead of being copied to a temporary buffer.
    let mut compress = Vec::new();
    let mut store = Vec::new();
    for (src, kind) in sources.iter().zip(plan) {
        ctx.check()?;
        if src.is_dir || src.size == 0 {
            continue;
        }
        if matches!(kind, Packing::Store(_)) {
            store.push((src, kind));
        } else {
            compress.push((src, kind));
        }
    }
    // A filter applies to a whole solid block. Keep unlike strides separate.
    let stride = |kind: Packing| match kind {
        Packing::Delta(d) => d,
        _ => 0,
    };
    if compress.iter().any(|&(_, kind)| stride(kind) != 0) {
        compress.sort_by_key(|&(_, kind)| stride(kind));
    }
    for (group, copy_only) in [(compress, false), (store, true)] {
        let mut files = group.into_iter().peekable();
        while let Some(&(_, first)) = files.peek() {
            let mut size = 0u64;
            let mut entries = Vec::new();
            let mut readers = Vec::new();
            let mut profile = first;
            while let Some(&(src, kind)) = files.peek() {
                ctx.check()?;
                if !entries.is_empty()
                    && (stride(kind) != stride(first)
                        || entries.len() >= MAX_ENTRIES
                        || size.saturating_add(src.size) > MAX_BLOCK)
                {
                    break;
                }
                files.next();
                if kind == Packing::Mixed {
                    profile = kind;
                }
                size += src.size;
                let entry = ArchiveEntry::from_path(&src.path, src.name.clone());
                ensure!(
                    !entry.is_directory,
                    "A forrásfájl megváltozott: {}",
                    src.name
                );
                entries.push(entry);
                readers.push(SourceReader::new(LazyInput {
                    source: src,
                    ctx,
                    input: None,
                    remaining: src.size,
                }));
            }
            if copy_only {
                // Storing incompressible bytes must never disable password protection.
                let method = match aes.as_ref() {
                    Some(key) => key.clone().into(),
                    None => EncoderMethod::COPY.into(),
                };
                writer.set_content_methods(vec![method]);
            } else {
                let mut chain =
                    methods(opts.level, size, entries.len(), profile, aes.as_ref(), ctx);
                if let Packing::Delta(d) = first {
                    chain.push(DeltaOptions::from_distance(d.into()).into());
                }
                writer.set_content_methods(chain);
            }
            if let Err(e) = writer.push_archive_entries(entries, readers) {
                ctx.check()?;
                return Err(e).context("A 7z-adatblokk írása sikertelen.");
            }
        }
    }
    ctx.check()?;
    writer
        .finish()
        .context("A 7z-archívum lezárása sikertelen.")?;
    ctx.check()
}

fn validate(file: &ArchiveEntry) -> Result<()> {
    // 7-Zip puts a Unix mode in the high word of the attributes. A reparse
    // point or anti-item must never become an output file or a delete request.
    let mode = (file.windows_attributes >> 16) & 0o170000;
    ensure!(
        !file.is_anti_item
            && file.windows_attributes & 0x400 == 0
            && matches!(mode, 0 | 0o040000 | 0o100000)
            && (!file.is_directory || (!file.has_stream && file.size == 0)),
        "Nem támogatott 7z-bejegyzés: {}",
        file.name
    );
    Ok(())
}

fn archive_error(e: Error) -> anyhow::Error {
    let message = match &e {
        Error::PasswordRequired => "A 7z megnyitásához jelszó szükséges.",
        Error::MaybeBadPassword(_) => "Hibás jelszó vagy sérült 7z-archívum.",
        Error::MaxMemLimited { .. } => "A 7z-fájl meghaladja a memóriahatárt.",
        Error::UnsupportedCompressionMethod(_) | Error::Unsupported(_) => {
            "Nem támogatott 7z-kódolás."
        }
        Error::ChecksumVerificationFailed | Error::NextHeaderCrcMismatch => {
            "Sérült 7z-archívum, hibás ellenőrző összeg."
        }
        _ => "Nem olvasható a 7z-archívum.",
    };
    anyhow!(e).context(message)
}

/// Keep decoder failures separate from destination errors (e.g. disk full).
struct Decoded<'a> {
    input: &'a mut dyn Read,
    ctx: &'a Context,
    encrypted: bool,
}

impl Read for Decoded<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.ctx.check().map_err(io::Error::other)?;
        self.input.read(buf).map_err(|error| {
            let message = if self.encrypted {
                "Hibás jelszó vagy sérült 7z-archívum."
            } else {
                "Nem olvasható vagy sérült a 7z-adatblokk."
            };
            io::Error::other(anyhow!(error).context(message))
        })
    }
}

pub fn read(input: &Path, password: Option<&str>, sink: &mut Sink<'_>) -> Result<()> {
    sink.check()?;
    let ctx = sink.context().clone();
    let mut source = BufReader::with_capacity(BUFFER, volumes::Input::new(input, &ctx)?);
    let pass = password.map(Password::new).unwrap_or_default();
    let archive =
        Archive::read_with_memory_limit(&mut source, &pass, MEMORY_KIB).map_err(archive_error)?;
    let listing = sink.listing();
    for (i, file) in archive.files.iter().enumerate() {
        sink.check()?;
        validate(file)?;
        if listing || !file.has_stream {
            sink.begin(&file.name, file.is_directory, Some(file.size))?;
        } else if pass.is_empty() && archive.is_file_encrypted(i) && sink.wants(&file.name) {
            return Err(archive_error(Error::PasswordRequired));
        }
    }
    if listing {
        return Ok(());
    }

    if pass.is_empty() && solid::eligible(&archive, sink) {
        return solid::extract(&mut source, &archive, sink);
    }
    for index in 0..archive.blocks.len() {
        sink.check()?;
        let block = BlockDecoder::new(1, index, &archive, &pass, &mut source);
        let entries = block.entries();
        let needed = entries
            .iter()
            .rposition(|e| e.has_stream && sink.wants(&e.name))
            .map_or(0, |last| last + 1);
        // Register metadata with the sink even for skipped streams. Never
        // decode a whole block just because it follows an extracted member.
        for e in entries[needed..].iter().filter(|e| e.has_stream) {
            sink.begin(&e.name, false, Some(e.size))?;
        }
        if needed == 0 {
            continue;
        }
        let encrypted = archive.is_file_encrypted(archive.stream_map.block_first_file_index[index]);
        let mut left = needed;
        let mut failure = None;
        let result = block.for_each_entries(&mut |file, reader| {
            if left == 0 {
                return Ok(false);
            }
            left -= 1;
            let mut entry = || -> Result<()> {
                if !file.has_stream {
                    return Ok(());
                }
                let mut decoded = Decoded {
                    input: reader,
                    ctx: &ctx,
                    encrypted,
                };
                if sink.begin(&file.name, false, Some(file.size))? {
                    sink.copy(&mut decoded)?;
                } else {
                    // A solid stream requires its prefix. Keep cancellation
                    // responsive even for very large unselected members.
                    io::copy(&mut decoded, &mut io::sink())?;
                }
                Ok(())
            };
            if let Err(e) = entry() {
                failure = Some(e);
                return Ok(false);
            }
            Ok(true)
        });
        ctx.check()?;
        if let Some(e) = failure {
            return Err(e);
        }
        result.map_err(archive_error)?;
    }
    Ok(())
}
