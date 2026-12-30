//! Text-oriented solid LZMA2. Keep the existing path for encryption, volumes,
//! large batches, unknown data and explicitly requested Fast/Strong profiles.
use super::{BUFFER, LazyInput, MAX_ENTRIES, volumes};
use anyhow::{Context as _, Result, ensure};
use crc32fast::Hasher;
use lzma_turbo::{Lzma2Writer, LzmaEncProps, MatchFinderKind};
use sevenz_turbo::{
    ArchiveEntry, ArchiveWriter, BlockRecord, EncoderMethod, SourceReader, StreamedBlock,
};
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use zipbase::{Context, Source, probe::Packing};

pub(super) fn eligible(files: &[Source], plan: &[Packing]) -> bool {
    files.len() <= MAX_ENTRIES
        && plan.contains(&Packing::Text)
        && files
            .iter()
            .zip(plan)
            .all(|(s, k)| s.is_dir || s.size == 0 || matches!(k, Packing::Text | Packing::Store))
        && files.iter().fold(0u64, |n, s| n.saturating_add(s.size)) <= 32 << 20
}

struct Packed<W> {
    out: W,
    crc: Hasher,
    size: u64,
}

impl<W: Write> Write for Packed<W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let n = self.out.write(data)?;
        self.crc.update(&data[..n]);
        self.size += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

pub(super) fn create(
    mut out: volumes::Output<'_>,
    files: &[Source],
    plan: &[Packing],
    ctx: &Context,
) -> Result<()> {
    // Skip the signature header. ArchiveWriter fills it when all pack streams
    // are in place, including the optional COPY block following the text.
    out.seek(SeekFrom::Start(32))?;
    let packed = Packed {
        out: &mut out,
        crc: Hasher::new(),
        size: 0,
    };
    // Text has no fixed byte alignment. A short hash chain avoids the cost
    // of a binary tree while retaining the normal LZMA parser.
    let props = LzmaEncProps::new()
        .with_level(5)
        .with_dict_size(4 << 20)
        .with_lclppb(3, 0, 0)
        .with_match_finder(MatchFinderKind::Hc5)
        .with_match_cycles(12);
    let mut enc = Lzma2Writer::new(packed, &props)?;
    let prop = enc.properties();
    let mut entries = Vec::new();
    let mut stored = Vec::new();
    let mut readers = Vec::new();
    let mut sizes = Vec::new();
    let mut checks = Vec::new();
    let mut block_crc = Hasher::new();
    let mut buf = vec![0; BUFFER];
    for (s, kind) in files.iter().zip(plan) {
        ctx.check()?;
        let meta = s.path.symlink_metadata()?;
        ensure!(
            if s.is_dir {
                meta.is_dir()
            } else {
                meta.is_file() && meta.len() == s.size
            },
            "A forrás megváltozott: {}",
            s.name
        );
        let mut entry = ArchiveEntry::from_metadata(&meta, s.name.clone());
        if s.is_dir || s.size == 0 {
            entry.has_stream = false;
            entries.push(entry);
            continue;
        }
        let mut input = LazyInput {
            source: s,
            ctx,
            input: None,
            remaining: s.size,
        };
        if *kind == Packing::Store {
            stored.push(entry);
            readers.push(SourceReader::new(input));
            continue;
        }
        let mut hash = Hasher::new();
        loop {
            let n = input.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
            block_crc.update(&buf[..n]);
            enc.write_all(&buf[..n])?;
        }
        entry.has_crc = true;
        entry.crc = hash.finalize() as u64;
        sizes.push(s.size);
        checks.push(entry.crc as u32);
        entries.push(entry);
    }
    ctx.check()?;
    let packed = enc.finish()?;
    ctx.check()?;
    // One simple 7z coder, one-byte LZMA2 method ID and one property byte.
    let record = BlockRecord::new(
        vec![1, 0x21, 0x21, 1, prop],
        vec![sizes.iter().sum()],
        block_crc.finalize(),
        packed.size,
        packed.crc.finalize(),
        sizes,
        checks,
    )?;
    let mut writer = ArchiveWriter::new(BufWriter::with_capacity(BUFFER, out))?;
    writer.push_streamed_block(StreamedBlock::new(record, entries)?)?;
    if !stored.is_empty() {
        writer.set_content_methods(vec![EncoderMethod::COPY.into()]);
        writer.push_archive_entries(stored, readers)?;
    }
    writer
        .finish()
        .context("A 7z-archívum lezárása sikertelen.")?;
    ctx.check()
}
