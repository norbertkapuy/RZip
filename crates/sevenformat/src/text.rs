//! Streamed blocks for text and repeated, already packed files.
//! Keep the existing path for encryption, volumes, large batches,
//! unknown data and explicitly requested Fast/Strong profiles.
use super::{BUFFER, LazyInput, MAX_BLOCK, MAX_ENTRIES, repeat, volumes};
use anyhow::{Context as _, Result, ensure};
use crc32fast::Hasher;
use lzma_turbo::{Lzma2Writer, LzmaEncProps, MatchFinderKind};
use sevenz_turbo::{
    ArchiveEntry, ArchiveWriter, BlockRecord, EncoderMethod, SourceReader, StreamedBlock,
};
use std::collections::BTreeMap;
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use zipbase::{Context, Source, probe::Packing};

#[derive(Default)]
pub(super) struct Plan<'a> {
    empty: Vec<&'a Source>,
    numeric: bool,
    text: Vec<&'a Source>,
    copies: Vec<Vec<&'a Source>>,
    store: Vec<&'a Source>,
}

pub(super) fn plan<'a>(files: &'a [Source], kinds: &[Packing]) -> Option<Plan<'a>> {
    let total = files.iter().fold(0u64, |n, s| n.saturating_add(s.size));
    if files.len() > MAX_ENTRIES
        || total > MAX_BLOCK
        || (total > 32 << 20
            && kinds
                .iter()
                .any(|k| matches!(k, Packing::Text | Packing::NumericText)))
    {
        return None;
    }
    let mut batch = Plan {
        numeric: !kinds.contains(&Packing::Text),
        ..Plan::default()
    };
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for (s, kind) in files.iter().zip(kinds) {
        if s.is_dir || s.size == 0 {
            batch.empty.push(s);
            continue;
        }
        match kind {
            Packing::Text | Packing::NumericText => batch.text.push(s),
            Packing::Store(hint) if s.size <= repeat::LIMIT => {
                groups.entry((s.size, *hint)).or_default().push(s);
            }
            Packing::Store(_) => (),
            _ => return None,
        }
    }
    for (s, kind) in files.iter().zip(kinds) {
        if let Packing::Store(hint) = kind
            && groups.get(&(s.size, *hint)).is_none_or(|g| g.len() == 1)
        {
            batch.store.push(s);
        }
    }
    batch
        .copies
        .extend(groups.into_values().filter(|g| g.len() > 1));
    (!batch.text.is_empty() || !batch.copies.is_empty()).then_some(batch)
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

fn entry(s: &Source) -> Result<ArchiveEntry> {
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
    let mut e = ArchiveEntry::from_metadata(&meta, s.name.clone());
    e.has_stream = !s.is_dir && s.size != 0;
    Ok(e)
}

fn input<'a>(source: &'a Source, ctx: &'a Context) -> LazyInput<'a> {
    LazyInput {
        source,
        ctx,
        input: None,
        remaining: source.size,
    }
}

enum Mode {
    Text,
    Numeric,
    Copies,
}

fn block(
    out: &mut impl Write,
    files: &[&Source],
    mut entries: Vec<ArchiveEntry>,
    mode: Mode,
    ctx: &Context,
) -> Result<StreamedBlock> {
    let mut packed = Packed {
        out,
        crc: Hasher::new(),
        size: 0,
    };
    let mut sizes = Vec::new();
    let mut checks = Vec::new();
    let mut block_crc = Hasher::new();
    let copies = matches!(mode, Mode::Copies);
    let mut buf = vec![0; if copies { repeat::CHUNK } else { BUFFER }];
    let mut feed = |emit: &mut dyn FnMut(usize, &[u8]) -> io::Result<()>| -> Result<()> {
        for s in files {
            ctx.check()?;
            let mut e = entry(s)?;
            let mut reader = input(s, ctx);
            let mut hash = Hasher::new();
            let mut offset = 0;
            while reader.remaining > 0 {
                let n = buf.len().min(reader.remaining as usize);
                let bytes = &mut buf[..n];
                reader.read_exact(bytes)?;
                hash.update(bytes);
                block_crc.update(bytes);
                emit(offset, bytes)?;
                offset += n;
            }
            e.has_crc = true;
            e.crc = hash.finalize() as u64;
            sizes.push(s.size);
            checks.push(e.crc as u32);
            entries.push(e);
        }
        ctx.check()
    };
    let prop = if copies {
        let size = files[0].size as usize;
        let mut encoder = repeat::Copies::new(size);
        feed(&mut |offset, bytes| encoder.chunk(&mut packed, offset, bytes))?;
        packed.write_all(&[0])?;
        // Even LZMA2 dictionary properties represent 2^(12 + prop/2).
        ((size.next_power_of_two().ilog2() - 12) * 2) as u8
    } else {
        // Shorter chains pay off on digit-heavy records. Preserve the
        // previous search depth for prose and heterogeneous text blocks.
        let (finder, cycles) = if matches!(mode, Mode::Numeric) {
            (MatchFinderKind::Hc4, 8)
        } else {
            (MatchFinderKind::Hc5, 12)
        };
        let props = LzmaEncProps::new()
            .with_level(5)
            .with_dict_size(4 << 20)
            .with_lclppb(3, 0, 0)
            .with_match_finder(finder)
            .with_match_cycles(cycles);
        let mut enc = Lzma2Writer::new(&mut packed, &props)?;
        let prop = enc.properties();
        feed(&mut |_, bytes| enc.write_all(bytes))?;
        enc.finish()?;
        prop
    };
    ctx.check()?;
    let record = BlockRecord::new(
        vec![1, 0x21, 0x21, 1, prop],
        vec![sizes.iter().sum()],
        block_crc.finalize(),
        packed.size,
        packed.crc.finalize(),
        sizes,
        checks,
    )?;
    Ok(StreamedBlock::new(record, entries)?)
}

pub(super) fn create(out: volumes::Output<'_>, batch: Plan<'_>, ctx: &Context) -> Result<()> {
    let mut out = BufWriter::with_capacity(BUFFER, out);
    out.seek(SeekFrom::Start(32))?;
    let mut empty = Vec::new();
    for s in batch.empty {
        ctx.check()?;
        empty.push(entry(s)?);
    }
    let mut blocks = Vec::new();
    if !batch.text.is_empty() {
        blocks.push(block(
            &mut out,
            &batch.text,
            std::mem::take(&mut empty),
            if batch.numeric {
                Mode::Numeric
            } else {
                Mode::Text
            },
            ctx,
        )?);
    }
    for group in batch.copies {
        blocks.push(block(
            &mut out,
            &group,
            std::mem::take(&mut empty),
            Mode::Copies,
            ctx,
        )?);
    }
    // ArchiveWriter starts at the signature header, then advances over
    // each completed stream before writing the optional COPY block.
    let mut writer = ArchiveWriter::new(out)?;
    for b in blocks {
        writer.push_streamed_block(b)?;
    }
    if !batch.store.is_empty() {
        let mut stored = Vec::new();
        let mut readers = Vec::new();
        for s in batch.store {
            ctx.check()?;
            stored.push(entry(s)?);
            readers.push(SourceReader::new(input(s, ctx)));
        }
        writer.set_content_methods(vec![EncoderMethod::COPY.into()]);
        writer.push_archive_entries(stored, readers)?;
    }
    writer
        .finish()
        .context("A 7z-archívum lezárása sikertelen.")?;
    ctx.check()
}
