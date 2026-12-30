//! PKWARE APPNOTE §§4.3, 4.5.3 and 8. Standard split ZIP sets use
//! disk-relative addresses. Byte-split ".zip.001" files do not. Only
//! the central directory needs translation; file contents, compressed
//! streams and encryption records are passed through byte for byte.
use anyhow::{Context as _, Result, ensure};
use std::fs::{File, symlink_metadata};
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use zipbase::Context;

const EOCD: u32 = 0x06054b50;
const ZIP64: u32 = 0x06064b50;
const LOCATOR: u32 = 0x07064b50;
const CENTRAL: u32 = 0x02014b50;
const LOCAL: u32 = 0x04034b50;
const MAX_INDEX: u64 = 192 << 20;
const MAX_DISKS: usize = u16::MAX as usize;
const BAD: &str = "Hiányos vagy hibás osztott ZIP-archívum.";
// Only used after verifying the length of the containing record.
fn u16at(b: &[u8], pos: usize) -> u16 {
    u16::from_le_bytes(b[pos..pos + 2].try_into().unwrap())
}
fn u32at(b: &[u8], pos: usize) -> u32 {
    u32::from_le_bytes(b[pos..pos + 4].try_into().unwrap())
}
fn u64at(b: &[u8], pos: usize) -> u64 {
    u64::from_le_bytes(b[pos..pos + 8].try_into().unwrap())
}

#[derive(Clone, Copy, Default)]
struct Address {
    disk: u16,
    offset: u64,
}
struct Directory {
    disk: u16,
    start: Address,
    count: u64,
    size: u64,
}

impl Directory {
    // In a split ZIP the final directory records are all on the last volume.
    fn parse(f: &mut (impl Read + Seek)) -> Result<Self> {
        let len = f.seek(SeekFrom::End(0))?;
        let base = len.saturating_sub(65535 + 22 + 20);
        f.seek(SeekFrom::Start(base))?;
        let mut tail = vec![0; (len - base) as usize];
        f.read_exact(&mut tail)?;
        ensure!(tail.len() >= 22, BAD);
        let pos = (0..=tail.len() - 22)
            .rev()
            .find(|&at| {
                u32at(&tail, at) == EOCD && at + 22 + u16at(&tail, at + 20) as usize == tail.len()
            })
            .context(BAD)?;
        let end = &tail[pos..];
        if pos >= 20 && u32at(&tail, pos - 20) == LOCATOR {
            let at = u64at(&tail, pos - 12);
            f.seek(SeekFrom::Start(at))?;
            let mut z = [0; 56];
            f.read_exact(&mut z)?;
            ensure!(u32at(&z, 0) == ZIP64 && u64at(&z, 4) >= 44, BAD);
            ensure!(
                u32at(&z, 16) < MAX_DISKS as u32 && u32at(&z, 20) <= u32at(&z, 16),
                BAD
            );
            Ok(Self {
                disk: u32at(&z, 16) as u16,
                start: Address {
                    disk: u32at(&z, 20) as u16,
                    offset: u64at(&z, 48),
                },
                count: u64at(&z, 32),
                size: u64at(&z, 40),
            })
        } else {
            Ok(Self {
                disk: u16at(end, 4),
                start: Address {
                    disk: u16at(end, 6),
                    offset: u32at(end, 16) as u64,
                },
                count: u16at(end, 10) as u64,
                size: u32at(end, 12) as u64,
            })
        }
    }

    fn footer(&self, here: Address, entries_on_disk: u64) -> Vec<u8> {
        let mut end = Vec::with_capacity(98);
        if self.size >= u32::MAX as u64
            || self.count >= u16::MAX as u64
            || self.start.offset >= u32::MAX as u64
        {
            end.extend(ZIP64.to_le_bytes());
            end.extend(44u64.to_le_bytes());
            end.extend(45u16.to_le_bytes());
            end.extend(45u16.to_le_bytes());
            end.extend(u32::from(self.disk).to_le_bytes());
            end.extend(u32::from(self.start.disk).to_le_bytes());
            for n in [entries_on_disk, self.count, self.size, self.start.offset] {
                end.extend(n.to_le_bytes());
            }
            end.extend(LOCATOR.to_le_bytes());
            end.extend(u32::from(self.disk).to_le_bytes());
            end.extend(here.offset.to_le_bytes());
            end.extend((u32::from(self.disk) + 1).to_le_bytes());
        }
        end.extend(EOCD.to_le_bytes());
        end.extend(self.disk.to_le_bytes());
        end.extend(self.start.disk.to_le_bytes());
        for n in [entries_on_disk, self.count] {
            end.extend(u16::try_from(n).unwrap_or(u16::MAX).to_le_bytes());
        }
        for n in [self.size, self.start.offset] {
            end.extend(u32::try_from(n).unwrap_or(u32::MAX).to_le_bytes());
        }
        end.extend(0u16.to_le_bytes());
        end
    }

    fn check_limits(&self) -> Result<()> {
        ensure!(
            self.size <= MAX_INDEX && self.count <= 1_000_000 && self.count * 46 <= self.size,
            "Hibás vagy túl nagy ZIP-tartalomjegyzék."
        );
        Ok(())
    }

    fn records(&self, input: &mut impl Read, ctx: &Context) -> Result<Vec<Record>> {
        self.check_limits()?;
        let mut data = input.take(self.size);
        let mut entries = Vec::new();
        for _ in 0..self.count {
            ctx.check()?;
            let mut bytes = vec![0; 46];
            data.read_exact(&mut bytes)?;
            ensure!(u32at(&bytes, 0) == CENTRAL, BAD);
            let name_end = 46 + u16at(&bytes, 28) as usize;
            let extra_end = name_end + u16at(&bytes, 30) as usize;
            bytes.resize(extra_end + u16at(&bytes, 32) as usize, 0);
            data.read_exact(&mut bytes[46..])?;
            entries.push(Record::parse(bytes, name_end, extra_end)?);
        }
        ensure!(data.limit() == 0, BAD);
        Ok(entries)
    }
}

struct Record {
    bytes: Vec<u8>,
    address: Address,
    wide: Option<usize>, // offset of local-header address inside the ZIP64 extra
    extension: Option<(usize, usize)>, // ZIP64 extra start and position after size fields
}

impl Record {
    fn parse(bytes: Vec<u8>, name_end: usize, extra_end: usize) -> Result<Self> {
        let disk = u16at(&bytes, 34);
        ensure!(disk != u16::MAX, "Túl sok ZIP-kötet.");
        let raw = u32at(&bytes, 42);
        let mut offset = u64::from(raw);
        let mut wide = None;
        let mut extension = None;
        let mut cursor = name_end;
        while cursor + 4 <= extra_end {
            let next = cursor + 4 + u16at(&bytes, cursor + 2) as usize;
            ensure!(next <= extra_end, BAD);
            if u16at(&bytes, cursor) == 1 {
                ensure!(extension.is_none(), BAD);
                let mut at = cursor + 4;
                for field in [24, 20] {
                    if u32at(&bytes, field) == u32::MAX {
                        at += 8;
                    }
                }
                ensure!(at <= next, BAD);
                extension = Some((cursor, at));
                if raw == u32::MAX {
                    ensure!(at + 8 <= next, BAD);
                    offset = u64at(&bytes, at);
                    wide = Some(at);
                }
            }
            cursor = next;
        }
        ensure!(raw != u32::MAX || wide.is_some(), BAD);
        Ok(Self {
            bytes,
            address: Address { disk, offset },
            wide,
            extension,
        })
    }

    // Converting split back to one stream may move the local header past
    // 4 GiB. Keep all other extras and any comments verbatim.
    fn relocate(mut self, to: Address) -> Result<Vec<u8>> {
        let b = &mut self.bytes;
        b[34..36].copy_from_slice(&to.disk.to_le_bytes());
        if let Some(at) = self.wide {
            b[at..at + 8].copy_from_slice(&to.offset.to_le_bytes());
        } else if to.offset < u32::MAX as u64 {
            b[42..46].copy_from_slice(&(to.offset as u32).to_le_bytes());
        } else {
            let old = u16at(b, 30);
            let extra = old
                .checked_add(if self.extension.is_some() { 8 } else { 12 })
                .context(BAD)?;
            b[42..46].copy_from_slice(&u32::MAX.to_le_bytes());
            b[30..32].copy_from_slice(&extra.to_le_bytes());
            if let Some((header, at)) = self.extension {
                let len = u16at(b, header + 2).checked_add(8).context(BAD)?;
                b[header + 2..header + 4].copy_from_slice(&len.to_le_bytes());
                b.splice(at..at, to.offset.to_le_bytes());
            } else {
                let at = 46 + u16at(b, 28) as usize;
                b.splice(
                    at..at,
                    [1, 0, 8, 0].into_iter().chain(to.offset.to_le_bytes()),
                );
            }
        }
        Ok(self.bytes)
    }
}

/// Keep a single volume open. The translated index replaces the original in
/// this view without copying any of the compressed data into a temporary file.
pub(super) struct Parts {
    files: Vec<(PathBuf, u64)>, // absolute start
    active: Option<(usize, File)>,
    index: Vec<u8>,
    index_pos: u64,
    pos: u64,
}

impl Parts {
    fn new() -> Self {
        Self {
            files: Vec::new(),
            active: None,
            index: Vec::new(),
            index_pos: 0,
            pos: 0,
        }
    }
    fn push(&mut self, path: PathBuf) -> Result<()> {
        let md = symlink_metadata(&path)
            .with_context(|| format!("Hiányzó ZIP-kötet: {}", path.display()))?;
        ensure!(
            md.is_file() && md.len() > 0,
            "Érvénytelen ZIP-kötet: {}",
            path.display()
        );
        self.files.push((path, self.index_pos));
        self.index_pos = self.index_pos.checked_add(md.len()).context(BAD)?;
        Ok(())
    }
    fn linear(&self, a: Address) -> Result<u64> {
        let i = a.disk as usize;
        let start = self.files.get(i).context(BAD)?.1;
        let end = self.files.get(i + 1).map(|p| p.1).unwrap_or(self.index_pos);
        ensure!(a.offset < end - start, BAD);
        Ok(start + a.offset)
    }
}

impl Seek for Parts {
    fn seek(&mut self, where_: SeekFrom) -> io::Result<u64> {
        let n = match where_ {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(n) => self.pos.checked_add_signed(n),
            SeekFrom::End(n) => (self.index_pos + self.index.len() as u64).checked_add_signed(n),
        }
        .ok_or_else(|| io::Error::other(BAD))?;
        self.pos = n;
        Ok(n)
    }
}
impl Read for Parts {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.index_pos {
            let offset = (self.pos - self.index_pos) as usize;
            let n = self.index.get(offset..).unwrap_or_default().read(b)?;
            self.pos += n as u64;
            return Ok(n);
        }
        let i = self.files.partition_point(|(_, start)| *start <= self.pos) - 1;
        if self.active.as_ref().is_none_or(|(id, _)| *id != i) {
            self.active = Some((i, super::open_regular(&self.files[i].0)?));
        }
        let end = self
            .files
            .get(i + 1)
            .map(|p| p.1)
            .unwrap_or(self.index_pos)
            .min(self.index_pos);
        let limit = (end - self.pos).min(b.len() as u64) as usize;
        use std::os::unix::fs::FileExt;
        let n = self
            .active
            .as_ref()
            .unwrap()
            .1
            .read_at(&mut b[..limit], self.pos - self.files[i].1)?;
        if n == 0 && limit > 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, BAD));
        }
        self.pos += n as u64;
        Ok(n)
    }
}

fn part_path(base: &Path, idx: usize) -> PathBuf {
    let ext = base.extension().and_then(|v| v.to_str()).unwrap_or("zip");
    let prefix = if ext == "ZIP" { "Z" } else { "z" };
    base.with_extension(format!("{prefix}{idx:02}"))
}

pub(super) fn open(input: &Path, ctx: &Context) -> Result<Option<Parts>> {
    let ext = input.extension().and_then(|s| s.to_str()).unwrap_or("");
    let mut parts = Parts::new();
    if ext.len() >= 3 && ext.bytes().all(|b| b.is_ascii_digit()) {
        for n in 1..=MAX_DISKS {
            ctx.check()?;
            let p = input.with_extension(format!("{n:03}"));
            if n > 1 && !p.try_exists()? {
                break;
            }
            parts.push(p)?;
        }
        ensure!(
            (1..=parts.files.len()).contains(&ext.parse::<usize>()?),
            BAD
        );
        let directory =
            Directory::parse(&mut parts).context("Hiányos vagy hibás ZIP-kötetsorozat.")?;
        directory.check_limits()?;
        parts.pos = 0;
        return Ok(Some(parts));
    }
    let is_part = ext.len() >= 3
        && ext.starts_with(['z', 'Z'])
        && ext[1..].bytes().all(|b| b.is_ascii_digit());
    let last = if is_part {
        input.with_extension(if ext.starts_with('Z') { "ZIP" } else { "zip" })
    } else {
        input.to_owned()
    };
    let mut f = super::open_regular(&last).with_context(|| {
        format!(
            "Nem nyitható meg a ZIP-fájl vagy a zárókötet: {}",
            last.display()
        )
    })?;
    // Check the disk count even when the first volume is missing.
    let directory = Directory::parse(&mut f).context("Hiányos vagy hibás ZIP-archívum.")?;
    directory.check_limits()?;
    if directory.disk == 0 {
        ensure!(!is_part, "A zárókötet nem tartozik ehhez a ZIP-sorozathoz.");
        return Ok(None);
    }
    ensure!((directory.disk as usize) < MAX_DISKS, BAD);
    if is_part {
        ensure!((1..=directory.disk).contains(&ext[1..].parse()?), BAD);
    }
    for n in 1..=directory.disk {
        ctx.check()?;
        parts.push(part_path(&last, n as usize))?;
    }
    parts.push(last)?;
    let start = parts.linear(directory.start)?;
    ensure!(
        start
            .checked_add(directory.size)
            .is_some_and(|n| n <= parts.index_pos),
        BAD
    );
    parts.pos = start;
    let records = directory.records(&mut BufReader::new(&mut parts), ctx)?;
    let mut index = Vec::new();
    for record in records {
        let offset = parts.linear(record.address)?;
        ensure!(offset < start, BAD);
        index.extend(record.relocate(Address { disk: 0, offset })?);
    }
    let tail = Directory {
        start: Address {
            disk: 0,
            offset: start,
        },
        count: directory.count,
        disk: 0,
        size: index.len() as u64,
    };
    index.extend(tail.footer(
        Address {
            disk: 0,
            offset: start + tail.size,
        },
        tail.count,
    ));
    parts.index_pos = start;
    parts.index = index;
    parts.pos = 0;
    Ok(Some(parts))
}

struct Output<'a> {
    path: &'a Path,
    limit: u64,
    here: Address,
    file: BufWriter<File>,
}
impl Output<'_> {
    fn reserve(&mut self, needed: u64) -> Result<Address> {
        ensure!(needed <= self.limit, "A ZIP fejléc nagyobb a kötetnél.");
        if self.here.offset + needed > self.limit {
            ensure!(
                self.here.disk < u16::MAX - 1,
                "Túl sok ZIP-kötet. Növeld a részméretet."
            );
            self.file.flush()?;
            self.here.disk += 1;
            self.here.offset = 0;
            let name = part_path(self.path, self.here.disk as usize);
            std::fs::rename(self.path, name)?;
            self.file = BufWriter::new(File::create_new(self.path)?);
        }
        Ok(self.here)
    }
    fn append(&mut self, bytes: &[u8]) -> Result<()> {
        self.file.write_all(bytes)?;
        self.here.offset += bytes.len() as u64;
        Ok(())
    }
}

pub(super) fn split(mut input: &File, out: &Path, limit: u64, ctx: &Context) -> Result<()> {
    let source = Directory::parse(&mut input.try_clone()?)?;
    ensure!(source.disk == 0 && source.count > 0, BAD);
    input.seek(SeekFrom::Start(source.start.offset))?;
    let records = source.records(&mut BufReader::new(&mut input), ctx)?;
    let mut output = Output {
        path: out,
        limit,
        here: Address::default(),
        file: BufWriter::new(File::create_new(out)?),
    };
    output.append(&0x08074b50u32.to_le_bytes())?;
    input.rewind()?;
    let mut input = BufReader::with_capacity(256 * 1024, input);
    let mut buf = vec![0; 256 * 1024];
    let mut central = Vec::new();
    let mut positions = records
        .iter()
        .map(|r| r.address.offset)
        .skip(1)
        .chain([source.start.offset]);
    for record in &records {
        ctx.check()?;
        let length = positions
            .next()
            .context(BAD)?
            .checked_sub(record.address.offset)
            .context(BAD)?;
        let mut header = [0; 30];
        input.read_exact(&mut header)?;
        ensure!(u32at(&header, 0) == LOCAL, BAD);
        let encryption = if u16at(&header, 6) & 1 != 0 { 18 } else { 0 };
        let prefix = 30 + u16at(&header, 26) as u64 + u16at(&header, 28) as u64 + encryption;
        ensure!(length >= prefix, BAD);
        let addr = output.reserve(prefix)?;
        central.push(addr);
        output.append(&header)?;
        let mut left = length - 30;
        while left > 0 {
            ctx.check()?;
            let at = output.reserve(1)?;
            let n = left.min(limit - at.offset).min(buf.len() as u64) as usize;
            input.read_exact(&mut buf[..n])?;
            output.append(&buf[..n])?;
            left -= n as u64;
        }
    }
    let mut dir = Directory {
        start: Address::default(),
        count: source.count,
        size: 0,
        disk: 0,
    };
    let mut on_disk = 0;
    for (record, addr) in records.into_iter().zip(central) {
        ctx.check()?;
        let bytes = record.relocate(addr)?;
        let here = output.reserve(bytes.len() as u64)?;
        if dir.size == 0 {
            dir.start = here;
        }
        if dir.disk != here.disk {
            dir.disk = here.disk;
            on_disk = 0;
        }
        dir.size += bytes.len() as u64;
        on_disk += 1;
        output.append(&bytes)?;
    }
    let needed = dir.footer(output.here, on_disk).len();
    let here = output.reserve(needed as u64)?;
    if dir.disk != here.disk {
        dir.disk = here.disk;
        on_disk = 0;
    }
    output.append(&dir.footer(here, on_disk))?;
    output.file.flush()?;
    ctx.check()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn large_offset_preserves_comment_and_zip64_sizes() -> Result<()> {
        for wide_size in [false, true] {
            let mut raw = vec![0; 46];
            raw[0..4].copy_from_slice(&CENTRAL.to_le_bytes());
            raw[32..34].copy_from_slice(&3u16.to_le_bytes());
            raw[34..36].copy_from_slice(&2u16.to_le_bytes());
            if wide_size {
                raw[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
                raw[30..32].copy_from_slice(&12u16.to_le_bytes());
                raw.extend([1, 0, 8, 0]);
                raw.extend((1u64 << 33).to_le_bytes());
            }
            let end = raw.len();
            raw.extend(b"abc");
            let entry = Record::parse(raw, 46, end)?;
            let address = Address {
                disk: 0,
                offset: (1u64 << 32) + 123,
            };
            let patched = entry.relocate(address)?;
            assert!(patched.ends_with(b"abc"));
            if wide_size {
                assert_eq!(u64at(&patched, 50), 1u64 << 33);
            }
            let end = 46 + u16at(&patched, 30) as usize;
            assert_eq!(end + 3, patched.len());
            let moved = Record::parse(patched, 46, end)?;
            assert_eq!(moved.address.disk, 0);
            assert_eq!(moved.address.offset, address.offset);
        }
        Ok(())
    }

    #[test]
    fn rejects_truncated_zip64_offsets() {
        let mut bytes = vec![0; 50];
        bytes[42..46].copy_from_slice(&u32::MAX.to_le_bytes());
        bytes[46..50].copy_from_slice(&[1, 0, 0, 0]);
        assert!(Record::parse(bytes, 46, 50).is_err());
    }
}
