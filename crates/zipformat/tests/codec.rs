use std::collections::HashSet;
use std::fs::{self, File};
use std::path::Path;
use std::process::Command;

use anyhow::Result;
use zipbase::{Context, Format, Level, Options, Sink, Source};
use zipformat::{create, read};

fn sample(base: &Path, length: usize) -> Result<Vec<Source>> {
    let mut random = 7u32;
    let data: Vec<_> = (0..length)
        .map(|_| {
            random = random.wrapping_mul(1664525).wrapping_add(1013904223);
            (random >> 24) as u8
        })
        .collect();
    let mut files = vec![];
    for (name, bytes) in [
        ("Mappa", None),
        ("Mappa/Ősz.bin", Some(data.as_slice())),
        ("Mappa/üres", Some(&[])),
        ("leírás.txt", Some("Árvíz".as_bytes())),
    ] {
        let path = base.join(name);
        if let Some(bytes) = bytes {
            fs::write(&path, bytes)?
        } else {
            fs::create_dir(&path)?
        }
        files.push(Source {
            path,
            name: name.into(),
            is_dir: bytes.is_none(),
            size: bytes.map_or(0, |v| v.len() as u64),
        });
    }
    Ok(files)
}

fn extract(
    archive: &Path,
    pw: Option<&str>,
    out: &Path,
    selection: Option<&HashSet<String>>,
) -> Result<usize> {
    fs::create_dir(out)?;
    let ctx = Context::default();
    let mut sink = Sink::new(&ctx, Some(out), selection);
    read(archive, pw, &mut sink)?;
    Ok(sink.finish()?.len())
}

#[test]
fn roundtrips_and_errors() -> Result<()> {
    for password in [None, Some("körte")] {
        for limit in [None, Some(65536)] {
            let folder = tempfile::tempdir()?;
            let base = folder.path();
            let sources = sample(base, 240_000)?;
            let archive = base.join("Mentés.zip");
            let mut opts = Options::new(Format::Zip);
            opts.password = password.map(String::from);
            opts.volume = limit;
            let ctx = Context::default();
            create(&archive, &sources, &opts, &ctx)?;
            assert_eq!(ctx.bytes(), sources.iter().map(|s| s.size).sum::<u64>());
            let open = if limit.is_some() {
                archive.with_extension("z01")
            } else {
                archive.clone()
            };
            let mut index = Sink::new(&ctx, None, None);
            read(&open, None, &mut index)?;
            assert_eq!(index.finish()?.len(), 4);
            let out = base.join("out");
            assert_eq!(extract(&open, password, &out, None)?, 4);
            for s in &sources {
                if !s.is_dir {
                    assert_eq!(fs::read(&s.path)?, fs::read(out.join(&s.name))?);
                }
            }
            let one = base.join("one");
            extract(
                &archive,
                password,
                &one,
                Some(&HashSet::from(["leírás.txt".into()])),
            )?;
            assert_eq!(fs::read_to_string(one.join("leírás.txt"))?, "Árvíz");
            assert!(!one.join("Mappa").exists());
            if password.is_some() {
                assert!(extract(&archive, None, &base.join("missing_pw"), None).is_err());
                assert!(extract(&archive, Some("nem"), &base.join("wrong_pw"), None).is_err());
            }
            let target = if limit.is_some() {
                archive.with_extension("z02")
            } else {
                archive.clone()
            };
            let mut data = fs::read(&target)?;
            data[10_000] ^= 128;
            fs::write(&target, data)?;
            assert!(extract(&archive, password, &base.join("corrupt"), None).is_err());
            if limit.is_some() {
                fs::remove_file(target)?;
                let error = extract(&archive, password, &base.join("missing"), None).unwrap_err();
                assert!(format!("{error:#}").contains(".z02"));
                fs::remove_file(archive)?;
                assert!(read(&open, None, &mut Sink::new(&ctx, None, None)).is_err());
            }
        }
    }
    Ok(())
}

#[test]
fn levels_and_cancel() -> Result<()> {
    let f = tempfile::tempdir()?;
    let sources = sample(f.path(), 0)?;
    for level in [Level::Fast, Level::Balanced, Level::Strong] {
        let mut opts = Options::new(Format::Zip);
        opts.level = level;
        opts.volume = Some(65536);
        let path = f.path().join(format!("{level:?}.zip"));
        create(&path, &sources, &opts, &Context::default())?;
        assert!(!path.with_extension("z01").exists());
        extract(&path, None, &path.with_extension("out"), None)?;
    }
    let ctx = Context::default();
    ctx.cancel();
    let path = f.path().join("cancel.zip");
    assert!(create(&path, &sources, &Options::new(Format::Zip), &ctx).is_err());
    assert!(!path.exists());
    Ok(())
}

#[test]
fn reject_paths_and_links() -> Result<()> {
    use zip::write::SimpleFileOptions;
    for name in ["../escape", "/absolute", "symlink"] {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("test.zip");
        let mut archive = zip::ZipWriter::new(File::create_new(&path)?);
        if name == "symlink" {
            archive.add_symlink(name, "../escape", SimpleFileOptions::default())?;
        } else {
            archive.start_file(name, SimpleFileOptions::default())?;
        }
        archive.finish()?;
        assert!(extract(&path, None, &tmp.path().join("out"), None).is_err());
        assert!(!tmp.path().join("escape").exists());
    }
    Ok(())
}

#[test]
#[ignore = "Uses independent 7-Zip and Info-ZIP reference programs"]
fn reference_tools() -> Result<()> {
    use anyhow::ensure;
    let folder = tempfile::tempdir()?;
    let base = folder.path();
    let sources = sample(base, 412_345)?;
    let ctx = Context::default();
    for split in [None, Some(65536)] {
        for password in [None, Some("abc123")] {
            let mut opts = Options::new(Format::Zip);
            opts.volume = split;
            opts.password = password.map(String::from);
            let path = base.join(format!(
                "ours-{}-{}.zip",
                split.is_some(),
                password.is_some()
            ));
            create(&path, &sources, &opts, &ctx)?;
            let result = Command::new("7zz")
                .current_dir(base)
                .args(["t", "-pabc123"])
                .arg(&path)
                .output()?;
            ensure!(
                result.status.success(),
                "{}{}",
                String::from_utf8_lossy(&result.stdout),
                String::from_utf8_lossy(&result.stderr)
            );
        }
    }
    for (id, program, args, output) in [
        (
            "reference",
            "7zz",
            vec![
                "a",
                "-tzip",
                "-mem=AES256",
                "-pabc123",
                "reference.zip",
                "Mappa",
                "leírás.txt",
            ],
            "reference.zip",
        ),
        (
            "volumes",
            "7zz",
            vec![
                "a",
                "-tzip",
                "-mem=AES256",
                "-pabc123",
                "-v64k",
                "bytes.zip",
                "Mappa",
                "leírás.txt",
            ],
            "bytes.zip.001",
        ),
        (
            "legacy",
            "zip",
            vec![
                "-P",
                "abc123",
                "-r",
                "-s",
                "64k",
                "old.zip",
                "Mappa",
                "leírás.txt",
            ],
            "old.zip",
        ),
    ] {
        let result = Command::new(program)
            .current_dir(base)
            .args(args)
            .output()?;
        ensure!(
            result.status.success(),
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        let out = base.join(id);
        let n = extract(&base.join(output), Some("abc123"), &out, None)?;
        assert_eq!(n, 4);
        for src in sources.iter().filter(|s| !s.is_dir) {
            assert_eq!(fs::read(&src.path)?, fs::read(out.join(&src.name))?);
        }
    }
    Ok(())
}

#[test]
#[ignore = "ZIP64 volume stress test with 65536 entries"]
fn zip64_entry_count() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("many.zip");
    let sources: Vec<_> = (0..65536)
        .map(|i| Source {
            path: tmp.path().to_owned(),
            name: format!("folder{i:05}"),
            is_dir: true,
            size: 0,
        })
        .collect();
    let mut opts = Options::new(Format::Zip);
    opts.volume = Some(65536);
    let ctx = Context::default();
    create(&path, &sources, &opts, &ctx)?;
    let mut index = Sink::new(&ctx, None, None);
    read(&path, None, &mut index)?;
    assert_eq!(index.finish()?.len(), sources.len());
    let result = Command::new("7zz").args(["t"]).arg(&path).output()?;
    anyhow::ensure!(
        result.status.success(),
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(())
}

#[test]
#[ignore = "Release-only ZIP64 test. Needs 5 GiB free staging space and 7zz."]
fn zip64_large_file() -> Result<()> {
    use std::io::{Read, Seek, SeekFrom, Write};
    let tmp = tempfile::tempdir()?;
    let base = tmp.path();
    let path = base.join("sparse.bin");
    let size = (1u64 << 32) + 291_211;
    let mut file = File::create_new(&path)?;
    file.write_all(b"start")?;
    file.seek(SeekFrom::Start(size - 4))?;
    file.write_all(b"end!")?;
    drop(file);
    let source = Source {
        path: path.clone(),
        name: "sparse.bin".into(),
        is_dir: false,
        size,
    };
    let zip = base.join("large.zip");
    let ctx = Context::default();
    let mut opts = Options::new(Format::Zip);
    opts.volume = Some(512 * 1024);
    create(&zip, &[source], &opts, &ctx)?;
    assert_eq!(ctx.bytes(), size);
    assert!(zip.with_extension("z01").exists());
    let result = Command::new("7zz").arg("t").arg(&zip).output()?;
    anyhow::ensure!(
        result.status.success(),
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    let out = base.join("out");
    extract(&zip, None, &out, None)?;
    let mut a = File::open(&path)?;
    let mut b = File::open(out.join("sparse.bin"))?;
    assert_eq!(b.metadata()?.len(), size);
    let mut x = vec![0; 1 << 20];
    let mut y = vec![0; 1 << 20];
    loop {
        let n = a.read(&mut x)?;
        if n == 0 {
            break;
        }
        b.read_exact(&mut y[..n])?;
        assert!(x[..n] == y[..n]);
    }
    Ok(())
}

#[test]
fn rejects_symlink_volume() -> Result<()> {
    let root = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut opts = Options::new(Format::Zip);
    opts.volume = Some(65536);
    let path = root.path().join("archive.zip");
    create(&path, &sample(root.path(), 150_000)?, &opts, &ctx)?;
    let link = path.with_extension("z02");
    let hidden = path.with_extension("original");
    fs::rename(&link, &hidden)?;
    std::os::unix::fs::symlink(hidden, link)?;
    assert!(read(&path, None, &mut Sink::new(&ctx, None, None)).is_err());
    Ok(())
}

#[test]
fn adaptive_methods_metadata_and_split_crc() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut files = sample(root, 380_000)?;
    let records = (0..35_000)
        .map(|i| format!("{i:06},hely-{:04},{}\n", i % 431, i * 19))
        .collect::<String>()
        .into_bytes();
    let name = "Mappa/mérések.csv";
    let path = root.join(name);
    fs::write(&path, &records)?;
    files.push(Source {
        name: name.into(),
        path,
        size: records.len() as u64,
        is_dir: false,
    });
    let mut opts = Options::new(Format::Zip);
    for level in [Level::Balanced, Level::Strong] {
        opts.level = level;
        let archive = root.join(format!("{level:?}.zip"));
        let ctx = Context::default();
        create(&archive, &files, &opts, &ctx)?;
        assert_eq!(ctx.bytes(), files.iter().map(|s| s.size).sum::<u64>());
        let mut reader = zip::ZipArchive::new(File::open(&archive)?)?;
        assert_eq!(reader.len(), files.len());
        if level == Level::Balanced {
            assert_eq!(
                reader.by_index(1)?.compression(),
                zip::CompressionMethod::Stored
            );
        }
        let mut entry = reader.by_name(name)?;
        assert_eq!(entry.compression(), zip::CompressionMethod::Deflated);
        assert_eq!(entry.unix_mode(), Some(0o100644));
        assert_eq!(entry.crc32(), crc32fast::hash(&records));
        let offset = entry.data_start().unwrap();
        let mut restored = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut restored)?;
        assert_eq!(restored, records);
        let mut bytes = fs::read(&archive)?;
        bytes[offset as usize + 12] ^= 1;
        drop(entry);
        drop(reader);
        fs::write(&archive, bytes)?;
        assert!(extract(&archive, None, &root.join(format!("bad-{level:?}")), None).is_err());
    }
    opts.level = Level::Balanced;
    opts.volume = Some(65536);
    let arc = root.join("split.zip");
    create(&arc, &files, &opts, &Context::default())?;
    let dest = root.join("selected");
    extract(&arc, None, &dest, Some(&HashSet::from([name.to_owned()])))?;
    assert_eq!(fs::read(dest.join(name))?, records);
    assert!(!dest.join("Mappa/Ősz.bin").exists());
    Ok(())
}

#[test]
fn single_member_boundaries_and_size_change() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut source = Source {
        path: root.join("numbers"),
        name: "numbers".into(),
        size: 0,
        is_dir: false,
    };
    let opts = Options::new(Format::Zip);
    for n in [16383, 16384, 16385, 65535, 65536, 4 << 20, (4 << 20) + 1] {
        let data: Vec<_> = b"2026-12-31,1234567\n"
            .iter()
            .copied()
            .cycle()
            .take(n)
            .collect();
        fs::write(&source.path, &data)?;
        source.size = n as u64;
        let path = root.join(format!("{n}.zip"));
        create(
            &path,
            std::slice::from_ref(&source),
            &opts,
            &Context::default(),
        )?;
        let out = root.join(n.to_string());
        extract(&path, None, &out, None)?;
        assert_eq!(fs::read(out.join(&source.name))?, data);
    }
    source.size = 16384;
    assert!(
        create(
            &root.join("changed.zip"),
            &[source],
            &opts,
            &Context::default()
        )
        .is_err()
    );
    Ok(())
}
