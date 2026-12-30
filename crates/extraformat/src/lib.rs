//! Read-only archive adapters. All output goes through the shared, staged Sink.
//! Reading a disk image never mounts it; installer contents are never executed.
#![forbid(unsafe_code)]

use anyhow::{Context as _, Result, ensure};
use cabinet::Cabinet;
use hivepack::{cpio, iso, xar};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use zipbase::{Context, Sink};

/// Check cancellation even while an archive reader skips unselected data.
struct Input {
    file: File,
    ctx: Context,
}

impl Read for Input {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.ctx.check().map_err(io::Error::other)?;
        self.file.read(buf)
    }
}
impl Seek for Input {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.ctx.check().map_err(io::Error::other)?;
        self.file.seek(pos)
    }
}

pub fn read(input: &Path, _password: Option<&str>, sink: &mut Sink<'_>) -> Result<()> {
    sink.check()?;
    let mut file = BufReader::with_capacity(
        64 * 1024,
        Input {
            file: File::open(input).context("Az archívum nem nyitható meg.")?,
            ctx: sink.context().clone(),
        },
    );
    let head = file
        .fill_buf()
        .context("Az archívum fejléce nem olvasható.")?;
    if head.starts_with(b"MSCF") {
        // Use the library's neighbor checking for spanned CABs only.
        if head.get(30).is_some_and(|flags| flags & 3 != 0) {
            let cab = Cabinet::open(input).context("Hiányos vagy hibás CAB-kötetsorozat.")?;
            cabinet(cab, sink)
        } else {
            cabinet(
                Cabinet::new(file).context("Érvénytelen CAB-archívum.")?,
                sink,
            )
        }
    } else if head.starts_with(b"xar!") {
        let size = head.get(16..24).context("Hiányos XAR-fejléc.")?;
        let toc_size = u64::from_be_bytes(size.try_into()?);
        ensure!(
            toc_size <= 128 * 1024 * 1024,
            "Az XAR tartalomjegyzéke meghaladja a 128 MiB-os korlátot."
        );
        let mut archive = xar::Reader::seekable(file);
        while let Some(h) = archive
            .next()
            .context("Hibás XAR-fejléc vagy ellenőrző összeg.")?
        {
            ensure!(
                h.warning.is_none(),
                "Sérült vagy nem támogatott XAR-bejegyzés."
            );
            let name = h.path.as_deref().context("Hiányzó XAR-fájlnév.")?;
            let link = h.hardlink.is_some() || h.symlink.is_some() || (!h.is_dir() && h.nlink > 1);
            if begin(sink, name, h.file_type(), link, Some(h.size))? {
                sink.copy(&mut archive)
                    .context("Az XAR-bejegyzés nem bontható ki vagy sérült.")?;
            }
        }
        Ok(())
    } else if head.starts_with(b"070701") || head.starts_with(b"070702") {
        newc(file, sink)
    } else if cpio::bid(head) > 0 {
        let mut archive = cpio::Reader::new(file);
        while let Some(h) = archive
            .next()
            .context("Hiányos vagy hibás CPIO-archívum.")?
        {
            ensure!(
                h.warning.is_none(),
                "Sérült vagy nem támogatott CPIO-bejegyzés."
            );
            let link = h.hardlink.is_some() || h.symlink.is_some() || (!h.is_dir() && h.nlink > 1);
            if begin(sink, &h.path, h.file_type(), link, Some(h.size))? {
                sink.copy(&mut archive)
                    .context("A CPIO-bejegyzés nem bontható ki.")?;
            }
        }
        Ok(())
    } else {
        // ISO 9660 starts with a system area. Let the reader validate its
        // volume descriptors rather than assuming a particular first one.
        let mut archive = iso::Reader::seekable(file);
        while let Some(h) = archive
            .next()
            .context("Az ISO 9660-lemezkép nem olvasható.")?
        {
            ensure!(
                h.warning.is_none(),
                "Sérült vagy nem támogatott ISO 9660-bejegyzés."
            );
            let name = h.path.as_deref().context("Hiányzó ISO 9660-fájlnév.")?;
            let link = h.hardlink.is_some() || h.symlink.is_some() || (!h.is_dir() && h.nlink > 1);
            if begin(sink, name, h.file_type(), link, h.size)? {
                sink.copy(&mut archive)
                    .context("Az ISO 9660-bejegyzés nem bontható ki.")?;
            }
        }
        Ok(())
    }
}

fn begin(
    sink: &mut Sink<'_>,
    path: &[u8],
    kind: u32,
    link: bool,
    size: Option<u64>,
) -> Result<bool> {
    sink.check()?;
    let name = std::str::from_utf8(path).context("A fájlnév nem érvényes UTF-8 szöveg.")?;
    let dir = kind == cpio::AE_IFDIR;
    ensure!(
        !link && (dir || kind == cpio::AE_IFREG),
        "Hivatkozás vagy különleges fájl nem bontható ki: {name}"
    );
    if dir && matches!(name, "." | "./") {
        return Ok(false);
    }
    sink.begin(name, dir, if dir { Some(0) } else { size })
}

fn cabinet<R: Read + Seek>(mut cab: Cabinet<R>, sink: &mut Sink<'_>) -> Result<()> {
    for index in 0..cab.entries().len() {
        sink.check()?;
        let item = &cab.entries()[index];
        let name = item.name.replace('\\', "/");
        if sink.begin(&name, false, Some(u64::from(item.size)))? {
            let mut reader = cab
                .read_file(&name)
                .context("A CAB-bejegyzés nem nyitható meg.")?;
            sink.copy(&mut reader)
                .context("A CAB-bejegyzés sérült vagy nem olvasható.")?;
        }
    }
    Ok(())
}

// The generic CPIO reader discards the SVR4 checksum. Parse these two
// related headers directly so selected files are verified while streaming.
// https://docs.kernel.org/driver-api/early-userspace/buffer-format.html
fn newc(mut data: BufReader<Input>, sink: &mut Sink<'_>) -> Result<()> {
    let end = data.get_ref().file.metadata()?.len();
    let mut header = [0; 110];
    let mut name = Vec::new();
    let mut remaining = end;
    loop {
        sink.check()?;
        data.read_exact(&mut header)
            .context("Hiányos CPIO-fejléc.")?;
        let checksum = header.starts_with(b"070702");
        ensure!(
            checksum || header.starts_with(b"070701"),
            "Hibás CPIO-azonosító."
        );
        let hex = |offset| -> Result<u32> {
            let field = &header[offset..offset + 8];
            ensure!(field.iter().all(u8::is_ascii_hexdigit), "Hibás CPIO-mező.");
            Ok(u32::from_str_radix(std::str::from_utf8(field)?, 16)?)
        };
        let kind = hex(14)? & cpio::AE_IFMT;
        let links = hex(38)?;
        let size = u64::from(hex(54)?);
        let len = hex(94)? as usize;
        let expected = hex(102)?;
        ensure!(
            (1..=64 * 1024).contains(&len),
            "Érvénytelen hosszúságú CPIO-fájlnév."
        );
        name.resize(len, 0);
        data.read_exact(&mut name)
            .context("Hiányos CPIO-fájlnév.")?;
        let trimmed = name.split(|b| *b == 0).next().unwrap_or_default();
        ensure!(
            trimmed.len() < name.len() && name[trimmed.len()..].iter().all(|b| *b == 0),
            "Érvénytelen CPIO-fájlnév."
        );
        if trimmed == b"TRAILER!!!" {
            ensure!(size == 0, "Hibás CPIO-záróbejegyzés.");
            return Ok(());
        }
        // Both components are padded independently. Relative skips preserve
        // the existing buffer when listing a tree of many small files.
        let prefix = (header.len() + len) as u64;
        let prefix_padded = prefix.next_multiple_of(4);
        let padded = size.next_multiple_of(4);
        let record_size = prefix_padded + padded;
        ensure!(record_size <= remaining, "Csonka CPIO-bejegyzés.");
        remaining -= record_size;
        let link = links > 1 && kind != cpio::AE_IFDIR;
        data.seek_relative((prefix_padded - prefix) as i64)?;
        if begin(sink, trimmed, kind, link, Some(size))? {
            let mut member = (&mut data).take(size);
            if checksum {
                let mut sum = ByteSum {
                    reader: member,
                    value: 0,
                };
                sink.copy(&mut sum)
                    .context("A CPIO-bejegyzés nem olvasható.")?;
                ensure!(
                    sum.value == expected,
                    "Sérült CPIO-fájl. Az ellenőrző összeg hibás."
                );
            } else {
                sink.copy(&mut member)
                    .context("A CPIO-bejegyzés nem olvasható.")?;
            }
            data.seek_relative((padded - size) as i64)?;
        } else {
            data.seek_relative(padded as i64)?;
        }
    }
}

struct ByteSum<R> {
    reader: R,
    value: u32,
}
impl<R: Read> Read for ByteSum<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.reader.read(buf)?;
        self.value = buf[..n]
            .iter()
            .fold(self.value, |sum, &b| sum.wrapping_add(u32::from(b)));
        Ok(n)
    }
}
