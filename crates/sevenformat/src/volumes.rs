//! A multi-volume 7z is one seekable stream. The writer reserves the first
//! 32 bytes and returns to them at finish, so part 1 must not be truncated.
//! Only one part is open at any time, even for long sequences.
use anyhow::{Context as _, Result, ensure};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use zipbase::Context;

const MAX_PARTS: u64 = 100_000;
const HEADER: u64 = 32;

pub(super) fn regular(path: &Path) -> io::Result<File> {
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    if !f.metadata()?.is_file() {
        return Err(io::Error::other("A forrás nem közönséges fájl."));
    }
    Ok(f)
}

fn part_path(base: &Path, number: u64) -> PathBuf {
    let mut name = base.as_os_str().to_os_string();
    name.push(format!(".{number:03}"));
    name.into()
}

fn offset(pos: u64, len: u64, from: SeekFrom) -> io::Result<u64> {
    match from {
        SeekFrom::Start(n) => Some(n),
        SeekFrom::Current(n) => pos.checked_add_signed(n),
        SeekFrom::End(n) => len.checked_add_signed(n),
    }
    .ok_or_else(|| io::Error::other("Érvénytelen pozíció a 7z-fájlban."))
}

pub(super) struct Output<'a> {
    base: &'a Path,
    cap: u64,
    pos: u64,
    len: u64,
    count: u64,
    active: u64,
    file: File,
}

impl<'a> Output<'a> {
    pub fn new(base: &'a Path, limit: Option<u64>) -> Result<Self> {
        let cap = limit.unwrap_or(u64::MAX);
        ensure!(
            cap >= HEADER,
            "A 7z-kötetnek legalább 32 bájtosnak kell lennie."
        );
        let first = limit.map_or_else(|| base.to_owned(), |_| part_path(base, 1));
        let file = File::create_new(&first)
            .with_context(|| format!("Nem hozható létre a 7z-fájl: {}", first.display()))?;
        Ok(Self {
            base,
            cap,
            pos: 0,
            len: 0,
            count: 1,
            active: 1,
            file,
        })
    }
}

impl Seek for Output<'_> {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        self.pos = offset(self.pos, self.len, from)?;
        Ok(self.pos)
    }
}

impl Write for Output<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let n = self.pos / self.cap + 1;
        if n > MAX_PARTS || n > self.count + 1 {
            return Err(io::Error::other("Túl sok 7z-kötet. Növeld a részméretet."));
        }
        if n != self.active {
            self.file = OpenOptions::new()
                .write(true)
                .custom_flags(libc::O_NOFOLLOW)
                .create_new(n > self.count)
                .open(part_path(self.base, n))?;
            self.count = self.count.max(n);
            self.active = n;
        }
        let start = self.pos % self.cap;
        let size = buf.len().min((self.cap - start) as usize);
        let done = self.file.write_at(&buf[..size], start)?;
        self.pos += done as u64;
        self.len = self.len.max(self.pos);
        Ok(done)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

pub(super) struct Input<'a> {
    base: PathBuf,
    ends: Vec<u64>,
    pos: u64,
    active: usize,
    file: File,
    ctx: &'a Context,
}

impl<'a> Input<'a> {
    pub fn new(path: &Path, ctx: &'a Context) -> Result<Self> {
        let part = path
            .extension()
            .and_then(|s| s.to_str())
            .filter(|s| s.len() >= 3 && s.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|s| s.parse::<u64>().ok());
        let base = if part.is_some() {
            path.with_extension("")
        } else {
            path.to_owned()
        };
        let first = if part.is_some() {
            part_path(&base, 1)
        } else {
            path.to_owned()
        };
        let file = regular(&first)
            .with_context(|| format!("Hiányzó vagy nem olvasható 7z-fájl: {}", first.display()))?;
        let mut size = file.metadata()?.len();
        let mut ends = vec![size];
        if let Some(selected) = part {
            // The start header gives the absolute end of the final header.
            // Discover siblings only up to that point. Volumes may have different sizes.
            let mut start = [0; 32];
            file.read_exact_at(&mut start, 0)
                .context("A 7z első kötete csonka.")?;
            ensure!(&start[..6] == b"7z\xbc\xaf\x27\x1c", "Hibás 7z-fejléc.");
            let next = u64::from_le_bytes(start[12..20].try_into().unwrap());
            let bytes = u64::from_le_bytes(start[20..28].try_into().unwrap());
            let total = HEADER
                .checked_add(next)
                .and_then(|n| n.checked_add(bytes))
                .context("A 7z-fejléc sérült.")?;
            while size < total {
                ctx.check()?;
                let n = ends.len() as u64 + 1;
                ensure!(n <= MAX_PARTS, "Túl sok 7z-kötet.");
                let next_path = part_path(&base, n);
                let m = next_path.symlink_metadata().with_context(|| {
                    format!(
                        "Hiányzó vagy nem elérhető 7z-kötet: {}",
                        next_path.display()
                    )
                })?;
                ensure!(
                    m.is_file() && m.len() > 0,
                    "Érvénytelen 7z-kötet: {}",
                    next_path.display()
                );
                size = size.checked_add(m.len()).context("Túl nagy 7z-archívum.")?;
                ends.push(size);
            }
            ensure!(
                (1..=ends.len() as u64).contains(&selected),
                "A megadott kötet nem tartozik a 7z-archívumhoz."
            );
        }
        Ok(Self {
            base,
            ends,
            pos: 0,
            active: 0,
            file,
            ctx,
        })
    }
}

impl Seek for Input<'_> {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        self.pos = offset(self.pos, *self.ends.last().unwrap(), from)?;
        Ok(self.pos)
    }
}

impl Read for Input<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.ctx.check().map_err(io::Error::other)?;
        let idx = self.ends.partition_point(|&end| end <= self.pos);
        if idx == self.ends.len() || buf.is_empty() {
            return Ok(0);
        }
        if self.active != idx {
            self.file = regular(&part_path(&self.base, idx as u64 + 1))?;
            self.active = idx;
        }
        let start = if idx == 0 { 0 } else { self.ends[idx - 1] };
        let size = buf.len().min((self.ends[idx] - self.pos) as usize);
        let done = self.file.read_at(&mut buf[..size], self.pos - start)?;
        if done == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Csonka 7z-kötet.",
            ));
        }
        self.pos += done as u64;
        Ok(done)
    }
}
