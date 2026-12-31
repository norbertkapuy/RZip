//! ZIP and ZIP64. zip-rs owns headers, encryption and the streaming writer.
//! The volume layer changes record locations, never the payload.
mod deflate;
mod inflate;
mod volumes;

use anyhow::{Context as _, Result, bail, ensure};
use rayon::prelude::*;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{AesMode, CompressionMethod, ZipArchive, ZipWriter};
use zipbase::{Context, Level, Options, Sink, Source};

fn open_regular(path: &Path) -> std::io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    // Archive siblings are discovered by name, not explicitly chosen by the user.
    let f = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    if !f.metadata()?.is_file() {
        return Err(std::io::Error::other("Nem közönséges fájl."));
    }
    Ok(f)
}

fn file_options(item: &Source, level: Level) -> SimpleFileOptions {
    let level = match level {
        Level::Fast => 1,
        Level::Balanced => 6,
        Level::Strong => 9,
    };
    SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .compression_level(Some(level))
        // Reserve ZIP64 size fields for incompressible inputs near 4 GiB.
        .large_file(item.size >= u32::MAX as u64 - 16 * 1024 * 1024)
}

fn source_file(s: &Source, ctx: &Context) -> Result<File> {
    ctx.check()?;
    open_regular(&s.path).with_context(|| format!("Nem olvasható a fájl: {}", s.name))
}

fn copy_source(s: &Source, file: File, out: &mut impl Write, ctx: &Context) -> Result<()> {
    let mut input = file.take(s.size.saturating_add(1));
    let n = ctx.copy(&mut input, out)?;
    ensure!(
        n == s.size,
        "A fájl mérete időközben megváltozott: {}",
        s.name
    );
    Ok(())
}

fn workers(ctx: &Context) -> Result<&'static rayon::ThreadPool> {
    static WORKERS: std::sync::OnceLock<Result<rayon::ThreadPool, rayon::ThreadPoolBuildError>> =
        std::sync::OnceLock::new();
    WORKERS
        .get_or_init(|| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(ctx.threads())
                .build()
        })
        .as_ref()
        .map_err(|e| anyhow::anyhow!("A ZIP feldolgozószálai nem indíthatók: {e}"))
}

fn write_zip(out: &File, mut items: &[Source], opts: &Options, ctx: &Context) -> Result<()> {
    let mut zip = ZipWriter::new(BufWriter::with_capacity(256 * 1024, out));
    while let Some(item) = items.first() {
        ctx.check()?;
        if item.is_dir {
            zip.add_directory(&item.name, SimpleFileOptions::default())?;
            items = &items[1..];
            continue;
        }
        // Builders keep compressed bytes in memory. Bound both retained bytes
        // and record count. Preserve input order regardless of thread scheduling.
        let mut bytes = 0;
        let mut count = 0;
        if opts.password.is_none() {
            // Reserve room for the second buffer used during whole-member encoding.
            let budget = if opts.level == Level::Fast {
                48 << 20
            } else {
                32 << 20
            };
            for s in items.iter().take(512) {
                if s.is_dir || s.size > 8 << 20 || bytes + s.size > budget {
                    break;
                }
                bytes += s.size;
                count += 1;
            }
        }
        if count > 1 {
            // Share the bounded worker budget between batches and independent parts.
            let pool = workers(ctx)?;
            let group = pool.install(|| {
                items[..count]
                    .par_iter()
                    .map_init(|| None, |enc, s| deflate::prepare(s, opts.level, ctx, enc))
                    .collect::<Result<Vec<_>>>()
            })?;
            for (s, prepared) in items.iter().zip(group) {
                ctx.check()?;
                prepared.append(&mut zip, &s.name)?;
            }
            items = &items[count..];
            continue;
        }
        let file = source_file(item, ctx)?;
        if opts.password.is_none() && deflate::selected(item, opts.level, &file)? {
            deflate::encode(item, opts.level, file, ctx, &mut None)?
                .append(&mut zip, &item.name)?;
            items = &items[1..];
            continue;
        }
        let options = file_options(item, opts.level);
        if let Some(password) = &opts.password {
            zip.start_file(
                &item.name,
                options.with_aes_encryption(AesMode::Aes256, password),
            )?;
        } else {
            zip.start_file(&item.name, options)?;
        }
        copy_source(item, file, &mut zip, ctx)?;
        items = &items[1..];
    }
    zip.finish()?.flush()?;
    ctx.check()
}

pub fn create(out: &Path, sources: &[Source], opts: &Options, ctx: &Context) -> Result<()> {
    ctx.check()?;
    ensure!(
        opts.password.as_deref() != Some(""),
        "A ZIP-jelszó nem lehet üres."
    );
    if let Some(limit) = opts.volume {
        ensure!(
            (65536..=u32::MAX as u64).contains(&limit),
            "A ZIP-kötet mérete 64 KiB és 4 294 967 295 bájt közé essen."
        );
        let parent = out.parent().context("Hiányzik a ZIP célmappája.")?;
        let temp = tempfile::NamedTempFile::new_in(parent)?;
        write_zip(temp.as_file(), sources, opts, ctx)?;
        if temp.as_file().metadata()?.len() <= limit {
            temp.persist_noclobber(out)?;
            return Ok(());
        }
        volumes::split(temp.as_file(), out, limit, ctx)
    } else {
        write_zip(&File::create_new(out)?, sources, opts, ctx)
    }
}

fn unpack(
    input: impl Read + Seek + Send,
    password: Option<&str>,
    sink: &mut Sink<'_>,
) -> Result<()> {
    let mut archive =
        ZipArchive::new(BufReader::new(input)).context("A ZIP-archívum sérült vagy hiányos.")?;
    ensure!(!archive.has_duplicate_names(), "Ismétlődő név a ZIP-ben.");
    let mut inflater = None;
    for i in 0..archive.len() {
        sink.check()?;
        let meta = archive.by_index_data(i)?;
        let name = meta.name()?;
        let kind = meta.unix_mode().unwrap_or(0) & 0o170000;
        ensure!(
            !meta.is_symlink() && matches!(kind, 0 | 0o040000 | 0o100000),
            "Nem támogatott ZIP-fájltípus: {name}"
        );
        let directory = meta.is_dir();
        ensure!(!directory || meta.size() == 0, "Sérült ZIP-mappa: {name}");
        let name = if directory {
            name.trim_end_matches('/')
        } else {
            name.as_ref()
        };
        if !sink.begin(name, directory, Some(meta.size()))? {
            continue;
        }
        let encrypted = meta.encrypted();
        if !encrypted
            && meta.compression() == CompressionMethod::Deflated
            && meta.size() >= 16 * 1024
        {
            let crc = meta.crc32();
            let size = meta.size();
            let raw = archive
                .by_index_raw(i)
                .context("Sérült vagy nem támogatott ZIP-bejegyzés.")?;
            ensure!(
                !raw.extra_data_fields()
                    .any(|field| matches!(field, zip::ExtraField::AeXEncryption(_))),
                "Érvénytelen ZIP-titkosítás."
            );
            inflater
                .get_or_insert_with(inflate::Inflater::new)
                .decode(raw, size, crc, sink)
                .context("Sikertelen ZIP-kibontás.")?;
            continue;
        }
        let mut entry = if encrypted {
            let password = password.context("A ZIP kibontásához jelszó szükséges.")?;
            match archive.by_index_decrypt(i, password.as_bytes()) {
                Err(zip::result::ZipError::InvalidPassword) => bail!("Hibás ZIP-jelszó."),
                other => other.context("Nem olvasható a védett ZIP-bejegyzés.")?,
            }
        } else {
            archive
                .by_index(i)
                .context("Sérült vagy nem támogatott ZIP-bejegyzés.")?
        };
        // Read to EOF even for empty entries: AES authentication finishes there.
        if let Err(err) = sink.copy(&mut entry) {
            sink.check()?;
            if encrypted
                && err.downcast_ref::<std::io::Error>().is_some_and(|e| {
                    matches!(
                        e.kind(),
                        std::io::ErrorKind::InvalidData | std::io::ErrorKind::UnexpectedEof
                    )
                })
            {
                return Err(err).context("Hibás jelszó vagy sérült ZIP-adat.");
            }
            return Err(err).context("Sikertelen ZIP-kibontás.");
        }
    }
    Ok(())
}

pub fn read(input: &Path, password: Option<&str>, sink: &mut Sink<'_>) -> Result<()> {
    sink.check()?;
    if let Some(parts) = volumes::open(input, sink.context())? {
        unpack(parts, password, sink)
    } else {
        unpack(open_regular(input)?, password, sink)
    }
}
