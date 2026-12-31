use anyhow::{Result, ensure};
use rarformat::{create, read};
use std::collections::HashSet;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use zipbase::{Context, Format, Level, Options, Sink, Source};

fn make_files(dir: &Path) -> Result<Vec<Source>> {
    let mut list = Vec::new();
    let mut place = |name: &str, data: Option<&[u8]>| -> Result<()> {
        let path = dir.join(name);
        if let Some(data) = data {
            fs::write(&path, data)?;
        } else {
            fs::create_dir(&path)?;
        }
        list.push(Source {
            path,
            name: name.into(),
            is_dir: data.is_none(),
            size: data.map_or(0, |d| d.len() as u64),
        });
        Ok(())
    };
    place("folder", None)?;
    place("folder/Üres", None)?;
    place("folder/test.txt", Some(&b"3Zip".repeat(4_000)))?;
    place("empty.txt", Some(b""))?;
    let mut x = 1u32;
    let payload: Vec<u8> = (0..185_000)
        .map(|_| {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            (x >> 24) as u8
        })
        .collect();
    place("photo.bin", Some(&payload))?;
    Ok(list)
}

fn list(path: &Path, password: Option<&str>) -> Result<Vec<zipbase::Entry>> {
    let ctx = Context::default();
    let mut sink = Sink::new(&ctx, None, None);
    read(path, password, &mut sink)?;
    sink.finish()
}

fn extract(
    path: &Path,
    password: Option<&str>,
    selection: Option<&HashSet<String>>,
) -> Result<tempfile::TempDir> {
    let ctx = Context::default();
    let dest = tempfile::tempdir()?;
    let mut sink = Sink::new(&ctx, Some(dest.path()), selection);
    read(path, password, &mut sink)?;
    sink.finish()?;
    Ok(dest)
}

fn make_archive(dir: &Path, sources: &[Source], opts: &Options) -> Result<Vec<PathBuf>> {
    let dest = dir.join("sample.rar");
    let ctx = Context::default();
    create(&dest, sources, opts, &ctx)?;
    let total: u64 = sources.iter().map(|s| s.size).sum();
    assert_eq!(ctx.bytes(), total);
    let volumes = rar_rs::discover_volumes(&dest);
    if let Some(limit) = opts.volume {
        assert!(volumes.len() >= 3, "{volumes:?}");
        for v in &volumes {
            assert!(fs::metadata(v)?.len() <= limit);
        }
    } else {
        assert_eq!(volumes, vec![dest]);
    }
    Ok(volumes)
}

fn scenarios(external: Option<PathBuf>) -> Result<()> {
    for pass in [None, Some("demo123")] {
        for volume in [None, Some(64 * 1024)] {
            let dir = tempfile::tempdir()?;
            let sources = make_files(dir.path())?;
            let mut opts = Options::new(Format::Rar);
            opts.password = pass.map(str::to_owned);
            opts.volume = volume;
            let vols = make_archive(dir.path(), &sources, &opts)?;
            let first = &vols[0];
            assert_eq!(list(first, pass)?.len(), sources.len());
            if pass.is_some() {
                let err = list(first, None).unwrap_err();
                assert!(err.to_string().to_lowercase().contains("jelszó"), "{err:#}");
                assert!(list(first, Some("invalid")).is_err());
            }
            let dest = extract(first, pass, None)?;
            for s in &sources {
                let file = dest.path().join(&s.name);
                if s.is_dir {
                    assert!(file.is_dir());
                } else {
                    assert_eq!(fs::read(&s.path)?, fs::read(file)?);
                }
            }
            if let Some(tool) = &external {
                for src in sources.iter().filter(|s| !s.is_dir) {
                    let mut cmd = Command::new(tool);
                    cmd.args(["x", "-so", "-bd"]);
                    if pass.is_some() {
                        cmd.arg("-pdemo123");
                    }
                    let result = cmd.arg(first).arg(&src.name).output()?;
                    ensure!(
                        result.status.success(),
                        "{}",
                        String::from_utf8_lossy(&result.stderr)
                    );
                    assert!(result.stdout == fs::read(&src.path)?);
                }
                let mut cmd = Command::new(tool);
                cmd.arg("t").arg("-bd");
                if pass.is_some() {
                    cmd.arg("-pdemo123");
                }
                let test = cmd.arg(first).output()?;
                ensure!(
                    test.status.success(),
                    "{}",
                    String::from_utf8_lossy(&test.stderr)
                );
                println!(
                    "RAR5 encrypted={} volumes={} max_bytes={} 7zz test + all 3 file contents identical",
                    pass.is_some(),
                    vols.len(),
                    vols.iter()
                        .map(|p| fs::metadata(p).unwrap().len())
                        .max()
                        .unwrap()
                );
            }
            if volume.is_some() {
                let tail = vols.last().unwrap();
                let only = HashSet::from(["photo.bin".to_owned()]);
                let d = extract(tail, pass, Some(&only))?;
                assert!(!d.path().join("folder/test.txt").exists());
                assert_eq!(fs::metadata(d.path().join("photo.bin"))?.len(), 185_000);
                fs::remove_file(&vols[1])?;
                assert!(extract(first, pass, None).is_err());
                assert!(extract(tail, pass, None).is_err());
            }
        }
    }
    Ok(())
}

#[test]
fn corrupt_stored_volume_and_interrupted_series() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let sources = make_files(dir.path())?;
    let mut opts = Options::new(Format::Rar);
    opts.volume = Some(64 * 1024);
    let volumes = make_archive(dir.path(), &sources, &opts)?;
    let archive = rar_rs::ArchiveReader::open(&volumes[0])?;
    let e = archive.entry(archive.unique_entry("photo.bin")?)?;
    assert_eq!(e.method(), 0, "test must exercise STORE streaming");
    let part = &e.chunks()[1];
    let path = &volumes[part.volume_index];
    let mut raw = fs::read(path)?;
    raw[part.data_offset as usize + 20] ^= 0x40;
    fs::write(path, &raw)?;
    assert!(extract(&volumes[0], None, None).is_err());
    raw[part.data_offset as usize + 20] ^= 0x40;
    fs::write(path, &raw)?;
    fs::remove_file(volumes.last().unwrap())?;
    assert!(extract(&volumes[0], None, None).is_err());
    Ok(())
}

#[test]
fn reject_links_and_preserve_existing_output() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let out = dir.path().join("link.rar");
    let mut writer = rar_rs::ArchiveWriter::create(&out)?;
    writer.add_redirect(rar_rs::RedirectMember::new(
        "link",
        rar_rs::RedirectType::UnixSymlink,
        "target",
    ))?;
    writer.finish()?;
    assert!(extract(&out, None, None).is_err());
    let original = fs::read(&out)?;
    let sources = make_files(dir.path())?;
    assert!(
        create(
            &out,
            &sources,
            &Options::new(Format::Rar),
            &Context::default()
        )
        .is_err()
    );
    assert_eq!(original, fs::read(&out)?);
    Ok(())
}

#[test]
fn normal_encrypted_split_and_missing() -> Result<()> {
    scenarios(None)
}

#[test]
fn empty_password_cancel_and_profiles() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let f = dir.path().join("blank");
    fs::write(&f, [])?;
    let sources = [Source {
        path: f,
        name: "á.txt".into(),
        is_dir: false,
        size: 0,
    }];
    let mut opts = Options::new(Format::Rar);
    let dest = dir.path().join("stopped.rar");
    let ctx = Context::default();
    opts.password = Some(String::new());
    assert!(create(&dest, &sources, &opts, &ctx).is_err());
    opts.password = None;
    ctx.cancel();
    assert!(create(&dest, &sources, &opts, &ctx).is_err());
    assert!(!dest.exists());
    for level in [Level::Fast, Level::Strong] {
        let root = tempfile::tempdir()?;
        opts.level = level;
        let archive = make_archive(root.path(), &sources, &opts)?;
        assert_eq!(list(&archive[0], None)?[0].name, "á.txt");
        assert!(
            extract(&archive[0], None, None)?
                .path()
                .join("á.txt")
                .is_file()
        );
    }
    Ok(())
}

#[test]
#[ignore = "Set THREEZIP_7ZZ to a RAR-enabled, independent 7-Zip binary"]
fn external_7zip_reads_our_outputs() -> Result<()> {
    scenarios(Some(std::env::var("THREEZIP_7ZZ")?.into()))
}

#[test]
#[ignore = "Creates a 128 MiB temporary STORE archive for memory profiling"]
fn large_store_stream() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let src = tmp.path().join("media.bin");
    let archive = tmp.path().join("media.rar");
    let size = 128 * 1024 * 1024;
    let mut source = fs::File::create(&src)?;
    let mut expected = crc32fast::Hasher::new();
    let mut data = vec![0_u8; 256 * 1024];
    for i in 0..size / data.len() {
        data[..8].copy_from_slice(&(i as u64).to_le_bytes());
        expected.update(&data);
        source.write_all(&data)?;
    }
    drop(source);
    let opts = rar_rs::EntryWriteOptions::new().compression_level(rar_rs::CompressionLevel::STORE);
    let mut writer = rar_rs::ArchiveWriter::create(&archive)?;
    writer.add_path_as_with(&src, "media.bin", opts)?;
    writer.finish()?;
    fs::remove_file(src)?;
    let dir = extract(&archive, None, None)?;
    let mut output = fs::File::open(dir.path().join("media.bin"))?;
    assert_eq!(output.metadata()?.len(), size as u64);
    let mut crc = crc32fast::Hasher::new();
    loop {
        let n = output.read(&mut data)?;
        if n == 0 {
            break;
        }
        crc.update(&data[..n]);
    }
    assert_eq!(crc.finalize(), expected.finalize());
    Ok(())
}

#[test]
#[ignore = "Set THREEZIP_JUNRAR to the Junrar test fixture directory"]
fn read_external_rar4_and_rar5() -> Result<()> {
    let root = PathBuf::from(std::env::var("THREEZIP_JUNRAR")?);
    let tool = std::env::var("THREEZIP_7ZZ")?;
    for name in [
        "rar4.rar",
        "rar5.rar",
        "rar4-solid.rar",
        "rar5-solid.rar",
        "rar4-encrypted-junrar.rar",
        "rar5-encrypted-junrar.rar",
        "rar4-password-junrar.rar",
        "rar5-password-junrar.rar",
        "vols.part1.rar",
    ] {
        let path = root.join(name);
        let pass = name.contains("junrar").then_some("junrar");
        let files = list(&path, pass)?;
        let d = extract(&path, pass, None)?;
        ensure!(!files.is_empty());
        if pass.is_some() {
            assert!(extract(&path, None, None).is_err());
            assert!(extract(&path, Some("invalid"), None).is_err());
        }
        for f in files.iter().filter(|f| !f.is_dir) {
            let output = Command::new(&tool)
                .args(["x", "-so", "-bd", "-pjunrar"])
                .arg(&path)
                .arg(&f.name)
                .output()?;
            ensure!(
                output.status.success(),
                "7zz {name} {}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(
                fs::read(d.path().join(&f.name))? == output.stdout,
                "{name} {}",
                f.name
            );
        }
        println!("{name}: {} files identical to 7-Zip", files.len());
    }
    Ok(())
}

#[test]
fn sampled_store_keeps_password_and_crc_checks() -> Result<()> {
    let mut state = 42u32;
    for protected in [false, true] {
        let dir = tempfile::tempdir()?;
        let mut sources = Vec::new();
        for n in 0..4 {
            let name = format!("part-{n}");
            let path = dir.path().join(&name);
            let data: Vec<_> = (0..300_000)
                .map(|_| {
                    state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                    (state >> 24) as u8
                })
                .collect();
            fs::write(&path, &data)?;
            sources.push(Source {
                path,
                name,
                is_dir: false,
                size: data.len() as u64,
            });
        }
        let mut opts = Options::new(Format::Rar);
        opts.password = protected.then(|| "test-only".to_owned());
        let volumes = make_archive(dir.path(), &sources, &opts)?;
        let path = &volumes[0];
        let password = opts.password.as_deref();
        let out = extract(path, password, None)?;
        for src in &sources {
            assert_eq!(fs::read(out.path().join(&src.name))?, fs::read(&src.path)?);
        }
        if protected {
            assert!(extract(path, None, None).is_err());
            assert!(extract(path, Some("incorrect"), None).is_err());
        } else {
            let archive = rar_rs::ArchiveReader::open(path)?;
            let entry = archive.entry(archive.unique_entry("part-3")?)?;
            assert_eq!(entry.method(), 0);
            let mut raw = fs::read(path)?;
            raw[entry.chunks()[0].data_offset as usize + 123] ^= 1;
            fs::write(path, raw)?;
            assert!(extract(path, None, None).is_err());
        }
    }
    Ok(())
}

#[test]
fn similar_text_and_stored_members_survive_reordering() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut files = make_files(root)?;
    let text = (0..24000)
        .map(|n| format!("{n},item-{},{}\n", n % 137, n * 17))
        .collect::<String>()
        .into_bytes();
    let mut state = 123u32;
    let noise: Vec<_> = (0..400000)
        .map(|_| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            (state >> 24) as u8
        })
        .collect();
    fs::write(&files[2].path, &text)?;
    files[2].size = text.len() as u64;
    fs::write(&files[4].path, &noise)?;
    files[4].size = noise.len() as u64;
    let mut changed = text.clone();
    changed[0] = b'9';
    let name = "folder/új.csv";
    let path = root.join(name);
    fs::write(&path, &changed)?;
    files.push(Source {
        name: name.into(),
        path,
        size: changed.len() as u64,
        is_dir: false,
    });
    let opts = Options::new(Format::Rar);
    let archive = make_archive(root, &files, &opts)?;
    let arc = &archive[0];
    let reader = rar_rs::ArchiveReader::open(arc)?;
    assert!(reader.is_solid());
    assert_eq!(reader.entry(reader.unique_entry("photo.bin")?)?.method(), 0);
    let out = extract(arc, None, None)?;
    for s in &files {
        if s.is_dir {
            assert!(out.path().join(&s.name).is_dir());
        } else {
            assert_eq!(fs::read(out.path().join(&s.name))?, fs::read(&s.path)?);
        }
    }
    let one = extract(arc, None, Some(&HashSet::from([name.to_owned()])))?;
    assert_eq!(fs::read(one.path().join(name))?, changed);
    assert!(!one.path().join("folder/test.txt").exists());
    let offset = reader.entry(reader.unique_entry(name)?)?.chunks()[0].data_offset;
    drop(reader);
    let mut bytes = fs::read(arc)?;
    bytes[offset as usize + 2] ^= 1;
    fs::write(arc, bytes)?;
    assert!(extract(arc, None, None).is_err());
    Ok(())
}

#[test]
fn strong_repeats_are_bounded_and_store_remains_fast() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut state = 81u32;
    let mut payload: Vec<_> = (0..350_000)
        .map(|_| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            (state >> 24) as u8
        })
        .collect();
    let mut members = Vec::new();
    for i in 0..4 {
        let name = format!("rev{i}.bin");
        let path = root.join(&name);
        payload[i * 57] ^= 1;
        fs::write(&path, &payload)?;
        members.push(Source {
            path,
            name,
            is_dir: false,
            size: payload.len() as u64,
        });
    }
    for level in [Level::Balanced, Level::Strong] {
        let mut opts = Options::new(Format::Rar);
        opts.level = level;
        let arc = root.join(format!("{level:?}.rar"));
        create(&arc, &members, &opts, &Context::default())?;
        let reader = rar_rs::ArchiveReader::open(&arc)?;
        assert_eq!(reader.is_solid(), level == Level::Strong);
        if level == Level::Strong {
            assert!(arc.metadata()?.len() < 700_000);
        }
        let out = extract(&arc, None, None)?;
        for src in &members {
            assert_eq!(fs::read(out.path().join(&src.name))?, fs::read(&src.path)?);
        }
    }
    let mut opts = Options::new(Format::Rar);
    opts.level = Level::Strong;
    opts.password = Some("test-only".into());
    let path = root.join("protected.rar");
    create(&path, &members, &opts, &Context::default())?;
    assert!(extract(&path, Some("incorrect"), None).is_err());
    let out = extract(&path, opts.password.as_deref(), None)?;
    assert_eq!(fs::read(out.path().join("rev3.bin"))?, payload);
    Ok(())
}

#[test]
#[ignore = "Requires macOS bsdtar and the independent RAR-enabled 7-Zip"]
fn external_readers_restore_empty_files_and_solid_history() -> Result<()> {
    for solid in [false, true] {
        let root = tempfile::tempdir()?;
        let mut files = make_files(root.path())?;
        let long_name = format!("folder/{}", "a".repeat(155));
        let long_path = root.path().join(&long_name);
        fs::write(&long_path, [])?;
        files.push(Source {
            name: long_name,
            path: long_path,
            size: 0,
            is_dir: false,
        });
        if solid {
            for s in files.iter_mut().filter(|s| s.size > 0) {
                let payload = b"2026-12-31,000123,abc,4567\n".repeat(12000);
                fs::write(&s.path, &payload)?;
                s.size = payload.len() as u64;
            }
        }
        let volumes = make_archive(root.path(), &files, &Options::new(Format::Rar))?;
        let arc = &volumes[0];
        assert_eq!(rar_rs::ArchiveReader::open(arc)?.is_solid(), solid);
        let mut readers = [
            Command::new("bsdtar"),
            Command::new(std::env::var("THREEZIP_7ZZ")?),
        ];
        readers[0].arg("-xf").arg(arc);
        readers[1].arg("x").arg(arc);
        for mut cmd in readers {
            let dest = tempfile::tempdir()?;
            let result = cmd.current_dir(dest.path()).output()?;
            ensure!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            for s in &files {
                let path = dest.path().join(&s.name);
                if s.is_dir {
                    assert!(path.is_dir());
                } else {
                    assert_eq!(fs::read(path)?, fs::read(&s.path)?);
                }
            }
        }
    }
    Ok(())
}
