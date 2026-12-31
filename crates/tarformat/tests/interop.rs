//! External programs are independent test oracles only. Neither archive direction
//! reuses 3Zip as its own reference. Run with bsdtar, gzip, bzip2, xz and zstd on PATH.

use anyhow::{Context as _, Result, ensure};
use std::{
    collections::HashSet,
    fs::{self, File},
    path::Path,
    process::{Command, Stdio},
};
use zipbase::{Context, Entry, Format, Options, Sink, Source};

fn reference(tool: &str, args: &[&str], dir: &Path, input: Option<&Path>) -> Result<Vec<u8>> {
    let stdin = match input {
        Some(path) => Stdio::from(File::open(path)?),
        None => Stdio::null(),
    };
    let out = Command::new(tool)
        .args(args)
        .current_dir(dir)
        .env("COPYFILE_DISABLE", "1")
        .stdin(stdin)
        .output()
        .with_context(|| format!("{tool} elindítása sikertelen"))?;
    ensure!(
        out.status.success(),
        "{tool} {args:?} hibával állt le: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(out.stdout)
}

fn source(root: &Path, name: &str) -> Result<Source> {
    let path = root.join(name);
    let meta = path.metadata()?;
    Ok(Source {
        path,
        name: name.into(),
        is_dir: meta.is_dir(),
        size: if meta.is_dir() { 0 } else { meta.len() },
    })
}

fn read(
    file: &Path,
    destination: Option<&Path>,
    selected: Option<&HashSet<String>>,
) -> Result<Vec<Entry>> {
    if let Some(dir) = destination {
        fs::create_dir(dir)?;
    }
    let ctx = Context::default();
    let mut sink = Sink::new(&ctx, destination, selected);
    tarformat::read(file, None, &mut sink)?;
    sink.finish()
}

fn payload() -> Vec<u8> {
    // Cross both TAR's 512-byte records and typical codec buffer boundaries.
    let mut bytes = "Árvíztűrő tükörfúrógép\n".repeat(12_000).into_bytes();
    bytes.extend(0u8..=255);
    bytes.push(0);
    bytes
}

fn check_tree(dest: &Path, sources: &[Source]) -> Result<()> {
    for src in sources {
        let path = dest.join(&src.name);
        if src.is_dir {
            ensure!(path.is_dir(), "Hiányzó könyvtár: {}", path.display());
        } else {
            ensure!(
                fs::read(&path)? == fs::read(&src.path)?,
                "A fájl eltér az eredetitől: {}",
                src.name
            );
        }
    }
    Ok(())
}

fn tar_case(format: Format, extension: &str, codec: Option<&str>) -> Result<()> {
    let work = tempfile::tempdir()?;
    let root = work.path();
    let src = root.join("src");
    let doc = "docs/első tervlap.txt";
    let long = format!("docs/{}.bin", "adat".repeat(29));
    fs::create_dir_all(src.join("docs/empty"))?;
    fs::write(src.join(doc), "Próba\n")?;
    fs::write(src.join(&long), payload())?;
    fs::write(src.join("empty.bin"), [])?;
    let sources = ["docs", "docs/empty", doc, &long, "empty.bin"]
        .into_iter()
        .map(|name| source(&src, name))
        .collect::<Result<Vec<_>>>()?;

    // 3Zip -> reference decoder -> bsdtar.
    let native = root.join(format!("native.{extension}"));
    tarformat::create(
        &native,
        &sources,
        &Options::new(format),
        &Context::default(),
    )?;
    let external_output = root.join("bsdtar");
    fs::create_dir(&external_output)?;
    let plain = if let Some(tool) = codec {
        let dest = root.join("decoded.tar");
        fs::write(&dest, reference(tool, &["-dc"], root, Some(&native))?)?;
        dest
    } else {
        native
    };
    reference("bsdtar", &["-xf", "-"], &external_output, Some(&plain))?;
    check_tree(&external_output, &sources)?;

    // bsdtar -> reference encoder -> 3Zip, including listing and selection.
    let tar = reference("bsdtar", &["-cf", "-", "docs", "empty.bin"], &src, None)?;
    let external = root.join(format!("reference.{extension}"));
    let archive = if let Some(tool) = codec {
        let raw = root.join("raw.tar");
        fs::write(&raw, tar)?;
        reference(tool, &["-c"], root, Some(&raw))?
    } else {
        tar
    };
    fs::write(&external, archive)?;
    let listing = read(&external, None, None)?;
    assert_eq!(listing.len(), sources.len());
    for item in &sources {
        ensure!(
            listing
                .iter()
                .any(|e| e.name == item.name && e.is_dir == item.is_dir),
            "Hiányzó bejegyzés: {}",
            item.name
        );
    }
    let all = root.join("all");
    read(&external, Some(&all), None)?;
    check_tree(&all, &sources)?;
    let subset = root.join("subset");
    read(
        &external,
        Some(&subset),
        Some(&HashSet::from([doc.to_string()])),
    )?;
    assert_eq!(fs::read(subset.join(doc))?, fs::read(src.join(doc))?);
    assert!(!subset.join("empty.bin").exists() && !subset.join(&long).exists());
    Ok(())
}

fn stream_case(format: Format, tool: &str) -> Result<()> {
    let work = tempfile::tempdir()?;
    let root = work.path();
    let first = root.join("sample.bin");
    let second = root.join("next.bin");
    let body = payload();
    let suffix = b"\x00tail\xff";
    fs::write(&first, &body)?;
    fs::write(&second, suffix)?;
    let file = format!("sample.bin.{}", format.extension());
    let native = root.join(&file);
    let sources = [source(root, "sample.bin")?];
    tarformat::create(
        &native,
        &sources,
        &Options::new(format),
        &Context::default(),
    )?;
    ensure!(
        reference(tool, &["-dc"], root, Some(&native))? == body,
        "A külső {tool} más adatot bontott ki"
    );

    let mut encoded = reference(tool, &["-c"], root, Some(&first))?;
    let input = root.join("reference");
    fs::create_dir(&input)?;
    let external = input.join(file);
    fs::write(&external, &encoded)?;
    let listing = read(&external, None, None)?;
    assert_eq!(listing.len(), 1);
    assert_eq!(listing[0].name, "sample.bin");
    let all = root.join("all");
    read(&external, Some(&all), None)?;
    ensure!(
        fs::read(all.join("sample.bin"))? == body,
        "Eltérő adatfolyam"
    );

    encoded.extend(reference(tool, &["-c"], root, Some(&second))?);
    fs::write(&external, encoded)?;
    let combined = root.join("combined");
    read(&external, Some(&combined), None)?;
    let bytes = fs::read(combined.join("sample.bin"))?;
    ensure!(
        bytes.strip_prefix(body.as_slice()) == Some(suffix.as_slice()),
        "Az összefűzött {tool} adatfolyam hibás vagy hiányos"
    );

    // Empty files still require a valid encoder trailer and an output member.
    let empty = root.join("empty");
    fs::create_dir(&empty)?;
    fs::write(empty.join("blank"), [])?;
    let blank = empty.join(format!("blank.{}", format.extension()));
    tarformat::create(
        &blank,
        &[source(&empty, "blank")?],
        &Options::new(format),
        &Context::default(),
    )?;
    assert!(reference(tool, &["-dc"], &empty, Some(&blank))?.is_empty());
    fs::write(
        &external,
        reference(tool, &["-c"], &empty, Some(&empty.join("blank")))?,
    )?;
    let extracted = root.join("empty-output");
    read(&external, Some(&extracted), None)?;
    assert_eq!(fs::metadata(extracted.join("sample.bin"))?.len(), 0);
    Ok(())
}

#[test]
fn tar() -> Result<()> {
    tar_case(Format::Tar, "tar", None)
}

#[test]
fn tgz_alias() -> Result<()> {
    tar_case(Format::TarGz, "tgz", Some("gzip"))
}

macro_rules! interop {
    ($tar:ident, $raw:ident, $tarfmt:ident, $fmt:ident, $tool:literal) => {
        #[test]
        fn $tar() -> Result<()> {
            tar_case(Format::$tarfmt, Format::$tarfmt.extension(), Some($tool))
        }
        #[test]
        fn $raw() -> Result<()> {
            stream_case(Format::$fmt, $tool)
        }
    };
}

interop!(tar_gz, gz, TarGz, Gz, "gzip");
interop!(tar_bz2, bz2, TarBz2, Bz2, "bzip2");
interop!(tar_xz, xz, TarXz, Xz, "xz");
interop!(tar_zst, zst, TarZst, Zst, "zstd");

// Cross the parallel thresholds, a full gzip batch and a partial final block.
// Use different bytes in each block so transposed chunks cannot pass.
fn large_stream(format: Format, tool: &str, level: zipbase::Level) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut state = 0x1534_fed2_u32;
    let mut data = vec![0; (9 << 20) + 513];
    for bytes in data.chunks_mut(4) {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        bytes.copy_from_slice(&state.to_le_bytes()[..bytes.len()]);
    }
    let name = "nagy-árvíz.bin";
    fs::write(root.join(name), &data)?;
    let path = root.join(format!("{name}.{}", format.extension()));
    let mut opts = Options::new(format);
    opts.level = level;
    let ctx = Context::default();
    tarformat::create(&path, &[source(root, name)?], &opts, &ctx)?;
    assert_eq!(ctx.bytes(), data.len() as u64);
    let plain = reference(tool, &["-dc"], root, Some(&path))?;
    if format.single() {
        assert!(plain == data);
    } else {
        let tar = root.join("reference.tar");
        fs::write(&tar, plain)?;
        assert!(reference("bsdtar", &["-xOf", "-"], root, Some(&tar))? == data);
    }
    // A standalone listing drops the consumer without draining the stream.
    assert_eq!(read(&path, None, None)?[0].name, name);
    let out = root.join("roundtrip");
    read(&path, Some(&out), None)?;
    assert!(fs::read(out.join(name))? == data);

    let mut archive = fs::read(&path)?;
    // A Bzip2 stream may end in up to seven padding bits. Damage a
    // checksum byte instead of a padding bit.
    let offset = if matches!(format, Format::Bz2 | Format::TarBz2) {
        2
    } else {
        1
    };
    let at = archive.len() - offset;
    archive[at] ^= 1;
    fs::write(&path, archive)?;
    assert!(read(&path, Some(&root.join("bad")), None).is_err());
    Ok(())
}

#[test]
fn large_gzip_members() -> Result<()> {
    large_stream(Format::Gz, "gzip", zipbase::Level::Balanced)?;
    large_stream(Format::TarGz, "gzip", zipbase::Level::Fast)
}

#[test]
fn large_zstd_frames() -> Result<()> {
    large_stream(Format::Zst, "zstd", zipbase::Level::Fast)?;
    large_stream(Format::TarZst, "zstd", zipbase::Level::Balanced)
}

#[test]
fn zstd_preserves_repeated_history() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut block = Vec::new();
    for i in 0..262144_u32 {
        block.extend_from_slice(&i.wrapping_mul(2654435761).to_le_bytes());
    }
    let data = block.repeat(35);
    fs::write(root.join("repeat"), &data)?;
    let path = root.join("repeat.zst");
    tarformat::create(
        &path,
        &[source(root, "repeat")?],
        &Options::new(Format::Zst),
        &Context::default(),
    )?;
    assert!(path.metadata()?.len() < (2 << 20));
    assert!(reference("zstd", &["-dc"], root, Some(&path))? == data);
    Ok(())
}

#[test]
fn large_xz_blocks() -> Result<()> {
    large_stream(Format::Xz, "xz", zipbase::Level::Balanced)?;
    large_stream(Format::TarXz, "xz", zipbase::Level::Fast)
}

#[test]
fn large_bzip2_blocks() -> Result<()> {
    large_stream(Format::Bz2, "bzip2", zipbase::Level::Fast)?;
    large_stream(Format::TarBz2, "bzip2", zipbase::Level::Balanced)
}

#[test]
fn xz_checks_and_concatenated_streams() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let data = payload();
    let original = root.join("original");
    fs::write(&original, &data)?;
    let path = root.join("sample.xz");
    let mut streams = Vec::new();
    for check in ["crc32", "crc64", "sha256"] {
        let member = reference(
            "xz",
            &["-c", "--block-size=64KiB", &format!("--check={check}")],
            root,
            Some(&original),
        )?;
        streams.extend(member);
        streams.extend([0; 4]);
    }
    fs::write(&path, &streams)?;
    let out = root.join("out");
    read(&path, Some(&out), None)?;
    assert!(fs::read(out.join("sample"))? == data.repeat(3));
    // Reject a damaged body in the last stream with an otherwise valid index.
    let last = streams
        .windows(6)
        .rposition(|v| v == b"\xfd7zXZ\0")
        .unwrap();
    streams[last + 32] ^= 1;
    fs::write(&path, streams)?;
    assert!(read(&path, Some(&root.join("bad")), None).is_err());
    Ok(())
}

#[test]
fn strong_xz_and_bzip2_roundtrip() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let data = payload();
    fs::write(root.join("source"), &data)?;
    for (fmt, tool) in [(Format::Xz, "xz"), (Format::Bz2, "bzip2")] {
        let mut opts = Options::new(fmt);
        opts.level = zipbase::Level::Strong;
        let archive = root.join(format!("source.{}", fmt.extension()));
        tarformat::create(
            &archive,
            &[source(root, "source")?],
            &opts,
            &Context::default(),
        )?;
        assert!(reference(tool, &["-dc"], root, Some(&archive))? == data);
        let out = root.join(tool);
        read(&archive, Some(&out), None)?;
        assert!(fs::read(out.join("source"))? == data);
    }
    Ok(())
}
