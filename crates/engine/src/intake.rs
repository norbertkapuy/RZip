use crate::{Context, Format};
use anyhow::{Context as _, Result, ensure};
use std::fs;
use std::path::{Path, PathBuf};
use zipbase::{Names, Source, safe_name};

fn suffix_part(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}

fn parse(name: &str) -> Option<(Format, usize)> {
    use Format::*;
    let lower = name.to_ascii_lowercase();
    let (base, end) = lower.rsplit_once('.')?;
    if suffix_part(end) && end.len() >= 3 {
        if let Some(b) = base.strip_suffix(".7z") {
            return Some((Seven, b.len()));
        }
        if let Some(b) = base.strip_suffix(".zip") {
            return Some((Zip, b.len()));
        }
    }
    if end.len() >= 3 && end.strip_prefix('z').is_some_and(suffix_part) {
        return Some((Zip, base.len()));
    }
    if end.len() >= 3 && end.strip_prefix('r').is_some_and(suffix_part) {
        return Some((Rar, base.len()));
    }
    if end == "rar"
        && let Some((b, n)) = base.rsplit_once(".part")
        && suffix_part(n)
    {
        return Some((Rar, b.len()));
    }
    let alias = match end {
        "tgz" => Some(TarGz),
        "tbz2" | "tbz" => Some(TarBz2),
        "txz" => Some(TarXz),
        "tzst" => Some(TarZst),
        _ => None,
    };
    if let Some(fmt) = alias {
        return Some((fmt, base.len()));
    }
    Format::WRITABLE
        .into_iter()
        .chain([Iso, Cab, Cpio, Xar])
        .find_map(|f| {
            let b = lower.strip_suffix(f.extension())?.strip_suffix('.')?;
            Some((f, b.len()))
        })
}
pub fn detect(input: &Path) -> Option<Format> {
    parse(input.file_name()?.to_str()?).map(|v| v.0)
}
pub fn stem(input: &Path) -> String {
    let n = input
        .file_name()
        .and_then(|v| v.to_str())
        .unwrap_or("Archívum");
    let base = parse(n).map_or(n, |(_, i)| &n[..i]);
    if base.trim().is_empty() || matches!(base, "." | "..") {
        "Archívum".to_owned()
    } else {
        base.to_owned()
    }
}
pub(crate) fn collect(inputs: &[PathBuf], ctx: &Context) -> Result<Vec<Source>> {
    let mut names = Names::default();
    let mut out = Vec::new();
    let mut stack = inputs
        .iter()
        .rev()
        .map(|p| (p.clone(), String::new()))
        .collect::<Vec<_>>();
    let mut total = 0u64;
    while let Some((path, prefix)) = stack.pop() {
        ctx.check()?;
        let meta = fs::symlink_metadata(&path)
            .with_context(|| format!("Nem olvasható: {}", path.display()))?;
        ensure!(
            meta.is_file() || meta.is_dir(),
            "Hivatkozás vagy különleges fájl nem csomagolható: {}",
            path.display()
        );
        let leaf = path
            .file_name()
            .and_then(|n| n.to_str())
            .context("Hiányzó vagy nem UTF-8 fájlnév.")?;
        ensure!(!leaf.contains('\\'), "Nem támogatott fájlnév: {leaf}");
        let name = safe_name(&format!("{prefix}{leaf}"))?;
        names.add(&name, meta.is_dir())?;
        let size = if meta.is_file() { meta.len() } else { 0 };
        total = total.checked_add(size).context("Túl nagy bemenet.")?;
        if meta.is_dir() {
            let mut children = Vec::new();
            for entry in
                fs::read_dir(&path).with_context(|| format!("A mappa nem listázható: {name}"))?
            {
                ctx.check()?;
                ensure!(
                    children.len() + stack.len() + out.len() < 1_000_000,
                    "Túl sok fájl."
                );
                children.push(entry?.path());
            }
            children.sort_unstable();
            let prefix = format!("{name}/");
            stack.extend(children.into_iter().rev().map(|p| (p, prefix.clone())));
        }
        out.push(Source {
            path,
            name,
            is_dir: meta.is_dir(),
            size,
        });
    }
    ensure!(!out.is_empty(), "Válasszon legalább egy fájlt vagy mappát.");
    ctx.set_total(total);
    Ok(out)
}

#[test]
fn suffixes() {
    for (name, expected) in [
        ("Árvíz.7Z.002", Format::Seven),
        ("Árvíz.part02.rar", Format::Rar),
        ("Árvíz.tar.gz", Format::TarGz),
        ("Árvíz.z01", Format::Zip),
        ("Árvíz.TGZ", Format::TarGz),
    ] {
        assert_eq!(detect(Path::new(name)), Some(expected));
        assert_eq!(stem(Path::new(name)), "Árvíz");
    }
}
