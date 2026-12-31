//! Built-in RAR codec. The library never extracts to a destination path:
//! every member passes through the same staged output policy as ZIP and 7z.
mod empty;
mod solid;
use anyhow::{Context as _, Result, bail, ensure};
use rar_rs::{
    ArchiveReader, ArchiveVersion, ArchiveWriter, CompressionLevel, EntryKind, EntryWriteOptions,
    ErrorCode, OpenOptions, RarError, ReadOptions, ThreadCount, WriteEntry, WriterOptions,
};
use std::fs;
use std::io::Write;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use zipbase::probe::{Packing, packing};
use zipbase::{Context, Format, Level, Options, Sink, Source};

// rar-rs 0.25 buffers a member's packed data, then decrypts into a second
// buffer. Bound this separately from output size, which Sink already tracks.
const PACKED_BUDGET: u64 = 8 << 30;
const DICTIONARY_BUDGET: u64 = 1 << 30;

fn streamable(e: &rar_rs::EntryMetadata, solid: bool) -> bool {
    !solid
        && matches!(e.version(), ArchiveVersion::V50 | ArchiveVersion::V70)
        && e.method() == CompressionLevel::STORE.get()
        && !e.comp_solid()
        && !e.is_encrypted()
        && e.blake2sp_hash().is_none()
        && e.crc32().is_some()
        && e.packed_size() == e.unpacked_size()
}

// Only retain the last volume descriptor and one fixed-size scratch buffer.
#[derive(Default)]
struct StoredInput {
    volume: Option<(usize, fs::File)>,
    buf: Vec<u8>,
}

// For large, already compressed media kept as STORE, copying the entire file
// into RAM merely to write it back would defeat the point of volume splitting.
// The library parses every header. Each non-final piece carries its own CRC,
// while the final piece's CRC covers the entire file.
fn stream_stored(
    e: &rar_rs::EntryMetadata,
    volumes: &[PathBuf],
    input: &mut StoredInput,
    sink: &mut Sink<'_>,
) -> Result<()> {
    let mut total = 0;
    let mut file_crc = crc32fast::Hasher::new();
    input.buf.resize(256 * 1024, 0);
    let buf = &mut input.buf;
    for (index, piece) in e.chunks().iter().enumerate() {
        ensure!(
            piece.is_final == (index + 1 == e.chunks().len()),
            "Hiányos RAR-kötetsorozat."
        );
        let part = volumes
            .get(piece.volume_index)
            .context("Hiányzó RAR-kötet.")?;
        if input.volume.as_ref().map(|(i, _)| *i) != Some(piece.volume_index) {
            input.volume = Some((piece.volume_index, fs::File::open(part)?));
        }
        let (_, f) = input.volume.as_ref().context("Hiányzó RAR-kötet.")?;
        let mut part_crc = crc32fast::Hasher::new();
        let mut remaining = piece.packed_size;
        while remaining != 0 {
            sink.check()?;
            let len = remaining.min(buf.len() as u64) as usize;
            let offset = piece
                .data_offset
                .checked_add(piece.packed_size - remaining)
                .context("Hiányos RAR-kötet.")?;
            f.read_exact_at(&mut buf[..len], offset)
                .context("Hiányos RAR-kötet.")?;
            if !piece.is_final && piece.crc32_val.is_some() {
                part_crc.update(&buf[..len]);
            }
            file_crc.update(&buf[..len]);
            sink.write_all(&buf[..len])?;
            total += len as u64;
            remaining -= len as u64;
        }
        if !piece.is_final
            && let Some(expected) = piece.crc32_val
        {
            ensure!(part_crc.finalize() == expected, "Sérült RAR-kötet.");
        }
    }
    ensure!(
        total == e.unpacked_size() && Some(file_crc.finalize()) == e.crc32(),
        "Sérült RAR-fájl."
    );
    Ok(())
}

fn local_error(err: RarError) -> anyhow::Error {
    let reason = match err.code() {
        ErrorCode::Encrypted => "Jelszó szükséges a RAR-archívumhoz.",
        ErrorCode::WrongPassword => "Hibás jelszó.",
        ErrorCode::MissingVolume => "Hiányzó RAR-kötet. Helyezze az összes részt egy mappába.",
        ErrorCode::Cancelled => "A művelet megszakítva.",
        ErrorCode::Format | ErrorCode::CrcMismatch | ErrorCode::HashMismatch => {
            "Sérült vagy hiányos RAR-archívum."
        }
        ErrorCode::Security => "Nem biztonságos RAR-bejegyzés.",
        ErrorCode::Unsupported => "Nem támogatott RAR-változat.",
        ErrorCode::LimitExceeded => "A RAR-bejegyzés túl sok erőforrást igényel.",
        ErrorCode::InvalidOption => "Érvénytelen RAR-beállítás.",
        ErrorCode::Create => "Nem hozható létre a RAR-archívum.",
        ErrorCode::Io => "A RAR-fájl olvasása vagy írása sikertelen.",
        _ => "A RAR-művelet sikertelen.",
    };
    anyhow::Error::new(err).context(reason)
}

/// Write into a new private subdirectory to isolate the RAR library's stale
/// volume cleanup from both existing files and other independent archives.
pub fn create(out: &Path, sources: &[Source], opts: &Options, ctx: &Context) -> Result<()> {
    ctx.check()?;
    ensure!(opts.format == Format::Rar, "Érvénytelen RAR-formátum.");
    let level = match opts.level {
        Level::Fast => CompressionLevel::FASTEST,
        Level::Balanced => CompressionLevel::NORMAL,
        Level::Strong => CompressionLevel::BEST,
    };
    let entry_options = EntryWriteOptions::new().compression_level(level);
    let mut batch = Vec::with_capacity(sources.len());
    let mut total = 0u64;
    let plan = packing(sources, opts.level, ctx, opts.format)?;
    // The existing text-only profile skips multimedia and x86 trials.
    // Solid runs also skip these filters to keep the shared history intact.
    let text_only = sources.iter().zip(&plan).all(|(src, kind)| {
        src.is_dir || src.size == 0 || matches!(kind, Packing::Text | Packing::Store(_))
    });
    let order = solid::order(sources, &plan, opts, ctx)?;
    let solid = order.is_some();
    for i in 0..sources.len() {
        let index = order.as_ref().map_or(i, |indices| indices[i]);
        let src = &sources[index];
        let kind = plan[index];
        ctx.check()?;
        let meta = fs::symlink_metadata(&src.path)
            .with_context(|| format!("Nem olvasható a forrás: {}", src.name))?;
        let item = if src.is_dir {
            ensure!(meta.is_dir(), "A forrásmappa megváltozott: {}", src.name);
            WriteEntry::directory_as(&src.path, &src.name)
        } else {
            // add_path_as_with would recurse if handed a directory.
            ensure!(
                meta.is_file() && meta.len() == src.size,
                "A forrásfájl megváltozott: {}",
                src.name
            );
            total = total.checked_add(src.size).context("Túl nagy bemenet.")?;
            // STORE only changes compression. Encryption and volume settings
            // still apply to the entire batch, including these members.
            let options = if (solid && src.size == 0) || matches!(kind, Packing::Store(_)) {
                entry_options.compression_level(CompressionLevel::STORE)
            } else if solid {
                entry_options.compression_level(CompressionLevel::FAST)
            } else {
                entry_options
            };
            WriteEntry::path_as_with(&src.path, &src.name, options)
        };
        batch.push(item);
    }
    let progress = ctx.clone();
    let mut last = 0;
    let mut settings = WriterOptions::new()
        .compression(ArchiveVersion::V50)
        .thread_count(ThreadCount::from(ctx.threads()))
        .with_cancel(ctx.cancel_flag())
        .with_progress_total(total)
        .with_progress(move |done, _| {
            let done = done.min(total);
            if done > last {
                progress.progress(done - last);
                last = done;
            }
        });
    if solid {
        settings = settings
            .solid_mode(rar_rs::SolidMode::Continuous)
            .dictionary_size(rar_rs::DictionarySize::from_rar5_log(6).map_err(local_error)?);
    }
    if text_only || solid {
        settings = settings.filters(rar_rs::FilterOptions {
            delta: rar_rs::FilterMode::Disabled,
            x86: rar_rs::FilterMode::Disabled,
            delta_channels: None,
        });
    }
    if let Some(password) = &opts.password {
        ensure!(!password.is_empty(), "A RAR-jelszó nem lehet üres.");
        settings = settings.password(password.as_str()).encrypt_headers(true);
    }
    if let Some(limit) = opts.volume {
        ensure!(limit > 0, "A RAR-kötet mérete nem lehet nulla.");
        settings = settings.volume_size(limit);
    }

    let dir = out.parent().context("Hiányzik a RAR-célmappa.")?;
    let staging = tempfile::tempdir_in(dir)?;
    let staged = staging
        .path()
        .join(out.file_name().context("Érvénytelen RAR-fájlnév.")?);
    let mut writer = ArchiveWriter::create_with(&staged, settings).map_err(local_error)?;
    writer.add_batch(&batch).map_err(local_error)?;
    ctx.check()?;
    let report = writer.finish().map_err(local_error)?;
    if opts.password.is_none() && opts.volume.is_none() {
        let empty = sources.iter().filter(|s| !s.is_dir && s.size == 0).count();
        if empty != 0 {
            empty::normalize(report.primary_path(), empty, ctx)?;
        }
    }
    // Do not publish a large set that this app could not read back. Only
    // entries close to the packed limit (including padding) need this pass.
    if sources.iter().any(|s| s.size >= PACKED_BUDGET - 16) {
        let reader = ArchiveReader::open_with_password(
            report.primary_path(),
            opts.password.as_deref().unwrap_or_default(),
        )
        .map_err(local_error)?;
        for e in reader.entries() {
            ensure!(
                e.packed_size() <= PACKED_BUDGET || streamable(&e, reader.is_solid()),
                "A RAR-bejegyzés tömörített mérete meghaladja a 8 GiB-os memóriakorlátot."
            );
        }
    }
    for part in report.volume_paths() {
        ctx.check()?;
        ensure!(
            part.parent() == Some(staging.path()),
            "Érvénytelen RAR-kötetútvonal."
        );
        if let Some(limit) = opts.volume {
            ensure!(
                fs::metadata(part)?.len() <= limit,
                "A lezárt RAR-kötet meghaladja a megadott méretet."
            );
        }
        let target = dir.join(part.file_name().context("Érvénytelen RAR-kötetnév.")?);
        ensure!(!target.try_exists()?, "Már létezik ilyen nevű RAR-kötet.");
        fs::rename(part, target)?;
    }
    Ok(())
}

pub fn read(input: &Path, password: Option<&str>, sink: &mut Sink<'_>) -> Result<()> {
    sink.check()?;
    let volumes = rar_rs::discover_volumes(input);
    for path in &volumes {
        sink.check()?;
        ensure!(
            fs::symlink_metadata(path)?.is_file(),
            "A RAR-kötetnek közönséges fájlnak kell lennie."
        );
    }
    let ctx = sink.context().clone();
    let mut options = OpenOptions::new().with_cancel(ctx.cancel_flag());
    if let Some(password) = password {
        options = options.password(password);
    }
    // A quick-open record can omit small files; always use the complete scan.
    let mut reader = ArchiveReader::open_with(input, options).map_err(local_error)?;
    ensure!(
        reader.info().health.is_clean(),
        "Sérült vagy hiányos a RAR-archívum fejléce."
    );
    let modern = matches!(
        reader.container_version(),
        ArchiveVersion::V50 | ArchiveVersion::V70
    );
    let limits = ReadOptions::new()
        .with_cancel(ctx.cancel_flag())
        .thread_count(ThreadCount::from(ctx.threads()))
        .max_dict_size(Some(DICTIONARY_BUDGET))
        // Legacy solid RAR may also allocate the entire uncompressed member.
        // For RAR5, None leaves rar-rs's 8 GiB packed-input ceiling in place.
        .max_unpacked_bytes((!modern && reader.is_solid()).then_some(4 << 30));
    // Entry IDs are stable across reads and distinguish duplicate names.
    let ids: Vec<_> = reader.entries().map(|e| e.id()).collect();
    let mut stored = StoredInput::default();
    for id in ids {
        sink.check()?;
        let e = reader.entry(id).map_err(local_error)?;
        ensure!(
            !e.starts_in_earlier_volume(),
            "Hiányzik egy korábbi RAR-kötet."
        );
        let is_dir = match e.kind() {
            EntryKind::File => false,
            EntryKind::Directory => true,
            _ => bail!("A RAR hivatkozást vagy különleges fájlt tartalmaz."),
        };
        if e.host_os_name() == "Unix" {
            let mode = e.attributes() & 0o170000;
            ensure!(
                matches!(mode, 0 | 0o040000 | 0o100000),
                "A RAR különleges Unix-fájlt tartalmaz."
            );
        }
        let expected = e.unpacked_size();
        let direct = streamable(&e, reader.is_solid()) && expected >= 128 * 1024;
        if !sink.listing() && !direct && (reader.is_solid() || sink.wants(e.name())) {
            ensure!(
                e.packed_size() <= PACKED_BUDGET,
                "A RAR-bejegyzés tömörített mérete meghaladja a 8 GiB-os memóriakorlátot."
            );
        }
        if sink.begin(e.name(), is_dir, Some(expected))? {
            ensure!(
                !e.is_encrypted() || password.is_some_and(|p| !p.is_empty()),
                "Jelszó szükséges a RAR-archívumhoz."
            );
            if direct {
                stream_stored(&e, &volumes, &mut stored, sink)?;
                continue;
            }
            let bytes = reader
                .copy_entry_to_with(id, sink, limits.clone())
                .map_err(local_error)?;
            ensure!(bytes == expected, "Hiányos a kibontott RAR-fájl.");
        }
    }
    sink.check()
}
