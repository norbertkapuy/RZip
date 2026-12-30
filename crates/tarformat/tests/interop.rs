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
