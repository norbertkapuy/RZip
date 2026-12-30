use anyhow::Result;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};
pub use zipbase::{Context, Entry, Format, Level, Options};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Split {
    None,
    Volumes(u64),
    Independent(u64),
}
#[derive(Debug)]
pub struct TooLarge {
    pub name: String,
    pub size: u64,
    pub limit: u64,
}
impl std::fmt::Display for TooLarge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "A(z) {} önálló csomagként {} bájt, a korlát {} bájt.",
            self.name, self.size, self.limit
        )
    }
}
impl std::error::Error for TooLarge {}
mod intake;
mod publish;
use anyhow::{Context as _, bail, ensure};
pub use intake::{detect, stem};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use zipbase::{Sink, Source};

fn encode(out: &Path, sources: &[Source], opts: &Options, ctx: &Context) -> Result<()> {
    ctx.check()?;
    match opts.format {
        Format::Zip => zipformat::create(out, sources, opts, ctx),
        Format::Seven => sevenformat::create(out, sources, opts, ctx),
        Format::Rar => rarformat::create(out, sources, opts, ctx),
        _ if opts.format.writable() => tarformat::create(out, sources, opts, ctx),
        _ => bail!("A formátum csak olvasásra használható."),
    }
}

fn read(input: &Path, password: Option<&str>, sink: &mut Sink<'_>) -> Result<()> {
    sink.check()?;
    ensure!(
        input.symlink_metadata()?.is_file(),
        "Válasszon egy archívumfájlt."
    );
    match detect(input).context("Ismeretlen archívumformátum.")? {
        Format::Zip => zipformat::read(input, password, sink),
        Format::Seven => sevenformat::read(input, password, sink),
        Format::Rar => rarformat::read(input, password, sink),
        fmt if fmt.writable() => tarformat::read(input, password, sink),
        _ => extraformat::read(input, password, sink),
    }
}
pub fn list(input: &Path, password: Option<&str>, ctx: &Context) -> Result<Vec<Entry>> {
    let mut sink = Sink::new(ctx, None, None);
    read(input, password, &mut sink)?;
    sink.finish()
}

fn stage(parent: &Path) -> Result<tempfile::TempDir> {
    let d = tempfile::Builder::new()
        .prefix(".3Zip-")
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir_in(parent)
        .context("A célmappában nem hozható létre munkakönyvtár.")?;
    Ok(d)
}

pub fn extract(
    input: &Path,
    destination: &Path,
    password: Option<&str>,
    selected: Option<&HashSet<String>>,
    ctx: &Context,
) -> Result<Vec<Entry>> {
    ctx.check()?;
    let parent = publish::parent_of(destination)?;
    let dir = stage(parent)?;
    let dest = dir.path().join("output");
    fs::create_dir(&dest)?;
    let mut sink = Sink::new(ctx, Some(&dest), selected);
    read(input, password, &mut sink)?;
    let entries = sink.finish()?;
    publish::publish(&[(dest, destination.to_path_buf())], ctx)?;
    Ok(entries)
}

/// Publish complete top-level entries only. Never merge existing directories.
pub fn extract_here(
    input: &Path,
    parent: &Path,
    password: Option<&str>,
    ctx: &Context,
) -> Result<()> {
    let staging = stage(parent)?;
    let output = staging.path().join("contents");
    extract(input, &output, password, None, ctx)?;
    let pairs = fs::read_dir(output)?
        .map(|entry| {
            let item = entry?;
            Ok((item.path(), parent.join(item.file_name())))
        })
        .collect::<Result<Vec<_>>>()?;
    publish::publish(&pairs, ctx)
}

#[test]
fn finder_extract_no_overwrite() -> Result<()> {
    let root = tempfile::tempdir()?;
    let dir = root.path();
    let ctx = Context::default();
    let a = dir.join("ár víz %.txt");
    let b = dir.join("second");
    fs::write(&a, b"first")?;
    fs::write(&b, b"original")?;
    for format in [Format::Zip, Format::Seven] {
        let archive = dir.join(format!("test.{}", format.extension()));
        create(
            &[a.clone(), b.clone()],
            &archive,
            &Options::new(format),
            Split::None,
            &ctx,
        )?;
        fs::remove_file(&a)?;
        fs::write(&b, b"keep")?;
        assert!(extract_here(&archive, dir, None, &ctx).is_err());
        assert!(!a.exists());
        assert_eq!(fs::read(&b)?, b"keep");
        fs::remove_file(&b)?;
        extract_here(&archive, dir, None, &ctx)?;
        assert_eq!(fs::read(&a)?, b"first");
        assert_eq!(fs::read(&b)?, b"original");
    }
    Ok(())
}

/// Pack whole files in order. Estimate group boundaries from input sizes, then
/// check each *closed* archive. Bisect oversized groups so headers and AES tags
/// cannot invalidate the promised upper bound.
fn independent(
    path: &Path,
    sources: &[Source],
    opts: &Options,
    limit: u64,
    ctx: &Context,
) -> Result<()> {
    // Implicit parent directories are restored on extraction. Include only
    // leaf directories, to avoid a whole part containing just the parent of
    // a large file that compresses down to one small archive.
    let sources: Vec<_> = sources
        .iter()
        .enumerate()
        .filter(|(i, s)| {
            !s.is_dir
                || !sources.get(i + 1).is_some_and(|next| {
                    next.name
                        .strip_prefix(&s.name)
                        .is_some_and(|tail| tail.starts_with('/'))
                })
        })
        .map(|(_, s)| s.clone())
        .collect();
    let base = path
        .file_stem()
        .and_then(|n| n.to_str())
        .context("Hibás fájlnév.")?;
    let mut ranges = Vec::new();
    let mut start = 0;
    let mut estimate = 0u64;
    for (i, s) in sources.iter().enumerate() {
        let cost = s.size.saturating_add(160 + 2 * s.name.len() as u64);
        if i > start && estimate.saturating_add(cost) > limit {
            ranges.push(start..i);
            start = i;
            estimate = 0;
        }
        estimate = estimate.saturating_add(cost);
    }
    ranges.push(start..sources.len());
    ranges.reverse();
    let mut part = 1;
    while let Some(range) = ranges.pop() {
        ctx.check()?;
        let out = path.with_file_name(format!("{base}_{part:03}.{}", opts.format.extension()));
        let group = &sources[range.clone()];
        encode(&out, group, opts, ctx)?;
        let size = out.metadata()?.len();
        if size <= limit {
            part += 1;
            continue;
        }
        fs::remove_file(out)?;
        if group.len() == 1 {
            return Err(TooLarge {
                name: group[0].name.clone(),
                size,
                limit,
            }
            .into());
        }
        let mid = range.start + group.len() / 2;
        ranges.push(mid..range.end);
        ranges.push(range.start..mid);
    }
    Ok(())
}

pub fn create(
    inputs: &[PathBuf],
    output: &Path,
    opts: &Options,
    split: Split,
    ctx: &Context,
) -> Result<Vec<PathBuf>> {
    ctx.check()?;
    let format = opts.format;
    ensure!(
        format.writable(),
        "A választott formátum csak kibontásra használható."
    );
    ensure!(
        opts.volume.is_none(),
        "A kötetméretet a darabolási módnál adja meg."
    );
    ensure!(
        opts.password.is_none() || format.protected(),
        "Ehhez a formátumhoz nem választható jelszó."
    );
    ensure!(
        opts.password.as_deref() != Some(""),
        "A jelszó nem lehet üres."
    );
    let limit = match split {
        Split::None => None,
        Split::Volumes(n) | Split::Independent(n) => {
            ensure!(
                format.protected() && n >= 65536,
                "ZIP, 7z vagy RAR formátumot és legalább 64 KiB részméretet válasszon."
            );
            if format == Format::Zip && matches!(split, Split::Volumes(_)) {
                ensure!(
                    n <= u32::MAX as u64,
                    "A ZIP-kötet mérete legfeljebb 4 294 967 295 bájt lehet."
                );
            }
            Some(n)
        }
    };
    let parent = publish::parent_of(output)?;
    let leaf = output.file_name().context("Adjon meg egy fájlnevet.")?;
    ensure!(
        detect(output) == Some(format)
            || (format.single()
                && output
                    .extension()
                    .and_then(|v| v.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case(format.extension()))),
        "Az archívum kiterjesztése nem felel meg a formátumnak."
    );
    if limit.is_some() {
        // An orphaned file beyond the end of the new set would be silently
        // consumed by some readers. Refuse even a non-overlapping stale set.
        let base = output
            .file_stem()
            .and_then(|s| s.to_str())
            .context("Érvénytelen fájlnév.")?;
        let key = zipbase::normalized_key(base);
        for item in fs::read_dir(parent)? {
            ctx.check()?;
            let candidate = item?.path();
            if detect(&candidate) != Some(format) {
                continue;
            }
            let n = zipbase::normalized_key(&stem(&candidate));
            let collision = match split {
                Split::Volumes(_) => n == key,
                Split::Independent(_) => n
                    .strip_prefix(&key)
                    .and_then(|s| s.strip_prefix('_'))
                    .is_some_and(|s| s.len() >= 3 && s.bytes().all(|c| c.is_ascii_digit())),
                Split::None => false,
            };
            ensure!(
                !collision,
                "A névhez már tartozik egy archívumrész: {}. Válasszon másik nevet.",
                candidate.display()
            );
        }
    }
    let sources = intake::collect(inputs, ctx)?;
    ensure!(
        !format.single() || (sources.len() == 1 && !sources[0].is_dir),
        "Egyetlen fájlt válasszon, mappákhoz használjon TAR-csomagot."
    );
    let work = stage(parent)?;
    let path = work.path().join(leaf);
    match split {
        Split::None => encode(&path, &sources, opts, ctx)?,
        Split::Independent(n) => independent(&path, &sources, opts, n, ctx)?,
        Split::Volumes(n) => {
            let mut cfg = opts.clone();
            cfg.volume = Some(n);
            encode(&path, &sources, &cfg, ctx)?
        }
    }
    let mut pairs = Vec::new();
    for file in fs::read_dir(work.path())? {
        let file = file?;
        ensure!(
            file.file_type()?.is_file(),
            "Váratlan elem a munkamappában."
        );
        if let Some(max) = limit {
            ensure!(
                file.metadata()?.len() <= max,
                "Az egyik kötet meghaladja a mérethatárt."
            );
        }
        fs::set_permissions(file.path(), fs::Permissions::from_mode(0o600))?;
        pairs.push((file.path(), parent.join(file.file_name())));
    }
    ensure!(!pairs.is_empty(), "Nem jött létre archívum.");
    pairs.sort_unstable();
    publish::publish(&pairs, ctx)?;
    Ok(pairs.into_iter().map(|(_, to)| to).collect())
}
