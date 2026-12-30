//! End-to-end tests for the same public operations used by the desktop client.
//! Fixtures and every destination live in a fresh test-owned directory.
use anyhow::{Context as _, Result, ensure};
use engine::{Context, Format, Level, Options, Split, TooLarge, create, detect, extract, list};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

const PASSWORD: &str = "3Zip-teszt-Árvíz7";
const LIMIT: u64 = 128 * 1024;
type Files = BTreeMap<PathBuf, Vec<u8>>;

// Different streams also keep a solid compressor from collapsing repeated files.
fn fixture_bytes(seed: u64, count: usize) -> Vec<u8> {
    let mut x = seed;
    (0..count)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect()
}

fn files(root: &Path) -> Result<Files> {
    fn walk(root: &Path, dir: &Path, out: &mut Files) -> Result<()> {
        for item in fs::read_dir(dir)? {
            let item = item?;
            let path = item.path();
            if item.file_type()?.is_dir() {
                walk(root, &path, out)?;
            } else {
                ensure!(item.file_type()?.is_file(), "Unexpected entry {path:?}");
                out.insert(path.strip_prefix(root)?.to_owned(), fs::read(&path)?);
            }
        }
        Ok(())
    }
    let mut out = Files::new();
    walk(root, root, &mut out)?;
    Ok(out)
}

fn verify(expected: &Files, actual: &Files) -> Result<()> {
    ensure!(
        expected.keys().eq(actual.keys()),
        "Expected {:?}, got {:?}",
        expected.keys(),
        actual.keys()
    );
    for (name, data) in expected {
        ensure!(actual[name] == *data, "Content mismatch in {name:?}");
    }
    Ok(())
}

fn round_trip(format: Format) -> Result<()> {
    let work = tempdir()?;
    let root = work.path();
    let input = root.join("in");
    let folder = input.join("Dokumentumok");
    let name = "Dokumentumok/Árvíztűrő tükörfúrógép.txt";
    fs::create_dir_all(folder.join("Üres"))?;
    fs::create_dir(folder.join("Részletek"))?;
    fs::write(input.join(name), "Tervrajz ①\n".repeat(512))?;
    fs::write(folder.join("Részletek/a.bin"), fixture_bytes(11, 64_001))?;
    fs::write(folder.join("üres.txt"), [])?;
    let sources = if format.single() {
        vec![input.join(name)]
    } else {
        vec![folder]
    };
    let options = Options::new(format);
    assert_eq!(options.level, Level::Balanced);
    let archive = root.join(format!("Mentés.{}", format.extension()));
    assert_eq!(detect(&archive), Some(format));
    let output = create(
        &sources,
        &archive,
        &options,
        Split::None,
        &Context::default(),
    )?;
    assert_eq!(output, std::slice::from_ref(&archive));
    let entries = list(&archive, None, &Context::default())?;
    let target = root.join("out");
    extract(&archive, &target, None, None, &Context::default())?;
    let recovered = files(&target)?;
    if format.single() {
        assert_eq!(entries.len(), 1);
        assert_eq!(recovered.len(), 1);
        ensure!(recovered.values().next().unwrap() == &fs::read(input.join(name))?);
    } else {
        let expected = files(&input)?;
        verify(&expected, &recovered)?;
        assert!(target.join("Dokumentumok/Üres").is_dir());
        assert_eq!(entries.iter().filter(|e| !e.is_dir).count(), expected.len());
        let selected = entries
            .iter()
            .find(|e| e.name.ends_with(".bin"))
            .context("Missing .bin")?;
        let only = HashSet::from([selected.name.clone()]);
        let one = root.join("one");
        extract(&archive, &one, None, Some(&only), &Context::default())?;
        let wanted = expected
            .into_iter()
            .filter(|(p, _)| p.ends_with("a.bin"))
            .collect();
        verify(&wanted, &files(&one)?)?;
    }
    Ok(())
}

macro_rules! formats {
    ($($name:ident => $format:ident),+ $(,)?) => {$(
        #[test]
        fn $name() -> Result<()> {
            round_trip(Format::$format)
        }
    )+};
}

formats! {
    zip => Zip, seven => Seven, rar => Rar, tar => Tar, tar_gz => TarGz,
    tar_bz2 => TarBz2, tar_xz => TarXz, tar_zst => TarZst,
    gz => Gz, bz2 => Bz2, xz => Xz, zst => Zst,
}

fn rejects_extraction(input: &Path, target: &Path, password: Option<&str>) {
    let outcome = extract(input, target, password, None, &Context::default());
    assert!(outcome.is_err(), "Unexpectedly extracted {input:?}");
    assert!(
        !target.exists(),
        "Published failed extraction to {target:?}"
    );
}

fn split_case(format: Format, split: Split, encrypted: bool) -> Result<()> {
    let work = tempdir()?;
    let root = work.path();
    let input = root.join("in");
    let source = input.join("Projekt");
    fs::create_dir_all(&source)?;
    for n in 1..=7 {
        fs::write(
            source.join(format!("adat-{n}.bin")),
            fixture_bytes(n, 43_100),
        )?;
    }
    let original = files(&input)?;
    let mut opts = Options::new(format);
    opts.level = Level::Fast;
    opts.password = encrypted.then(|| PASSWORD.to_owned());
    let password = opts.password.as_deref();
    let base = root.join(format!("Mentés.{}", format.extension()));
    let mut parts = create(&[source], &base, &opts, split, &Context::default())?;
    parts.sort();
    ensure!(parts.len() >= 3, "Too few parts: {parts:?}");
    for part in &parts {
        let size = part.metadata()?.len();
        ensure!(size > 0 && size <= LIMIT, "Part {part:?} has {size} bytes");
    }
    if matches!(split, Split::Independent(_)) {
        let mut combined = Files::new();
        for (i, part) in parts.iter().enumerate() {
            // Deliberately move each archive away from *all* its siblings.
            let isolated = root.join(format!("isolated-{i}"));
            fs::create_dir(&isolated)?;
            let archive = isolated.join(part.file_name().unwrap());
            fs::rename(part, &archive)?;
            if i == 0 && encrypted {
                rejects_extraction(&archive, &isolated.join("wrong"), Some("hibás"));
            }
            let out = isolated.join("out");
            extract(&archive, &out, password, None, &Context::default())?;
            for (p, bytes) in files(&out)? {
                ensure!(
                    combined.insert(p.clone(), bytes).is_none(),
                    "Repeated file {p:?}"
                );
            }
        }
        verify(&original, &combined)?;
    } else {
        let start = match format {
            Format::Zip => {
                assert!(root.join("Mentés.z01").is_file());
                assert!(base.is_file());
                &base
            }
            Format::Seven => {
                assert!(parts[0].ends_with("Mentés.7z.001"));
                &parts[0]
            }
            Format::Rar => &parts[0],
            _ => unreachable!(),
        };
        assert_eq!(detect(start), Some(format));
        if encrypted {
            rejects_extraction(start, &root.join("wrong"), Some("hibás"));
        }
        let out = root.join("out");
        extract(start, &out, password, None, &Context::default())?;
        verify(&original, &files(&out)?)?;
        fs::remove_file(&parts[1])?;
        rejects_extraction(start, &root.join("missing"), password);
    }
    verify(&original, &files(&input)?)
}

macro_rules! split_cases {
    ($module:ident, $format:ident) => {
        mod $module {
            use super::*;
            #[test]
            fn volumes() -> Result<()> {
                split_case(Format::$format, Split::Volumes(LIMIT), false)
            }
            #[test]
            fn password_volumes() -> Result<()> {
                split_case(Format::$format, Split::Volumes(LIMIT), true)
            }
            #[test]
            fn independent() -> Result<()> {
                split_case(Format::$format, Split::Independent(LIMIT), false)
            }
            #[test]
            fn password_independent() -> Result<()> {
                split_case(Format::$format, Split::Independent(LIMIT), true)
            }
        }
    };
}
split_cases!(split_zip, Zip);
split_cases!(split_seven, Seven);
split_cases!(split_rar, Rar);

#[test]
fn oversize_is_actionable_without_publishing_a_partial_set() -> Result<()> {
    let work = tempdir()?;
    let source = work.path().join("input.bin");
    let content = fixture_bytes(71, 174_001);
    fs::write(&source, &content)?;
    let opts = Options::new(Format::Zip);
    for (i, mode) in [
        Split::Independent(LIMIT),
        Split::Independent(2 * LIMIT),
        Split::Volumes(LIMIT),
    ]
    .into_iter()
    .enumerate()
    {
        let out = work.path().join(i.to_string());
        fs::create_dir(&out)?;
        let result = create(
            std::slice::from_ref(&source),
            &out.join("output.zip"),
            &opts,
            mode,
            &Context::default(),
        );
        match i {
            0 => {
                let err = result.unwrap_err();
                let detail = err
                    .downcast_ref::<TooLarge>()
                    .context("Expected TooLarge")?;
                assert_eq!(detail.limit, LIMIT);
                assert!(detail.size > LIMIT);
                assert!(detail.name.ends_with("input.bin"));
                assert!(fs::read_dir(&out)?.next().is_none());
            }
            1 => assert_eq!(result?.len(), 1),
            _ => assert!(result?.len() > 1),
        }
    }
    ensure!(fs::read(source)? == content);
    Ok(())
}

#[test]
fn independent_limit_includes_the_closed_zip_headers() -> Result<()> {
    let work = tempdir()?;
    let source = work.path().join("input.bin");
    fs::write(&source, fixture_bytes(72, 90_000))?;
    let mut opts = Options::new(Format::Zip);
    opts.password = Some(PASSWORD.to_owned());
    let write = |name: &str, limit| {
        create(
            std::slice::from_ref(&source),
            &work.path().join(name),
            &opts,
            Split::Independent(limit),
            &Context::default(),
        )
    };
    let first = write("first.zip", LIMIT)?;
    let closed = first[0].metadata()?.len();
    assert!(closed > 90_000 && closed < LIMIT);
    let err = write("too-small.zip", closed - 1).unwrap_err();
    let detail = err
        .downcast_ref::<TooLarge>()
        .context("Expected TooLarge")?;
    assert_eq!(detail.size, closed);
    assert_eq!(detail.limit, closed - 1);
    for (name, cap) in [("exact.zip", closed), ("spare.zip", closed + 1)] {
        let paths = write(name, cap)?;
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].metadata()?.len(), closed);
    }
    Ok(())
}

#[test]
fn an_existing_middle_volume_protects_the_whole_set() -> Result<()> {
    let work = tempdir()?;
    let out = work.path().join("out");
    fs::create_dir(&out)?;
    let keep = out.join("set.z02");
    fs::write(&keep, b"old")?;
    let source = work.path().join("input.bin");
    fs::write(&source, fixture_bytes(13, 3 * LIMIT as usize))?;
    let result = create(
        &[source],
        &out.join("set.zip"),
        &Options::new(Format::Zip),
        Split::Volumes(LIMIT),
        &Context::default(),
    );
    assert!(result.is_err());
    assert_eq!(fs::read(keep)?, b"old");
    assert_eq!(fs::read_dir(out)?.count(), 1);
    Ok(())
}

#[test]
fn incompatible_password_settings_never_fall_back_to_plaintext() -> Result<()> {
    let work = tempdir()?;
    let input = work.path().join("test");
    fs::write(&input, b"data")?;
    for format in Format::WRITABLE {
        let mut opts = Options::new(format);
        opts.password = Some(if format.protected() { "" } else { PASSWORD }.into());
        let archive = work.path().join(format!("test.{}", format.extension()));
        assert!(
            create(
                std::slice::from_ref(&input),
                &archive,
                &opts,
                Split::None,
                &Context::default(),
            )
            .is_err(),
            "{format:?}"
        );
        assert!(!archive.exists());
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn ambiguous_source_names_and_symlinks_are_rejected() -> Result<()> {
    let work = tempdir()?;
    let a = work.path().join("one");
    let b = work.path().join("two");
    fs::create_dir(&a)?;
    fs::create_dir(&b)?;
    let source = a.join("Térkép.txt");
    fs::write(&source, b"a")?;
    let output = work.path().join("out.zip");
    let pack = |sources: &[PathBuf]| {
        create(
            sources,
            &output,
            &Options::new(Format::Zip),
            Split::None,
            &Context::default(),
        )
    };
    for name in ["térkép.TXT", "Te\u{301}rke\u{301}p.txt"] {
        let second = b.join(name);
        fs::write(&second, b"b")?;
        assert!(pack(&[source.clone(), second.clone()]).is_err());
        assert!(!output.exists());
        fs::remove_file(second)?;
    }
    std::os::unix::fs::symlink(&source, b.join("link"))?;
    assert!(pack(&[b]).is_err());
    assert!(!output.exists());
    assert_eq!(fs::read(source)?, b"a");
    Ok(())
}

#[test]
fn collision_and_cancellation_preserve_existing_data() -> Result<()> {
    let work = tempdir()?;
    let root = work.path();
    let source = root.join("input.txt");
    fs::write(&source, b"source")?;
    let opts = Options::new(Format::Zip);
    let path = root.join("out.zip");
    let make = |ctx: &Context| {
        create(
            std::slice::from_ref(&source),
            &path,
            &opts,
            Split::None,
            ctx,
        )
    };
    let cancelled = Context::default();
    cancelled.clone().cancel();
    assert!(make(&cancelled).is_err());
    assert!(!path.exists());
    make(&Context::default())?;
    let saved = fs::read(&path)?;
    assert!(make(&Context::default()).is_err());
    ensure!(saved == fs::read(&path)?);
    let target = root.join("target");
    assert!(extract(&path, &target, None, None, &cancelled).is_err());
    assert!(!target.exists());
    fs::create_dir(&target)?;
    let existing = target.join("input.txt");
    fs::write(&existing, b"keep")?;
    assert!(extract(&path, &target, None, None, &Context::default()).is_err());
    assert_eq!(fs::read(existing)?, b"keep");
    assert_eq!(fs::read(source)?, b"source");
    Ok(())
}

#[test]
fn truncated_archive_never_publishes_files() -> Result<()> {
    let work = tempdir()?;
    for format in [Format::Zip, Format::Seven, Format::Rar] {
        let input = work.path().join("input.bin");
        fs::write(&input, fixture_bytes(2, 130_001))?;
        let archive = work.path().join(format!("damaged.{}", format.extension()));
        create(
            &[input],
            &archive,
            &Options::new(format),
            Split::None,
            &Context::default(),
        )?;
        let file = File::options().write(true).open(&archive)?;
        file.set_len(file.metadata()?.len() / 2)?;
        drop(file);
        rejects_extraction(&archive, &work.path().join("out"), None);
    }
    Ok(())
}

#[test]
fn folder_selection_and_many_entries() -> Result<()> {
    let work = tempdir()?;
    let input = work.path().join("in");
    let folder = input.join("Képek");
    fs::create_dir_all(&folder)?;
    for n in 0..256 {
        fs::write(folder.join(format!("img-{n}")), fixture_bytes(n + 1, 150))?;
    }
    fs::write(folder.join("big"), fixture_bytes(561, 4_194_307))?;
    let sibling = input.join("Képek-2");
    fs::write(&sibling, b"Not selected")?;
    let archive = work.path().join("many.zip");
    create(
        &[folder.clone(), sibling],
        &archive,
        &Options::new(Format::Zip),
        Split::None,
        &Context::default(),
    )?;
    let target = work.path().join("selection");
    let selected = HashSet::from(["Képek".to_string()]);
    extract(
        &archive,
        &target,
        None,
        Some(&selected),
        &Context::default(),
    )?;
    assert_eq!(fs::read_dir(&target)?.count(), 1);
    verify(&files(&folder)?, &files(&target.join("Képek"))?)
}

#[test]
#[ignore = "Creates 65,536 temporary empty files to trigger ZIP64 by entry count"]
fn zip64_by_count() -> Result<()> {
    let work = tempdir()?;
    let folder = work.path().join("many");
    fs::create_dir(&folder)?;
    for n in 0..65_536 {
        File::create(folder.join(n.to_string()))?;
    }
    let archive = work.path().join("many.zip");
    create(
        &[folder],
        &archive,
        &Options::new(Format::Zip),
        Split::None,
        &Context::default(),
    )?;
    let entries = list(&archive, None, &Context::default())?;
    assert_eq!(entries.iter().filter(|e| !e.is_dir).count(), 65_536);
    let target = work.path().join("last");
    let last = "many/65535";
    extract(
        &archive,
        &target,
        None,
        Some(&HashSet::from([last.to_owned()])),
        &Context::default(),
    )?;
    assert_eq!(fs::metadata(target.join(last))?.len(), 0);
    assert_eq!(fs::read_dir(target.join("many"))?.count(), 1);
    Ok(())
}

#[test]
#[ignore = "Requires >4 GiB temporary free space; use a release build"]
fn zip64_by_size() -> Result<()> {
    const SIZE: u64 = (1_u64 << 32) + 1;
    let work = tempdir()?;
    let input = work.path().join("large.bin");
    File::create(&input)?.set_len(SIZE)?;
    let archive = work.path().join("large.zip");
    let mut opts = Options::new(Format::Zip);
    opts.level = Level::Fast;
    create(&[input], &archive, &opts, Split::None, &Context::default())?;
    let entries = list(&archive, None, &Context::default())?;
    assert_eq!(entries[0].size, Some(SIZE));
    let out = work.path().join("out");
    extract(&archive, &out, None, None, &Context::default())?;
    let mut file = File::open(out.join("large.bin"))?;
    let mut buf = vec![0; 1024 * 1024];
    let mut read = 0;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        ensure!(buf[..n].iter().all(|&b| b == 0));
        read += n as u64;
    }
    assert_eq!(read, SIZE);
    Ok(())
}

#[test]
fn zip_deflate_history_and_workspace_reuse() -> Result<()> {
    let dir = tempdir()?;
    let root = dir.path();
    // Back-references cross both the first 512 KiB and subsequent 480 KiB boundaries.
    let pattern = fixture_bytes(813, 16381);
    let mut paths = Vec::new();
    let mut total = 0;
    for (i, len) in [
        65535,
        65536,
        524288,
        524289,
        524288 + 8 * 491520,
        4 << 20,
        (5 << 20) + 19,
        80000,
    ]
    .into_iter()
    .enumerate()
    {
        let path = root.join(format!("item-{i}"));
        let data = pattern
            .iter()
            .copied()
            .cycle()
            .take(len)
            .collect::<Vec<_>>();
        fs::write(&path, data)?;
        paths.push(path);
        total += len as u64;
    }
    let archive = root.join("history.zip");
    create(
        &paths,
        &archive,
        &Options::new(Format::Zip),
        Split::None,
        &Context::default(),
    )?;
    let out = root.join("out");
    let ctx = Context::default();
    let entries = extract(&archive, &out, None, None, &ctx)?;
    assert_eq!(entries.len(), paths.len());
    assert_eq!(ctx.bytes(), total);
    for path in paths {
        assert_eq!(
            fs::read(&path)?,
            fs::read(out.join(path.file_name().unwrap()))?
        );
    }
    Ok(())
}

#[test]
fn zip_deflate_rejects_bad_crc_size_and_truncation_before_publish() -> Result<()> {
    let dir = tempdir()?;
    let root = dir.path();
    let src = root.join("payload");
    fs::write(&src, vec![42; 5 << 20])?;
    let archive = root.join("data.zip");
    create(
        &[src],
        &archive,
        &Options::new(Format::Zip),
        Split::None,
        &Context::default(),
    )?;
    let bytes = fs::read(&archive)?;
    let central = bytes
        .windows(4)
        .rposition(|sig| sig == b"PK\x01\x02")
        .unwrap();
    // Change both copies so header consistency alone cannot catch the error.
    for (field, delta) in [(14, 1), (18, -1), (22, 1), (22, -1)] {
        let mut bad = bytes.clone();
        let value = u32::from_le_bytes(bytes[field..field + 4].try_into()?)
            .checked_add_signed(delta)
            .unwrap();
        for start in [field, central + field + 2] {
            bad[start..start + 4].copy_from_slice(&value.to_le_bytes());
        }
        fs::write(&archive, bad)?;
        let out = root.join("out");
        let err = extract(&archive, &out, None, None, &Context::default()).unwrap_err();
        if field == 14 {
            assert!(format!("{err:#}").contains("CRC32"));
        }
        assert!(!out.exists());
        assert_eq!(fs::read_dir(root)?.count(), 2);
    }
    Ok(())
}
