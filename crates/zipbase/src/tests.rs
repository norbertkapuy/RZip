use super::*;
use tempfile::tempdir;
#[test]
fn rejects_paths_on_both_platforms() {
    for s in [
        "",
        ".",
        "..",
        "a/../secret",
        "a\\..\\b",
        "C:\\bad",
        "/usr/tmp",
        "\\\\net\\d",
        "x:y",
        "abc\0def",
    ] {
        assert!(safe_name(s).is_err(), "{s:?}");
    }
    assert_eq!(safe_name("./irány/teszt\\abc").unwrap(), "irány/teszt/abc");
}
#[test]
fn name_conflicts_include_parents() -> Result<()> {
    for (first, second) in [
        ("a/b", "a"),
        ("a", "a/b"),
        ("a", "A"),
        ("Ő/1", "O\u{30b}/2"),
        ("Ő/1", "ő/2"),
        ("x", "x"),
    ] {
        let mut names = Names::default();
        names.add(first, false)?;
        assert!(names.add(second, false).is_err(), "{first} + {second}");
    }
    Ok(())
}
#[test]
fn simulated_disk_full_short_and_excess_entries() -> Result<()> {
    let dir = tempdir()?;
    let ctx = Context::default();
    let mut sink = Sink::new(&ctx, Some(dir.path()), None);
    sink.remaining = Some(5);
    assert!(sink.begin("file1", false, Some(12)).is_err());
    assert!(!dir.path().join("file1").exists());
    assert!(sink.begin("file2", false, None)?);
    sink.write_all(b"12345")?;
    assert!(sink.write_all(b"6").is_err());
    sink.finish()?;
    let mut sink = Sink::new(&ctx, Some(dir.path()), None);
    assert!(sink.begin("file3", false, Some(5))?);
    assert!(sink.write_all(b"123456").is_err());
    sink.write_all(b"x")?;
    assert!(sink.finish().is_err());
    Ok(())
}
#[test]
fn cancelled_during_io() -> Result<()> {
    let dir = tempdir()?;
    let ctx = Context::default();
    let mut sink = Sink::new(&ctx, Some(dir.path()), None);
    sink.begin("contents", false, None)?;
    sink.write_all(b"test")?;
    ctx.cancel_flag().store(true, Relaxed);
    assert!(sink.write_all(b"other").is_err());
    assert!(sink.finish().is_err());
    assert_eq!(ctx.bytes(), 4);
    Ok(())
}

#[test]
fn sampling_preserves_order_and_strong_mode() -> Result<()> {
    use crate::probe::{Packing, packing};
    let root = tempdir()?;
    let ctx = Context::default();
    let mut state = 17u32;
    let noise: Vec<u8> = (0..512 * 1024)
        .map(|_| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            (state >> 24) as u8
        })
        .collect();
    let mut sources = Vec::new();
    for i in 0..8 {
        let path = root.path().join(i.to_string());
        let data = match i % 4 {
            0 => noise.clone(),
            1 => (0..30000)
                .map(|j| format!("{j},sensor,{i},item\n"))
                .collect::<String>()
                .into_bytes(),
            2 => vec![0; 524288],
            _ => vec![0; 32],
        };
        fs::write(&path, &data)?;
        sources.push(Source {
            path,
            name: i.to_string(),
            size: data.len() as u64,
            is_dir: false,
        });
    }
    for format in [Format::Seven, Format::Rar] {
        assert_eq!(
            packing(&sources, Level::Strong, &ctx, format)?,
            vec![Packing::Compress; 8]
        );
        assert_eq!(
            packing(&sources, Level::Balanced, &ctx, format)?,
            [
                Packing::Store(if format == Format::Seven {
                    let pos = (noise.len() - 16384) / 2;
                    u64::from_le_bytes(noise[pos..pos + 8].try_into().unwrap())
                } else {
                    0
                }),
                Packing::Text,
                Packing::Compress,
                Packing::Compress
            ]
            .repeat(2)
        );
        let selected = packing(&sources, Level::Fast, &ctx, format)?;
        assert_eq!(selected[0], Packing::Store(0));
    }
    fs::remove_file(&sources[4].path)?;
    assert!(packing(&sources, Level::Balanced, &ctx, Format::Seven).is_err());
    ctx.cancel();
    assert!(packing(&sources, Level::Strong, &ctx, Format::Rar).is_err());
    Ok(())
}

#[test]
fn short_chain_requires_digits_in_every_window() -> Result<()> {
    use crate::probe::{Packing, packing};
    let root = tempdir()?;
    let ctx = Context::default();
    let path = root.path().join("log");
    let mut data = (0..30000)
        .map(|i| format!("{i:06},item,{:07}\n", i * 31))
        .collect::<String>()
        .into_bytes();
    let sources = [Source {
        path: path.clone(),
        name: "log".into(),
        size: data.len() as u64,
        is_dir: false,
    }];
    fs::write(&path, &data)?;
    let plan = |format| packing(&sources, Level::Balanced, &ctx, format);
    assert_eq!(plan(Format::Seven)?, [Packing::NumericText]);
    assert_eq!(plan(Format::Rar)?, [Packing::Text]);
    let start = data.len() / 2 - 8192;
    data[start..start + 16384].fill(b'x');
    fs::write(&path, data)?;
    assert_eq!(plan(Format::Seven)?, [Packing::Text]);
    Ok(())
}
