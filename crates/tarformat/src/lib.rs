//! Streaming TAR and standalone compression. All extracted bytes go through Sink.
use anyhow::{Context as _, Result, bail, ensure};
use bzip2::{bufread::MultiBzDecoder, write::BzEncoder};
use flate2::{GzBuilder, bufread::MultiGzDecoder};
use lzma_rust2::{XzOptions, XzReader, XzWriter, XzWriterMt};
use std::cell::Cell;
use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Cursor, Read, Write};
use std::path::Path;
use std::time::UNIX_EPOCH;
use zipbase::{Context, Format, Level, Options, Sink, Source};

const BUFFER: usize = 256 * 1024;
const BLOCK: usize = 512;

fn open_source(source: &Source) -> Result<io::Take<File>> {
    ensure!(
        source.path.symlink_metadata()?.is_file(),
        "A forrás nem szabályos fájl: {}",
        source.name
    );
    let file = File::open(&source.path)?;
    let meta = file.metadata()?;
    ensure!(
        meta.is_file() && meta.len() == source.size,
        "A forrás megváltozott: {}",
        source.name
    );
    // Detect a file growing during compression without chasing appended
    // bytes indefinitely (for instance in an actively written log).
    Ok(file.take(source.size.saturating_add(1)))
}

struct Progress<'a> {
    file: BufReader<io::Take<File>>,
    ctx: &'a Context,
    count: u64,
}

impl Read for Progress<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.ctx.check().map_err(io::Error::other)?;
        let n = self.file.read(buf)?;
        self.ctx.progress(n as u64);
        self.count += n as u64;
        Ok(n)
    }
}

fn write_tar(out: &mut dyn Write, sources: &[Source], ctx: &Context) -> Result<()> {
    // TAR can emit many short header writes. Batch these before compression.
    let mut buffer = BufWriter::with_capacity(BUFFER, out);
    let mut archive = tar::Builder::new(&mut buffer);
    for source in sources {
        ctx.check()?;
        let meta = source.path.symlink_metadata()?;
        let mut header = tar::Header::new_gnu();
        let mtime = meta
            .modified()?
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        header.set_mtime(mtime.as_secs());
        header.set_uid(0);
        header.set_gid(0);
        if source.is_dir {
            ensure!(meta.is_dir(), "A mappa megváltozott: {}", source.name);
            header.set_entry_type(tar::EntryType::Directory);
            header.set_mode(0o755);
            header.set_size(0);
            archive.append_data(&mut header, &source.name, io::empty())?;
        } else {
            header.set_entry_type(tar::EntryType::Regular);
            header.set_mode(0o644);
            header.set_size(source.size);
            let mut reader = Progress {
                // tar-rs copies through dyn Read in short reads. Batch file I/O
                // without buffering an entire member or hiding size changes.
                file: BufReader::with_capacity(
                    (source.size as usize).clamp(1, BUFFER),
                    open_source(source)?,
                ),
                ctx,
                count: 0,
            };
            archive.append_data(&mut header, &source.name, &mut reader)?;
            ensure!(
                reader.count == source.size,
                "A fájl mérete megváltozott: {}",
                source.name
            );
        }
    }
    archive.into_inner()?.flush()?;
    Ok(())
}

pub fn create(out: &Path, sources: &[Source], opts: &Options, ctx: &Context) -> Result<()> {
    ctx.check()?;
    ensure!(
        opts.password.is_none(),
        "Ehhez a formátumhoz nem választható jelszó."
    );
    ensure!(
        opts.volume.is_none(),
        "A formátum nem támogat több kötetet."
    );
    ensure!(!sources.is_empty(), "Nincs kijelölt fájl.");
    if opts.format.single() {
        ensure!(
            sources.len() == 1 && !sources[0].is_dir,
            "Ehhez a formátumhoz egyetlen fájl választható. Több elemhez használjon TAR-csomagot."
        );
    }
    let encode = |out: &mut dyn Write| -> Result<()> {
        if opts.format.single() {
            let item = &sources[0];
            let n = ctx.copy(&mut open_source(item)?, out)?;
            ensure!(n == item.size, "A fájl mérete megváltozott: {}", item.name);
            Ok(())
        } else {
            write_tar(out, sources, ctx)
        }
    };
    let level = match opts.level {
        Level::Fast => 1,
        Level::Balanced => 6,
        Level::Strong => 9,
    };
    let mut target = BufWriter::with_capacity(BUFFER, File::create_new(out)?);
    match opts.format {
        Format::Tar => encode(target.get_mut())?,
        Format::Gz | Format::TarGz => {
            let mut gz = GzBuilder::new();
            if opts.format == Format::Gz {
                let name = Path::new(&sources[0].name)
                    .file_name()
                    .context("Hiányzó fájlnév.")?;
                ensure!(
                    !name.as_encoded_bytes().contains(&0),
                    "Érvénytelen fájlnév."
                );
                gz = gz.filename(name.as_encoded_bytes());
            }
            let mut writer = gz.write(&mut target, flate2::Compression::new(level));
            encode(&mut writer)?;
            writer.finish()?;
        }
        Format::Bz2 | Format::TarBz2 => {
            let mut writer = BzEncoder::new(&mut target, bzip2::Compression::new(level));
            encode(&mut writer)?;
            writer.finish()?;
        }
        Format::Xz | Format::TarXz => {
            let mut options = XzOptions::with_preset(level);
            let bytes = sources
                .iter()
                .fold(0u64, |n, source| n.saturating_add(source.size));
            // Avoid a dictionary larger than the useful input on small jobs.
            let useful = bytes.clamp(64 << 10, 64 << 20).next_power_of_two() as u32;
            options.lzma_options.dict_size = options.lzma_options.dict_size.min(useful);
            // A worker can take several times its dictionary size. Cap the
            // number of in-flight buffers, especially at the highest preset.
            let (block_size, cap) = match opts.level {
                Level::Fast => (4 << 20, 6),
                Level::Balanced => (16 << 20, 4),
                Level::Strong => (64 << 20, 2),
            };
            let workers = ctx.threads().min(cap).min((bytes / block_size) as usize);
            if workers > 1 {
                options.set_block_size(std::num::NonZeroU64::new(block_size));
                let mut writer = XzWriterMt::new(&mut target, options, workers as u32)?;
                writer.set_cancellation(ctx.cancel_flag())?;
                encode(&mut writer)?;
                writer.finish()?;
            } else {
                let mut writer = XzWriter::new(&mut target, options)?;
                encode(&mut writer)?;
                writer.finish()?;
            }
        }
        Format::Zst | Format::TarZst => {
            let options = zstandard::EncoderOptions {
                compression_level: match opts.level {
                    Level::Fast => zstandard::CompressionLevel::FASTEST,
                    Level::Balanced => zstandard::CompressionLevel::DEFAULT,
                    Level::Strong => zstandard::CompressionLevel::BETTER,
                },
                checksum: true,
                pledged_src_size: opts.format.single().then_some(sources[0].size),
                ..Default::default()
            };
            let mut writer = zstandard::io::Writer::with_options(&mut target, options)?;
            encode(&mut writer)?;
            writer.finish()?;
        }
        _ => bail!("A kiválasztott formátum nem TAR vagy önálló tömörítés."),
    }
    target.flush()?;
    ctx.check()
}

// Limit each compressed Zstandard refill: Reader buffers the expanded result
// of one input chunk, which can be much larger than the requested output.
struct ZstdInput<R>(R);
impl<R: Read> Read for ZstdInput<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = buf.len().min(1024);
        self.0.read(&mut buf[..n])
    }
}

fn is_tar_header(bytes: &[u8]) -> bool {
    if bytes.len() < BLOCK {
        return false;
    }
    let hdr = tar::Header::from_byte_slice(&bytes[..BLOCK]);
    let sum = bytes[..148]
        .iter()
        .chain(&bytes[156..BLOCK])
        .map(|&v| u32::from(v))
        .sum::<u32>()
        + 8 * 32;
    hdr.cksum().is_ok_and(|v| v == sum) && hdr.entry_size().is_ok()
}

// Metadata is collected by tar-rs before an entry is returned. Bound only
// bytes consumed while parsing one set of headers, not a regular file body.
struct TarInput<'a, R> {
    data: R,
    budget: &'a Cell<usize>,
    ctx: &'a Context,
}

impl<R: Read> Read for TarInput<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.ctx.check().map_err(io::Error::other)?;
        let max = self.budget.get().min(buf.len());
        if max == 0 && !buf.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Túl nagy TAR-fejléc.",
            ));
        }
        let n = self.data.read(&mut buf[..max])?;
        self.budget.set(self.budget.get() - n);
        Ok(n)
    }
}

fn unpack_tar(data: impl Read, sink: &mut Sink<'_>) -> Result<()> {
    let budget = Cell::new(0);
    let ctx = sink.context().clone();
    let mut archive = tar::Archive::new(TarInput {
        data,
        budget: &budget,
        ctx: &ctx,
    });
    let mut entries = archive.entries()?;
    const HEADER_LIMIT: usize = 8 * 1024 * 1024;
    loop {
        budget.set(HEADER_LIMIT);
        let Some(entry) = entries.next() else {
            ensure!(
                HEADER_LIMIT - budget.get() >= BLOCK,
                "Hiányzik a TAR lezárása."
            );
            break;
        };
        let mut entry = entry.context("Hibás vagy hiányos TAR-fejléc.")?;
        budget.set(usize::MAX);
        let kind = entry.header().entry_type();
        let size = entry.size();
        if kind.is_pax_global_extensions() {
            ensure!(size <= HEADER_LIMIT as u64, "Túl nagy TAR-fejléc.");
            io::copy(&mut entry, &mut io::sink())?;
            continue;
        }
        ensure!(
            kind.is_file() || kind.is_dir() || kind.is_gnu_sparse(),
            "A TAR hivatkozást vagy különleges fájlt tartalmaz."
        );
        let name = String::from_utf8(entry.path_bytes().into_owned())
            .context("Érvénytelen TAR-fájlnév.")?;
        let name = name.trim_start_matches("./");
        let dir = kind.is_dir();
        ensure!(!dir || size == 0, "A TAR-mappa adatokkal rendelkezik.");
        if dir && (name.is_empty() || name == ".") {
            continue;
        }
        let take = sink.begin(name.trim_end_matches('/'), dir, Some(size))?;
        let n = if take {
            sink.copy(&mut entry)?
        } else {
            io::copy(&mut entry, &mut io::sink())?
        };
        ensure!(n == size, "Csonka bejegyzés: {name}");
    }
    // tar-rs stops on the first zero block. Drain the decoder to validate
    // trailers and checksums, and accept only zero padding after this point.
    budget.set(usize::MAX);
    let mut reader = archive.into_inner();
    let mut pad = [0; 8192];
    let mut pad_bytes = 0u64;
    loop {
        let n = reader
            .read(&mut pad)
            .context("Hibás tömörített adatfolyam.")?;
        if n == 0 {
            break;
        }
        ensure!(
            pad[..n].iter().all(|&b| b == 0),
            "Váratlan adat a TAR végén."
        );
        pad_bytes += n as u64;
    }
    // POSIX TAR terminates with two complete zero blocks. The iterator
    // consumed the first one; a partial second block indicates truncation.
    ensure!(
        pad_bytes >= BLOCK as u64 && pad_bytes.is_multiple_of(BLOCK as u64),
        "Hiányos a TAR lezárása."
    );
    Ok(())
}

pub fn read(input: &Path, _password: Option<&str>, sink: &mut Sink<'_>) -> Result<()> {
    sink.check()?;
    let mut src = BufReader::with_capacity(BUFFER, File::open(input)?);
    let magic = src.fill_buf()?;
    let basename = input
        .file_name()
        .and_then(|s| s.to_str())
        .context("Érvénytelen fájlnév.")?;
    let mut name = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("adat")
        .to_string();
    let mut decoder: Box<dyn Read> = match magic {
        [0x1f, 0x8b, ..] => {
            let decoder = MultiGzDecoder::new(src);
            if let Some(raw) = decoder.header().and_then(|h| h.filename())
                && let Ok(original) = std::str::from_utf8(raw)
                && !original.is_empty()
                && original != "."
                && original != ".."
                && !original.contains(['/', '\\'])
            {
                name = original.to_string();
            }
            Box::new(decoder)
        }
        [b'B', b'Z', b'h', ..] => Box::new(MultiBzDecoder::new(src)),
        [0xfd, b'7', b'z', b'X', b'Z', 0x00, ..] => {
            Box::new(XzReader::new_mem_limit(src, true, 256 * 1024))
        }
        [0x28, 0xb5, 0x2f, 0xfd, ..] | [0x50..=0x5f, 0x2a, 0x4d, 0x18, ..] => {
            Box::new(zstandard::io::Reader::new(ZstdInput(src)))
        }
        _ => return unpack_tar(src, sink),
    };
    // Read exactly one header where available, including on short decoder reads.
    let mut prefix = [0u8; BLOCK];
    let mut n = 0;
    while n < BLOCK {
        sink.check()?;
        let got = decoder
            .read(&mut prefix[n..])
            .context("Sérült a tömörített adatfolyam.")?;
        if got == 0 {
            break;
        }
        n += got;
    }
    let lower = basename.to_ascii_lowercase();
    let marked_tar = [
        ".tar", ".tar.gz", ".tgz", ".tar.xz", ".txz", ".tar.bz2", ".tbz", ".tbz2", ".tar.zst",
        ".tzst",
    ]
    .iter()
    .any(|suffix| lower.ends_with(suffix));
    let mut data = Cursor::new(&prefix[..n]).chain(decoder);
    if marked_tar || is_tar_header(&prefix[..n]) {
        return unpack_tar(BufReader::with_capacity(BUFFER, data), sink);
    }
    if sink.begin(&name, false, None)? {
        sink.copy(&mut data)
            .context("Nem sikerült kibontani a tömörített fájlt.")?;
    }
    Ok(())
}
