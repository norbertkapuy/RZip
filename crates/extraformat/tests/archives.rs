//! External executables create independent fixtures in tests only.
use anyhow::{Context as _, Result, ensure};
use cabinet::{CabinetBuilder, WriteCompression};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::tempdir;
use zipbase::{Context, Entry, Sink};

fn run(input: &Path, out: Option<&Path>, selection: Option<&str>) -> Result<Vec<Entry>> {
    let names = selection.map(|s| HashSet::from([s.to_owned()]));
    let ctx = Context::default();
    let mut sink = Sink::new(&ctx, out, names.as_ref());
    extraformat::read(input, None, &mut sink)?;
    sink.finish()
}

const DOC: &str = "d/teszt.txt";
const OTHER: &str = "d/data.bin";
const TEXT: &[u8] = "Árvíztűrő tükörfúrógép".as_bytes();

fn verify(input: &Path, data: &[u8]) -> Result<()> {
    let list = run(input, None, None)?;
    let names: HashSet<_> = list
        .iter()
        .filter(|e| !e.is_dir)
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(names, HashSet::from([DOC, OTHER, "d/empty"]));
    let full = tempdir()?;
    assert_eq!(list, run(input, Some(full.path()), None)?);
    assert_eq!(fs::read(full.path().join(DOC))?, TEXT);
    assert_eq!(fs::read(full.path().join(OTHER))?, data);
    assert_eq!(fs::metadata(full.path().join("d/empty"))?.len(), 0);
    let some = tempdir()?;
    run(input, Some(some.path()), Some(DOC))?;
    assert_eq!(fs::read(some.path().join(DOC))?, TEXT);
    assert!(!some.path().join(OTHER).exists());
    assert!(!some.path().join("d/empty").exists());
    Ok(())
}

#[test]
fn cabinet_codecs() -> Result<()> {
    let input = tempdir()?;
    let path = input.path().join("unrelated-extension.bin");
    let payload: Vec<u8> = (0..100_000).map(|i| (i % 251) as u8).collect();
    for codec in [
        WriteCompression::None,
        WriteCompression::MsZip,
        WriteCompression::Lzx { window_order: 16 },
        WriteCompression::Quantum {
            level: 3,
            window_order: 16,
        },
    ] {
        let mut builder = CabinetBuilder::new(codec);
        builder
            .add_file(OTHER, &payload)?
            .add_file("d\\teszt.txt", TEXT)?
            .add_file("d/empty", b"")?;
        builder.write(&mut fs::File::create(&path)?)?;
        verify(&path, &payload).with_context(|| format!("{codec:?}"))?;
    }
    Ok(())
}

fn bsdtar_fixture(format: &str) -> Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("independent.bin");
    let data: Vec<u8> = (0..610_000).map(|i| (i % 251) as u8).collect();
    fs::create_dir(dir.path().join("d"))?;
    fs::write(dir.path().join(OTHER), &data)?;
    fs::write(dir.path().join(DOC), TEXT)?;
    fs::write(dir.path().join("d/empty"), b"")?;
    let status = Command::new("bsdtar")
        .current_dir(dir.path())
        .env("COPYFILE_DISABLE", "1")
        .args(["--format", format, "-cf", "independent.bin", "d"])
        .status()?;
    ensure!(status.success(), "bsdtar --format {format} failed");
    verify(&path, &data)
}

#[test]
fn iso_9660() -> Result<()> {
    bsdtar_fixture("iso9660")
}
#[test]
fn xar() -> Result<()> {
    bsdtar_fixture("xar")
}
#[test]
fn cpio_newc() -> Result<()> {
    bsdtar_fixture("newc")
}
#[test]
fn cpio_odc() -> Result<()> {
    bsdtar_fixture("odc")
}

#[test]
fn unicode_names_and_subdirectory_selection() -> Result<()> {
    let dir = tempdir()?;
    let file = dir.path().join("unicode");
    fs::create_dir(dir.path().join("d"))?;
    fs::write(dir.path().join("d/árvíz.txt"), TEXT)?;
    fs::write(dir.path().join("outside"), b"outside")?;
    for kind in ["iso9660", "xar", "odc", "newc"] {
        let status = Command::new("bsdtar")
            .current_dir(dir.path())
            .env("COPYFILE_DISABLE", "1")
            .args(["--format", kind, "-cf", "unicode", "d", "outside"])
            .status()?;
        ensure!(status.success(), "bsdtar --format {kind} failed");
        let out = tempdir()?;
        let items = run(&file, Some(out.path()), Some("d"))?;
        assert!(
            items
                .iter()
                .any(|e| e.name.starts_with("d/") && !e.name.is_ascii())
        );
        assert_eq!(fs::read(out.path().join("d/árvíz.txt"))?, TEXT);
        assert!(!out.path().join("outside").exists());
    }
    Ok(())
}

#[cfg(target_os = "macos")]
#[test]
fn native_xar_and_corrupted_header() -> Result<()> {
    let dir = tempdir()?;
    let file = dir.path().join("apple.xar");
    fs::write(dir.path().join("test"), TEXT)?;
    let status = Command::new("/usr/bin/xar")
        .current_dir(dir.path())
        .args(["-cf", "apple.xar", "test"])
        .status()?;
    ensure!(status.success(), "xar failed");
    let out = tempdir()?;
    run(&file, Some(out.path()), None)?;
    assert_eq!(fs::read(out.path().join("test"))?, TEXT);
    let mut broken = fs::read(&file)?;
    broken[28] ^= 0x80;
    fs::write(&file, broken)?;
    assert!(run(&file, None, None).is_err());
    Ok(())
}

fn member(name: &str, mode: u32, data: &[u8], sum: u32) -> Vec<u8> {
    let mut buf = b"070702".to_vec();
    for n in [
        1,
        mode,
        0,
        0,
        1,
        0,
        data.len() as u32,
        0,
        0,
        0,
        0,
        (name.len() + 1) as u32,
        sum,
    ] {
        buf.extend(format!("{n:08X}").bytes());
    }
    buf.extend(name.as_bytes());
    buf.push(0);
    buf.resize(buf.len().next_multiple_of(4), 0);
    buf.extend(data);
    buf.resize(buf.len().next_multiple_of(4), 0);
    buf
}

#[test]
fn cpio_crc_and_path_safety() -> Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("test.cpio");
    let trailer = member("TRAILER!!!", 0, b"", 0);
    let output = tempdir()?;
    let valid = member("árvíz", 0o100600, b"ABC", 198);
    fs::write(&path, [valid, trailer.clone()].concat())?;
    run(&path, Some(output.path()), None)?;
    assert_eq!(fs::read(output.path().join("árvíz"))?, b"ABC");
    for invalid in [
        member("other", 0o100600, b"ABD", 198),
        member("../escape", 0o100600, b"ABC", 198),
        member("link", 0o120777, b"ABC", 198),
    ] {
        fs::write(&path, [invalid, trailer.clone()].concat())?;
        let temp = tempdir()?;
        assert!(run(&path, Some(temp.path()), None).is_err());
    }
    Ok(())
}

#[test]
fn truncated_and_cancelled() -> Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("bad");
    for bytes in [
        b"MSCF".as_slice(),
        b"xar!",
        b"070701",
        b"070707",
        b"unknown",
    ] {
        fs::write(&path, bytes)?;
        assert!(run(&path, None, None).is_err());
    }
    let ctx = Context::default();
    ctx.cancel();
    let mut sink = Sink::new(&ctx, None, None);
    assert!(extraformat::read(&path, None, &mut sink).is_err());
    Ok(())
}

#[test]
#[ignore = "Set THREEZIP_CAB_CORPUS to the tests/fixtures directory from ms-cabinet 0.1.5"]
fn libmspack_and_makecab() -> Result<()> {
    let root = std::env::var("THREEZIP_CAB_CORPUS")?;
    let mixed = Path::new(&root).join("cab-quantum/mszip_lzx_qtm.cab");
    let output = tempdir()?;
    let entries = run(&mixed, Some(output.path()), None)?;
    assert_eq!(entries.len(), 3);
    assert_eq!(fs::metadata(output.path().join("qtm.txt"))?.len(), 59);
    compare_with_7zip(&mixed, &entries, output.path())?;
    let spanning = Path::new(&root).join("cab-spanning/split-3.cab");
    let full = tempdir()?;
    let entries = run(&spanning, Some(full.path()), None)?;
    assert_eq!(entries.len(), 6);
    assert_eq!(entries.iter().map(|e| e.size.unwrap()).sum::<u64>(), 140128);
    compare_with_7zip(
        &Path::new(&root).join("cab-spanning/split-1.cab"),
        &entries,
        full.path(),
    )?;
    Ok(())
}

fn compare_with_7zip(input: &Path, entries: &[Entry], dir: &Path) -> Result<()> {
    for entry in entries {
        let out = Command::new("7zz")
            .args(["x", "-so", "-bd", "--"])
            .arg(input)
            .arg(&entry.name)
            .output()?;
        ensure!(out.status.success(), "7zz failed on {}", entry.name);
        let bytes = fs::read(dir.join(&entry.name))?;
        ensure!(bytes == out.stdout, "7zz mismatch on {}", entry.name);
    }
    Ok(())
}
