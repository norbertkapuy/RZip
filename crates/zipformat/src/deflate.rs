//! Bounded, independent ZIP members. Both encoders emit plain method 8.
//! Keep encryption and ZIP64 on the streaming writer.
use super::{copy_source, file_options, source_file};
use anyhow::{Context as _, Result, ensure};
use std::fs::File;
use std::io::{Read, Seek, Write};
use std::os::unix::fs::FileExt;
use zflate::{CompressionLevel, Compressor};
use zip::write::{PreparedZipFile, ZipFileBuilder};
use zip::{DateTime, ZipWriter};
use zipbase::{Context, Level, Source};

// A bounded prefix chooses an encoder, never whether to discard bytes.
// General prose, sparse data and unknown patterns retain the streaming parser.
pub(super) fn selected(item: &Source, level: Level, file: &File) -> Result<bool> {
    if level == Level::Fast || !(16 << 10..=4 << 20).contains(&item.size) {
        return Ok(false);
    }
    let mut sample = [0; 4096];
    file.read_exact_at(&mut sample, 0)?;
    let mut digits = 0;
    let mut histogram = [0u16; 256];
    let mut zeros = [0u16; 4];
    for (i, &byte) in sample.iter().enumerate() {
        digits += usize::from(byte.is_ascii_digit());
        histogram[byte as usize] += 1;
        zeros[i % 4] += u16::from(byte == 0);
    }
    let records = digits * 4 >= sample.len();
    let uniform = histogram.iter().all(|&count| count <= 64);
    let aligned = zeros.iter().max().unwrap() - zeros.iter().min().unwrap() > 256;
    // On aligned binary streams zlib-rs at level 9 usually retains
    // longer matches than the bounded parser.
    Ok(records || (level == Level::Balanced && (uniform || aligned)))
}

pub(super) enum Member {
    Standard(PreparedZipFile),
    Raw { crc: u32, size: u32, bytes: Vec<u8> },
}

pub(super) fn prepare(
    item: &Source,
    level: Level,
    ctx: &Context,
    compressor: &mut Option<Compressor>,
) -> Result<Member> {
    let file = source_file(item, ctx)?;
    if selected(item, level, &file)? {
        return encode(item, level, file, ctx, compressor);
    }
    let mut builder = ZipFileBuilder::new(&item.name, file_options(item, level))?;
    copy_source(item, file, &mut builder, ctx)?;
    Ok(Member::Standard(builder.finish()?))
}

pub(super) fn encode(
    item: &Source,
    level: Level,
    file: File,
    ctx: &Context,
    compressor: &mut Option<Compressor>,
) -> Result<Member> {
    let mut data = Vec::with_capacity(item.size as usize + 1);
    copy_source(item, file, &mut data, ctx)?;
    ctx.check()?;
    let strength = if level == Level::Strong { 7 } else { 6 };
    let enc =
        compressor.get_or_insert_with(|| Compressor::new(CompressionLevel::new(strength).unwrap()));
    let mut bytes = vec![0; zflate::deflate_compress_bound(data.len())];
    let len = enc
        .deflate_compress(&data, &mut bytes)
        .context("Sikertelen ZIP-tömörítés.")?;
    ctx.check()?;
    let size = data.len() as u32;
    let crc = crc32fast::hash(&data);
    // Fragmented DEFLATE streams that save less than 0.1% can cost
    // substantially more to read than a stored member.
    if len + data.len() / 1000 >= data.len() {
        bytes = data;
    } else {
        bytes.truncate(len);
        bytes.shrink_to_fit();
    }
    Ok(Member::Raw { crc, size, bytes })
}

impl Member {
    pub(super) fn append(self, zip: &mut ZipWriter<impl Write + Seek>, name: &str) -> Result<()> {
        match self {
            Self::Standard(entry) => zip.add_prepared_file(entry)?,
            Self::Raw { crc, size, bytes } => {
                // zip-rs accepts an externally compressed payload through its
                // raw-copy API. Supply only an in-memory local header (APPNOTE
                // 4.3.7); zip-rs owns the actual output headers and offsets.
                let name_len = u16::try_from(name.len()).context("Túl hosszú ZIP-fájlnév.")?;
                let stamp = DateTime::default_for_write();
                let mut header = [0u8; 30];
                header[..4].copy_from_slice(b"PK\x03\x04");
                header[4] = 20;
                // The stream reader uses byte 5 to infer the source system.
                // The destination writer emits its own version-needed field.
                header[5] = 3; // Unix
                header[7] = if name.is_ascii() { 0 } else { 8 }; // UTF-8, bit 11
                header[8] = if bytes.len() == size as usize { 0 } else { 8 }; // STORE or DEFLATE
                header[10..12].copy_from_slice(&stamp.timepart().to_le_bytes());
                header[12..14].copy_from_slice(&stamp.datepart().to_le_bytes());
                header[14..18].copy_from_slice(&crc.to_le_bytes());
                header[18..22].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
                header[22..26].copy_from_slice(&size.to_le_bytes());
                header[26..28].copy_from_slice(&name_len.to_le_bytes());
                let mut stream = header
                    .as_slice()
                    .chain(name.as_bytes())
                    .chain(bytes.as_slice());
                let file = zip::read::read_zipfile_from_stream(&mut stream)?
                    .context("Hiányzó ZIP-bejegyzés.")?;
                zip.raw_copy_file_touch(file, stamp, Some(0o644))?;
                ensure!(stream.read(&mut [0])? == 0, "Hiányos ZIP-bejegyzés.");
            }
        }
        Ok(())
    }
}
