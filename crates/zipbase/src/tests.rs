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
