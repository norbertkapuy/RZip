use anyhow::Result;
use std::fs;
use std::path::Path;
use zipbase::{Context, Format, Level, Options, Sink, Source};

fn single(path: &Path, content: &[u8]) -> Result<Source> {
    fs::write(path, content)?;
    Ok(Source {
        path: path.to_path_buf(),
        name: path.file_name().unwrap().to_string_lossy().into(),
        is_dir: false,
        size: content.len() as u64,
    })
}

fn extract(file: &Path, root: &Path) -> Result<()> {
    fs::create_dir(root)?;
    let ctx = Context::default();
    let mut sink = Sink::new(&ctx, Some(root), None);
    tarformat::read(file, None, &mut sink)?;
    sink.finish()?;
    Ok(())
}

#[test]
fn no_silent_fallback_or_overwrite() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let file = single(&dir.path().join("notes"), b"abc")?;
    let out = dir.path().join("notes.gz");
    let ctx = Context::default();
    let mut options = Options::new(Format::Gz);
    options.password = Some("test".into());
    let one = std::slice::from_ref(&file);
    assert!(tarformat::create(&out, one, &options, &ctx).is_err());
    options.password = None;
    options.volume = Some(1024);
    assert!(tarformat::create(&out, one, &options, &ctx).is_err());
    options.volume = None;
    assert!(tarformat::create(&out, &[file.clone(), file.clone()], &options, &ctx).is_err());
    let mut fake_dir = file.clone();
    fake_dir.is_dir = true;
    assert!(tarformat::create(&out, &[fake_dir], &options, &ctx).is_err());
    assert!(!out.exists());
    fs::write(&out, b"keep")?;
    assert!(tarformat::create(&out, one, &options, &ctx).is_err());
    assert_eq!(fs::read(&out)?, b"keep");
    ctx.cancel();
    let new_file = dir.path().join("later.gz");
    assert!(tarformat::create(&new_file, one, &options, &ctx).is_err());
    assert!(!new_file.exists());
    Ok(())
}

#[test]
fn reject_unsupported_and_unsafe_tar_entries() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("sample.tar");
    for (n, (kind, name)) in [
        (tar::EntryType::Symlink, "innocent"),
        (tar::EntryType::Link, "innocent"),
        (tar::EntryType::Fifo, "special"),
        (tar::EntryType::Regular, "../outside"),
        (tar::EntryType::Regular, "/absolute"),
        (tar::EntryType::Regular, ".hidden/../../outside"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(kind);
        header.set_size(0);
        header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
        header.set_cksum();
        let data = [header.as_bytes().as_slice(), &[0; 1024]].concat();
        fs::write(&path, data)?;
        assert!(extract(&path, &dir.path().join(n.to_string())).is_err());
        assert!(!dir.path().join("outside").exists());
    }
    Ok(())
}

#[test]
fn reject_damaged_payloads_and_invalid_trailers() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let original = single(&dir.path().join("notes.txt"), &b"0123456789".repeat(4096))?;
    for format in [
        Format::Tar,
        Format::TarGz,
        Format::TarBz2,
        Format::TarXz,
        Format::TarZst,
        Format::Gz,
        Format::Bz2,
        Format::Xz,
        Format::Zst,
    ] {
        let path = dir.path().join(format!("data.{}", format.extension()));
        let mut options = Options::new(format);
        options.level = Level::Fast;
        let ctx = Context::default();
        tarformat::create(&path, std::slice::from_ref(&original), &options, &ctx)?;
        assert_eq!(ctx.bytes(), original.size);
        let mut encoded = fs::read(&path)?;
        if format == Format::Tar {
            encoded.truncate(2048);
        } else {
            // Damage a trailer after the TAR end marker.
            let i = encoded.len() - 1;
            encoded[i] ^= 0x80;
        }
        fs::write(&path, encoded)?;
        assert!(
            extract(&path, &dir.path().join(format!("out-{format:?}"))).is_err(),
            "{format:?}"
        );
    }
    Ok(())
}

#[test]
fn detect_tar_by_contents_when_outer_extension_is_generic() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let original = single(&dir.path().join("Árvíz.txt"), b"teszt")?;
    let out = dir.path().join("single.gz");
    tarformat::create(
        &out,
        std::slice::from_ref(&original),
        &Options::new(Format::TarGz),
        &Context::default(),
    )?;
    let root = dir.path().join("restored");
    extract(&out, &root)?;
    assert_eq!(fs::read(root.join(&original.name))?, b"teszt");
    Ok(())
}

#[test]
fn reject_truncated_tar_end_marker() -> Result<()> {
    let work = tempfile::tempdir()?;
    let src = single(&work.path().join("item"), b"sample")?;
    let archive = work.path().join("item.tar");
    tarformat::create(
        &archive,
        &[src],
        &Options::new(Format::Tar),
        &Context::default(),
    )?;
    let original_len = archive.metadata()?.len();
    fs::OpenOptions::new()
        .write(true)
        .open(&archive)?
        .set_len(original_len - 1)?;
    assert!(extract(&archive, &work.path().join("test")).is_err());
    Ok(())
}

#[test]
fn multiblock_xz_round_trip() -> Result<()> {
    let work = tempfile::tempdir()?;
    let data = b"streaming-XZ".repeat(730_000);
    let src = single(&work.path().join("large"), &data)?;
    let archive = work.path().join("large.xz");
    let mut options = Options::new(Format::Xz);
    options.level = Level::Fast;
    tarformat::create(&archive, &[src], &options, &Context::default())?;
    extract(&archive, &work.path().join("result"))?;
    assert_eq!(fs::read(work.path().join("result/large"))?, data);
    Ok(())
}

#[test]
fn invalid_checksums_and_oversized_extension_are_rejected() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("control.tar");
    let mut header = tar::Header::new_gnu();
    header.set_path("item")?;
    header.set_size(0);
    header.set_cksum();
    header.as_mut_bytes()[0] ^= 1;
    fs::write(&path, [header.as_bytes().as_slice(), &[0; 1024]].concat())?;
    assert!(extract(&path, &dir.path().join("bad-checksum")).is_err());
    // A sparse local test file exercises the cap on variable-sized metadata
    // without building a huge input in memory.
    header.set_entry_type(tar::EntryType::GNULongName);
    header.set_size(9 << 20);
    header.set_cksum();
    fs::write(&path, header.as_bytes())?;
    fs::OpenOptions::new()
        .write(true)
        .open(&path)?
        .set_len((9 << 20) + 1536)?;
    let err = extract(&path, &dir.path().join("bad-metadata")).unwrap_err();
    assert!(format!("{err:#}").contains("Túl nagy TAR-fejléc."));
    Ok(())
}

#[test]
fn buffered_tar_preserves_exact_lengths_and_progress() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut files = Vec::new();
    for size in [0, 1, 511, 512, 513, 262143, 262144, 262145, 1048577] {
        let data: Vec<_> = (0..size).map(|i| (i % 251) as u8).collect();
        files.push(single(&dir.path().join(format!("f-{size}")), &data)?);
    }
    let archive = dir.path().join("sizes.tar");
    let ctx = Context::default();
    tarformat::create(&archive, &files, &Options::new(Format::Tar), &ctx)?;
    assert_eq!(ctx.bytes(), files.iter().map(|s| s.size).sum::<u64>());
    let out = dir.path().join("out");
    extract(&archive, &out)?;
    for item in &files {
        assert_eq!(fs::read(&item.path)?, fs::read(out.join(&item.name))?);
    }
    fs::write(&files[0].path, b"grew")?;
    assert!(
        tarformat::create(
            &dir.path().join("changed.tar"),
            &files,
            &Options::new(Format::Tar),
            &ctx
        )
        .is_err()
    );
    Ok(())
}
