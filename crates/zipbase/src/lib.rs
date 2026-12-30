pub mod probe;
use anyhow::{Context as _, Result, ensure};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
};
use unicode_normalization::UnicodeNormalization;
#[derive(Clone, Debug)]
pub struct Source {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub size: Option<u64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Level {
    Fast,
    #[default]
    Balanced,
    Strong,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Zip,
    Seven,
    Rar,
    Tar,
    TarGz,
    TarBz2,
    TarXz,
    TarZst,
    Gz,
    Bz2,
    Xz,
    Zst,
    Iso,
    Cab,
    Cpio,
    Xar,
}
impl Format {
    pub const WRITABLE: [Self; 12] = [
        Self::Zip,
        Self::Seven,
        Self::Rar,
        Self::Tar,
        Self::TarGz,
        Self::TarBz2,
        Self::TarXz,
        Self::TarZst,
        Self::Gz,
        Self::Bz2,
        Self::Xz,
        Self::Zst,
    ];
    pub fn extension(self) -> &'static str {
        use Format::*;
        match self {
            Zip => "zip",
            Seven => "7z",
            Rar => "rar",
            Tar => "tar",
            TarGz => "tar.gz",
            TarBz2 => "tar.bz2",
            TarXz => "tar.xz",
            TarZst => "tar.zst",
            Gz => "gz",
            Bz2 => "bz2",
            Xz => "xz",
            Zst => "zst",
            Iso => "iso",
            Cab => "cab",
            Cpio => "cpio",
            Xar => "xar",
        }
    }
    pub fn single(self) -> bool {
        matches!(self, Self::Gz | Self::Bz2 | Self::Xz | Self::Zst)
    }
    pub fn protected(self) -> bool {
        matches!(self, Self::Zip | Self::Seven | Self::Rar)
    }
    pub fn writable(self) -> bool {
        Self::WRITABLE.contains(&self)
    }
}
#[derive(Clone)]
pub struct Options {
    pub format: Format,
    pub level: Level,
    pub password: Option<String>,
    pub volume: Option<u64>,
}
impl Options {
    pub fn new(format: Format) -> Self {
        Self {
            format,
            level: Level::Balanced,
            password: None,
            volume: None,
        }
    }
}
impl Drop for Options {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.password.zeroize();
    }
}
#[derive(Default, Debug)]
struct State {
    stop: Arc<AtomicBool>,
    bytes: AtomicU64,
    total: AtomicU64,
}
#[derive(Clone, Default, Debug)]
pub struct Context(Arc<State>);
impl Context {
    pub fn bytes(&self) -> u64 {
        self.0.bytes.load(Relaxed)
    }
    pub fn total(&self) -> u64 {
        self.0.total.load(Relaxed)
    }
    pub fn set_total(&self, size: u64) {
        self.0.total.store(size, Relaxed)
    }
    pub fn progress(&self, n: u64) {
        self.0.bytes.fetch_add(n, Relaxed);
    }
    pub fn cancel(&self) {
        self.0.stop.store(true, Relaxed)
    }
    pub fn cancelled(&self) -> bool {
        self.0.stop.load(Relaxed)
    }
    pub fn check(&self) -> Result<()> {
        ensure!(!self.cancelled(), "A művelet megszakítva.");
        Ok(())
    }
    pub fn copy<R: Read + ?Sized, W: Write + ?Sized>(&self, r: &mut R, w: &mut W) -> Result<u64> {
        let mut buf = vec![0; 256 * 1024];
        let mut bytes = 0;
        loop {
            self.check()?;
            let n = r.read(&mut buf)?;
            if n == 0 {
                break;
            }
            w.write_all(&buf[..n])?;
            self.progress(n as u64);
            bytes += n as u64;
        }
        Ok(bytes)
    }
}
impl Context {
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.0.stop.clone()
    }
    pub fn threads(&self) -> usize {
        let n = std::thread::available_parallelism().map_or(4, usize::from);
        std::env::var("THREEZIP_THREADS")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(n.min(8))
            .clamp(1, n)
    }
}
pub fn normalized_key(name: &str) -> String {
    name.nfc().flat_map(char::to_lowercase).collect()
}

/// Interpret DOS separators as directory boundaries too. Never discard an unsafe prefix.
pub fn safe_name(raw: &str) -> Result<String> {
    ensure!(
        raw.len() <= 4096
            && !raw.starts_with(['/', '\\'])
            && !raw.contains(':')
            && !raw.chars().any(|c| c.is_control()),
        "Nem biztonságos elérési út az archívumban."
    );
    let mut name = String::new();
    for (i, p) in raw.split(['/', '\\']).enumerate() {
        ensure!(
            i < 256 && p != ".." && p.len() <= 255,
            "Érvénytelen vagy túl hosszú elérési út."
        );
        if p == "." || p.is_empty() {
            continue;
        }
        if !name.is_empty() {
            name.push('/')
        }
        name.push_str(p);
    }
    ensure!(!name.is_empty(), "Üres fájlnév.");
    Ok(name)
}
const MAX_ENTRIES: usize = 1_000_000;
const MAX_NAME_BYTES: usize = 128 * 1024 * 1024;

#[derive(Default)]
pub struct Names {
    // One entry for each actual or implied directory, to detect file/directory conflicts in either order.
    seen: HashMap<String, (String, bool, bool)>,
    name_bytes: usize,
}
impl Names {
    pub fn add(&mut self, name: &str, is_dir: bool) -> Result<()> {
        for end in name
            .match_indices('/')
            .map(|(i, _)| i)
            .chain(std::iter::once(name.len()))
        {
            let part = &name[..end];
            let explicit = end == name.len();
            let dir = !explicit || is_dir;
            let key = normalized_key(part);
            if let Some((prev, prev_dir, prev_explicit)) = self.seen.get_mut(&key) {
                ensure!(
                    *prev == part && *prev_dir == dir && !(explicit && *prev_explicit),
                    "Ütköző elérési utak: {prev} és {part}"
                );
                *prev_explicit |= explicit;
            } else {
                self.name_bytes += part.len();
                ensure!(
                    self.seen.len() < MAX_ENTRIES && self.name_bytes <= MAX_NAME_BYTES,
                    "Túl sok bejegyzés vagy túl nagy névjegyzék."
                );
                self.seen.insert(key, (part.to_owned(), dir, explicit));
            }
        }
        Ok(())
    }
}
/// Destination must be an empty, private staging directory. Never follows archive links.
pub struct Sink<'a> {
    ctx: &'a Context,
    root: Option<&'a Path>,
    selection: Option<&'a HashSet<String>>,
    entries: Vec<Entry>,
    names: Names,
    file: Option<BufWriter<File>>,
    written: u64,
    remaining: Option<u64>,
    buffer: Vec<u8>,
}
impl<'a> Sink<'a> {
    pub fn new(
        ctx: &'a Context,
        root: Option<&'a Path>,
        selection: Option<&'a HashSet<String>>,
    ) -> Self {
        Self {
            ctx,
            root,
            selection,
            entries: Vec::new(),
            names: Names::default(),
            file: None,
            written: 0,
            remaining: None,
            buffer: Vec::new(),
        }
    }
    pub fn context(&self) -> &Context {
        self.ctx
    }
    pub fn listing(&self) -> bool {
        self.root.is_none()
    }
    pub fn check(&self) -> Result<()> {
        self.ctx.check()
    }
    pub fn wants(&self, name: &str) -> bool {
        if self.listing() {
            return false;
        }
        let Some(sel) = self.selection else {
            return true;
        };
        let Ok(clean) = safe_name(name) else {
            return false;
        };
        sel.contains(&clean)
            || clean
                .match_indices('/')
                .any(|(i, _)| sel.contains(&clean[..i]))
    }
    fn close_entry(&mut self) -> Result<()> {
        if let Some(mut out) = self.file.take() {
            out.flush()?;
            if let Some(entry) = self.entries.last_mut() {
                if let Some(n) = entry.size {
                    ensure!(n == self.written, "Hiányos vagy hibás fájl: {}", entry.name);
                } else {
                    entry.size = Some(self.written);
                }
            }
        }
        self.written = 0;
        Ok(())
    }
    pub fn begin(&mut self, raw: &str, is_dir: bool, size: Option<u64>) -> Result<bool> {
        self.check()?;
        self.close_entry()?;
        if is_dir && matches!(raw, "." | "./") {
            return Ok(false);
        }
        let name = safe_name(raw)?;
        self.names.add(&name, is_dir)?;
        self.entries.push(Entry {
            name: name.clone(),
            is_dir,
            size,
        });
        let Some(root) = self.root else {
            return Ok(false);
        };
        if !self.wants(&name) {
            return Ok(false);
        }
        let path = root.join(&name);
        let parent = if is_dir {
            path.as_path()
        } else {
            path.parent().context("Nincs szülőmappa.")?
        };
        fs::create_dir_all(parent)?;
        if is_dir {
            return Ok(false);
        }
        if self.remaining.is_none() {
            let available = fs2::available_space(root)?;
            self.remaining =
                Some(available.saturating_sub((available / 100).min(256 * 1024 * 1024)));
        }
        ensure!(
            size.unwrap_or(0) <= self.remaining.unwrap_or_default(),
            "Nincs elég szabad tárhely a kibontáshoz."
        );
        let mut open = File::options();
        open.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            open.mode(0o600);
        }
        self.file = Some(BufWriter::new(
            open.open(&path)
                .with_context(|| format!("Nem hozható létre: {name}"))?,
        ));
        Ok(true)
    }
    pub fn copy<R: Read + ?Sized>(&mut self, r: &mut R) -> Result<u64> {
        let mut buf = std::mem::take(&mut self.buffer);
        buf.resize(256 * 1024, 0);
        let result = (|| {
            let mut n = 0;
            loop {
                self.check()?;
                let count = r.read(&mut buf)?;
                if count == 0 {
                    break;
                }
                self.write_all(&buf[..count])?;
                n += count as u64;
            }
            Ok(n)
        })();
        self.buffer = buf;
        result
    }
    pub fn finish(mut self) -> Result<Vec<Entry>> {
        self.check()?;
        self.close_entry()?;
        if let Some(sel) = self.selection {
            ensure!(
                !sel.is_empty()
                    && sel.iter().all(|n| self
                        .names
                        .seen
                        .get(&normalized_key(n))
                        .is_some_and(|(path, _, _)| path == n)),
                "A kijelölt elem nem található az archívumban."
            );
        }
        Ok(self.entries)
    }
}
impl Write for Sink<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.ctx.cancelled() {
            return Err(io::Error::other("A művelet megszakítva."));
        }
        let Some(out) = self.file.as_mut() else {
            return Err(io::Error::other("Nincs aktív kimeneti fájl."));
        };
        let len = data.len() as u64;
        if self
            .entries
            .last()
            .and_then(|e| e.size)
            .is_some_and(|n| len > n.saturating_sub(self.written))
            || len > self.remaining.unwrap_or(0)
        {
            return Err(io::Error::other(
                "Méretkorlát vagy szabad tárhely túllépése.",
            ));
        }
        let n = out.write(data)?;
        self.written += n as u64;
        if let Some(left) = self.remaining.as_mut() {
            *left -= n as u64;
        }
        self.ctx.progress(n as u64);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        if let Some(f) = &mut self.file {
            f.flush()?
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
