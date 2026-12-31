use anyhow::{Result, ensure};
use sevenformat::{create, read};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::process::Command;
use zipbase::{Context, Entry, Format, Level, Options, Sink, Source};

fn fixture(root: &Path) -> Result<Vec<Source>> {
    let dir = root.join("Adatok");
    fs::create_dir_all(dir.join("empty"))?;
    let data: Vec<u8> = (0..256_000u32)
        .map(|x| (x.wrapping_mul(0xb5297a4d).rotate_right(x % 31) >> 3) as u8)
        .collect();
    fs::write(dir.join("a.bin"), data)?;
    fs::write(dir.join("b.txt"), "Tervrajz 4 – Árvíztűrő tükörfúrógép")?;
    fs::write(dir.join("üres.txt"), "")?;
    [
        "Adatok",
        "Adatok/a.bin",
        "Adatok/b.txt",
        "Adatok/üres.txt",
        "Adatok/empty",
    ]
    .iter()
    .map(|name| {
        let path = root.join(name);
        let meta = path.metadata()?;
        Ok(Source {
            path,
            name: name.to_string(),
            size: if meta.is_dir() { 0 } else { meta.len() },
            is_dir: meta.is_dir(),
        })
    })
    .collect()
}

fn run(
    path: &Path,
    pw: Option<&str>,
    out: Option<&Path>,
    select: Option<&str>,
) -> Result<Vec<Entry>> {
    if let Some(root) = out {
        fs::create_dir(root)?;
    }
    let ctx = Context::default();
    let selected = select.map(|name| HashSet::from([name.to_owned()]));
    let mut sink = Sink::new(&ctx, out, selected.as_ref());
    read(path, pw, &mut sink)?;
    sink.finish()
}

fn check_output(root: &Path, files: &[Source]) -> Result<()> {
    for s in files {
        if s.is_dir {
            assert!(root.join(&s.name).is_dir())
        } else {
            ensure!(
                fs::read(root.join(&s.name))? == fs::read(&s.path)?,
                "eltérés: {}",
                s.name
            )
        }
    }
    Ok(())
}

#[test]
fn encrypted_parts_and_selection() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let p = temp.path();
    let src = fixture(p)?;
    let mut opts = Options::new(Format::Seven);
    opts.level = Level::Fast;
    opts.password = Some("árvíz17".into());
    opts.volume = Some(16_384);
    let pw = opts.password.as_deref();
    let first = p.join("teszt.7z.001");
    let second = p.join("teszt.7z.002");
    let ctx = Context::default();
    create(&p.join("teszt.7z"), &src, &opts, &ctx)?;
    assert_eq!(ctx.bytes(), src.iter().map(|s| s.size).sum());
    assert_eq!(first.metadata()?.len(), 16_384);
    for f in p.read_dir()? {
        let f = f?;
        if f.file_type()?.is_file() {
            assert!(f.metadata()?.len() <= 16_384)
        }
    }
    for wrong in [None, Some("incorrect")] {
        let err = run(&first, wrong, None, None).unwrap_err();
        assert!(err.to_string().contains("jelszó"), "{err:#}");
    }
    assert_eq!(run(&first, pw, None, None)?.len(), src.len());
    let partial = p.join("partial");
    run(&second, pw, Some(&partial), Some("Adatok/b.txt"))?;
    check_output(&partial, &src[2..3])?;
    assert_eq!(partial.join("Adatok").read_dir()?.count(), 1);
    let prefix = p.join("prefix");
    run(&first, pw, Some(&prefix), Some("Adatok/a.bin"))?;
    check_output(&prefix, &src[1..2])?;
    assert_eq!(prefix.join("Adatok").read_dir()?.count(), 1);
    let all = p.join("all");
    run(&first, pw, Some(&all), None)?;
    check_output(&all, &src)?;
    fs::remove_file(second)?;
    let err = run(&first, pw, None, None).unwrap_err();
    assert!(err.to_string().contains(".002"), "{err:#}");
    Ok(())
}

#[test]
fn plain_and_corrupt() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let p = temp.path();
    let src = fixture(p)?;
    let path = p.join("simple.7z");
    let mut opts = Options::new(Format::Seven);
    opts.level = Level::Strong;
    create(&path, &src, &opts, &Context::default())?;
    let all = p.join("all");
    run(&path, None, Some(&all), None)?;
    check_output(&all, &src)?;
    let mut bytes = fs::read(&path)?;
    bytes[70] ^= 7;
    fs::write(&path, bytes)?;
    assert!(run(&path, None, Some(&p.join("damaged")), None).is_err());
    Ok(())
}

#[test]
fn cancellation_and_credentials() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let p = temp.path();
    let src = fixture(p)?;
    let dest = p.join("test.7z");
    let mut opts = Options::new(Format::Seven);
    let ctx = Context::default();
    ctx.cancel();
    assert!(create(&dest, &src, &opts, &ctx).is_err());
    opts.password = Some(String::new());
    assert!(create(&dest, &src, &opts, &Context::default()).is_err());
    opts.password = Some(String::from("nonempty"));
    create(&dest, &src[3..], &opts, &Context::default())?;
    assert!(run(&dest, None, None, None).is_err());
    let out = p.join("empty");
    run(&dest, opts.password.as_deref(), Some(&out), None)?;
    check_output(&out, &src[3..])?;
    Ok(())
}

#[test]
fn unsafe_entry_is_refused() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let path = root.join("unsafe.7z");
    let mut w = sevenz_rust2::ArchiveWriter::create(&path)?;
    w.push_archive_entry(
        sevenz_rust2::ArchiveEntry::new_file("../blocked"),
        Some(&b"data"[..]),
    )?;
    w.finish()?;
    assert!(run(&path, None, Some(&root.join("extracted")), None).is_err());
    assert!(!root.join("blocked").exists());
    Ok(())
}

#[test]
#[ignore = "A külső 7zz ellenőrző eszközt igényli."]
fn interop_7zz() -> Result<()> {
    fn reference(root: &Path, args: &[&str]) -> Result<()> {
        let output = Command::new("7zz").current_dir(root).args(args).output()?;
        ensure!(
            output.status.success(),
            "7zz: {} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(())
    }
    for password in [None, Some("minta123")] {
        for split in [true, false] {
            let tmp = tempfile::tempdir()?;
            let p = tmp.path();
            let src = fixture(p)?;
            let mut opts = Options::new(Format::Seven);
            opts.password = password.map(String::from);
            opts.volume = split.then_some(65536);
            create(&p.join("local.7z"), &src, &opts, &Context::default())?;
            let mut extract = vec![
                "x",
                "-y",
                "-oexternal",
                if split { "local.7z.001" } else { "local.7z" },
            ];
            let mut archive = vec!["a", "-t7z", "-mx=3", "foreign.7z", "Adatok"];
            if password.is_some() {
                extract.push("-pminta123");
                archive.extend_from_slice(&["-pminta123", "-mhe=on"]);
            }
            if split {
                archive.push("-v64k")
            }
            reference(p, &extract)?;
            check_output(&p.join("external"), &src)?;
            reference(p, &archive)?;
            let input = p.join(if split {
                "foreign.7z.001"
            } else {
                "foreign.7z"
            });
            run(&input, password, Some(&p.join("ours")), None)?;
            check_output(&p.join("ours"), &src)?;
            eprintln!(
                "Kétirányú 7zz-próba: védelem={}, többkötetes={}",
                password.is_some(),
                split
            );
        }
    }
    Ok(())
}

#[test]
fn encrypted_body_with_clear_header() -> Result<()> {
    use sevenz_rust2::{
        ArchiveEntry, ArchiveWriter,
        encoder_options::{AesEncoderOptions, Lzma2Options},
    };
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("public-names.7z");
    let mut w = ArchiveWriter::create(&path)?;
    w.set_content_methods(vec![
        AesEncoderOptions::new("content".into()).into(),
        Lzma2Options::from_level(1).into(),
    ]);
    w.set_encrypt_header(false);
    w.push_archive_entry(ArchiveEntry::new_file("plain.txt"), Some(&b"test"[..]))?;
    w.finish()?;
    assert_eq!(run(&path, None, None, None)?[0].name, "plain.txt");
    let err = run(&path, None, Some(&temp.path().join("missing")), None).unwrap_err();
    assert!(err.to_string().contains("jelszó"), "{err:#}");
    let err = run(
        &path,
        Some("incorrect"),
        Some(&temp.path().join("wrong")),
        None,
    )
    .unwrap_err();
    assert!(err.to_string().contains("jelszó"), "{err:#}");
    let good = temp.path().join("good");
    run(&path, Some("content"), Some(&good), None)?;
    assert_eq!(fs::read(good.join("plain.txt"))?, b"test");
    Ok(())
}

#[test]
fn large_lzma2_stream() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let mut files = fixture(root)?;
    let bytes = fs::read(&files[1].path)?.repeat(40);
    fs::write(&files[1].path, &bytes)?;
    files[1].size = bytes.len() as u64;
    let out = root.join("large.7z");
    let ctx = Context::default();
    let opts = Options::new(Format::Seven);
    create(&out, &files, &opts, &ctx)?;
    let extracted = root.join("result");
    run(&out, None, Some(&extracted), None)?;
    check_output(&extracted, &files)
}

#[test]
fn no_link_or_existing_destination() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let src = fixture(root)?;
    let link = root.join("link");
    std::os::unix::fs::symlink(&src[1].path, &link)?;
    let mut unsafe_source = src[1].clone();
    unsafe_source.path = link;
    let ctx = Context::default();
    let opts = Options::new(Format::Seven);
    assert!(create(&root.join("link.7z"), &[unsafe_source], &opts, &ctx).is_err());
    let existing = root.join("existing.7z");
    fs::write(&existing, b"keep")?;
    assert!(create(&existing, &src, &opts, &ctx).is_err());
    assert_eq!(fs::read(&existing)?, b"keep");
    Ok(())
}

#[test]
fn stored_payload_keeps_password_protection() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let mut files = fixture(root)?;
    // Reproducible, incompressible test data, never used for keys or passwords.
    let mut n = 0x2545_f491_4f6c_dd1du64;
    let bytes = (0..49152)
        .flat_map(|_| {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            n.to_le_bytes()
        })
        .collect::<Vec<_>>();
    fs::write(&files[1].path, &bytes)?;
    files[1].size = bytes.len() as u64;
    let archive = root.join("preserved.7z");
    let mut opts = Options::new(Format::Seven);
    opts.password = Some("test-key-only".into());
    create(&archive, &files, &opts, &Context::default())?;
    let meta =
        sevenz_rust2::Archive::read(&mut fs::File::open(&archive)?, &"test-key-only".into())?;
    assert_eq!(meta.blocks.len(), 2);
    for (index, entry) in meta.files.iter().enumerate() {
        if entry.has_stream {
            assert!(meta.is_file_encrypted(index), "{}", entry.name)
        }
    }
    assert!(run(&archive, None, None, None).is_err());
    let extracted = root.join("readback");
    run(&archive, opts.password.as_deref(), Some(&extracted), None)?;
    check_output(&extracted, &files)
}

fn noisy_bytes(n: usize) -> Vec<u8> {
    let mut state = 0x9dfa558e_u32;
    (0..n)
        .map(|_| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            (state >> 24) as u8
        })
        .collect()
}

#[test]
fn solid_text_metadata_selection_and_store() -> Result<()> {
    for with_store in [false, true] {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let mut files = fixture(root)?;
        let text = (0..40000)
            .map(|i| format!("{i},test-{},value-{}\n", i % 239, i % 787))
            .collect::<String>();
        for (i, s) in files.iter_mut().enumerate() {
            if s.size == 0 {
                continue;
            }
            if with_store && i == 1 {
                fs::write(&s.path, noisy_bytes(512 << 10))?;
            } else {
                fs::write(&s.path, &text)?;
            }
            s.size = s.path.metadata()?.len();
        }
        let path = root.join("text.7z");
        let ctx = Context::default();
        create(&path, &files, &Options::new(Format::Seven), &ctx)?;
        assert_eq!(ctx.bytes(), files.iter().map(|s| s.size).sum::<u64>());
        let archive =
            sevenz_rust2::Archive::read(&mut fs::File::open(&path)?, &Default::default())?;
        assert_eq!(archive.blocks.len(), if with_store { 2 } else { 1 });
        let out = root.join("all");
        assert_eq!(run(&path, None, Some(&out), None)?.len(), files.len());
        check_output(&out, &files)?;
        let one = root.join("single");
        run(&path, None, Some(&one), Some("Adatok/b.txt"))?;
        assert_eq!(fs::read_to_string(one.join("Adatok/b.txt"))?, text);
        assert!(!one.join("Adatok/a.bin").exists());
    }
    Ok(())
}

#[test]
fn mixed_solid_crc_and_partial_extraction() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let mut files = fixture(root)?;
    for s in files.iter_mut().filter(|s| s.size != 0) {
        let mut bytes = noisy_bytes(1536 << 10);
        bytes.resize(3 << 20, 0);
        fs::write(&s.path, &bytes)?;
        s.size = bytes.len() as u64;
    }
    let path = root.join("mixed.7z");
    create(
        &path,
        &files,
        &Options::new(Format::Seven),
        &Context::default(),
    )?;
    let archive = sevenz_rust2::Archive::read(&mut fs::File::open(&path)?, &Default::default())?;
    assert_eq!(archive.blocks.len(), 1);
    assert!((1 << 20..5 << 20).contains(&archive.pack_sizes()[0]));
    let out = root.join("out");
    run(&path, None, Some(&out), None)?;
    check_output(&out, &files)?;
    let selection = root.join("selection");
    run(&path, None, Some(&selection), Some("Adatok/b.txt"))?;
    assert!(!selection.join("Adatok/a.bin").exists());
    assert_eq!(
        fs::read(selection.join("Adatok/b.txt"))?,
        fs::read(&files[2].path)?
    );
    let mut content = fs::read(&path)?;
    content[1024] ^= 1;
    fs::write(&path, content)?;
    assert!(run(&path, None, Some(&root.join("bad")), None).is_err());
    Ok(())
}

#[test]
fn shared_hint_is_never_proof_of_equality() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let mut files = fixture(root)?;
    let original = noisy_bytes((1 << 20) + 381);
    let mut changed = original.clone();
    changed[65519] ^= 1;
    changed[65520] ^= 1;
    *changed.last_mut().unwrap() ^= 1;
    let mut unrelated = noisy_bytes(original.len());
    for x in &mut unrelated {
        *x ^= 0xa5;
    }
    let hint = (original.len() - 16384) / 2;
    unrelated[hint..hint + 8].copy_from_slice(&original[hint..hint + 8]);
    for (s, data) in files[1..3].iter_mut().zip([&original, &changed]) {
        fs::write(&s.path, data)?;
        s.size = data.len() as u64;
    }
    for (name, data) in [("third", &changed), ("collision", &unrelated)] {
        let path = root.join(name);
        fs::write(&path, data)?;
        files.push(Source {
            name: name.into(),
            path,
            size: data.len() as u64,
            is_dir: false,
        });
    }
    let path = root.join("copies.7z");
    let ctx = Context::default();
    create(&path, &files, &Options::new(Format::Seven), &ctx)?;
    assert_eq!(ctx.bytes(), 4 * original.len() as u64);
    assert!(path.metadata()?.len() < 3 << 20);
    let all = root.join("all");
    run(&path, None, Some(&all), None)?;
    check_output(&all, &files)?;
    let selected = root.join("only");
    run(&path, None, Some(&selected), Some("third"))?;
    assert_eq!(fs::read(selected.join("third"))?, changed);
    assert!(!selected.join("Adatok/a.bin").exists());
    let mut bytes = fs::read(&path)?;
    bytes[1000] ^= 1;
    fs::write(&path, bytes)?;
    assert!(run(&path, None, Some(&root.join("broken")), None).is_err());
    Ok(())
}

#[test]
fn delta_is_per_block_and_preserves_encryption() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let mut files = fixture(root)?;
    let data: Vec<_> = (0..1024)
        .flat_map(|y| {
            (0..1024).flat_map(move |x| [(x + y) as u8, (x + 3 * y) as u8, (x * y / 512) as u8])
        })
        .collect();
    fs::write(&files[1].path, &data)?;
    files[1].size = data.len() as u64;
    for protected in [false, true] {
        let mut opts = Options::new(Format::Seven);
        if protected {
            opts.password = Some("delta-test".into());
            opts.volume = Some(16384);
        }
        let base = root.join(format!("delta-{protected}.7z"));
        create(&base, &files, &opts, &Context::default())?;
        let path = if protected {
            base.with_extension("7z.001")
        } else {
            base
        };
        if protected {
            assert!(run(&path, None, None, None).is_err());
            assert!(run(&path, Some("wrong"), None, None).is_err());
        } else {
            let archive =
                sevenz_rust2::Archive::read(&mut fs::File::open(&path)?, &Default::default())?;
            assert_eq!(archive.blocks.len(), 2);
            assert!(
                archive
                    .blocks
                    .iter()
                    .any(|b| b.coders.iter().any(|c| c.encoder_method_id() == [3]))
            );
            assert!(path.metadata()?.len() < 256 << 10);
        }
        let out = root.join(format!("extracted-{protected}"));
        run(&path, opts.password.as_deref(), Some(&out), None)?;
        check_output(&out, &files)?;
    }
    Ok(())
}
