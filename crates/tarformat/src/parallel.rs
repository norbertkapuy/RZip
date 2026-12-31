//! Bounded batches. TAR headers and file contents share the same ordered stream.
use anyhow::Result;
use flate2::Crc;
use rayon::prelude::*;
use sirocco::deflate::{Encoder, Flush, Level};
use std::io::{self, Write};
use zipbase::Context;

pub(super) enum Codec<'a> {
    Gzip(Option<&'a [u8]>, Level),
    Zstd(zstandard::EncoderOptions),
}

struct Batch<'a> {
    out: &'a mut dyn Write,
    ctx: &'a Context,
    codec: Codec<'a>,
    chunk: usize,
    capacity: usize,
    input: Vec<u8>,
    pool: rayon::ThreadPool,
    crc: Crc,
    history: Option<Box<zstandard::StreamingEncoder<'static>>>,
}

impl Codec<'_> {
    fn compress(&self, bytes: &[u8]) -> io::Result<(Vec<u8>, Crc)> {
        let mut crc = Crc::new();
        let data = match *self {
            Self::Gzip(_, level) => {
                crc.update(bytes);
                // Sync ends on a byte boundary without setting BFINAL. Each
                // encoder starts with empty history, so concatenation is valid.
                let mut enc = Encoder::new(sirocco::Format::Deflate, level);
                let mut data = vec![0; bytes.len() + bytes.len() / 64 + 256];
                let mut pos = 0;
                loop {
                    let p = enc.compress(bytes, &mut data[pos..], Flush::Sync);
                    pos += p.output.len();
                    if !p.full {
                        break;
                    }
                    data.resize(data.len() + 65536, 0);
                }
                data.truncate(pos);
                data
            }
            Self::Zstd(options) => zstandard::encode_all_with_options(bytes, options)?,
        };
        Ok((data, crc))
    }
}

// A frame boundary loses Zstd's match history. Look for repeated samples
// across chunks, including TAR records shifted by 512-byte headers. A match
// affects framing only, never the bytes sent to the encoder.
fn shared_history(input: &[u8], chunk: usize) -> bool {
    if input.len() < 2 * chunk {
        return false;
    }
    let samples: std::collections::HashSet<_> = input[..chunk]
        .as_chunks::<512>()
        .0
        .iter()
        .map(|p| &p[..32])
        .collect();
    let mut hits = 0;
    let mut total = 0;
    for part in input[chunk..].as_chunks::<65536>().0 {
        hits += usize::from(samples.contains(&part[..32]));
        total += 1;
    }
    hits * 4 >= total * 3
}

impl Write for Batch<'_> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.input.len() == self.capacity {
            self.flush()?;
        }
        let count = data.len().min(self.capacity - self.input.len());
        self.input.extend_from_slice(&data[..count]);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.input.is_empty() {
            return Ok(());
        }
        let Self {
            pool,
            input,
            codec,
            chunk,
            ctx,
            ..
        } = self;
        // Keep one frame open across subsequent batches if splitting here
        // would repeatedly throw away useful history. Drain at bounded intervals.
        if let Codec::Zstd(options) = codec {
            if self.history.is_none() && shared_history(input, *chunk) {
                self.history = Some(Box::new(zstandard::StreamingEncoder::new(*options)?));
            }
            if let Some(enc) = self.history.as_mut() {
                for part in input.chunks(super::BUFFER) {
                    ctx.check().map_err(io::Error::other)?;
                    enc.push(part)?;
                    self.out.write_all(enc.pending_output())?;
                    enc.consume_output(enc.pending_output_len());
                }
                input.clear();
                return Ok(());
            }
        }
        let results = pool.install(|| {
            input
                .par_chunks(*chunk)
                .map(|part| {
                    ctx.check().map_err(io::Error::other)?;
                    codec.compress(part)
                })
                .collect::<io::Result<Vec<_>>>()
        })?;
        for (data, crc) in results {
            self.ctx.check().map_err(io::Error::other)?;
            self.out.write_all(&data)?;
            if matches!(self.codec, Codec::Gzip(..)) {
                self.crc.combine(&crc);
            }
        }
        self.input.clear();
        Ok(())
    }
}

pub(super) fn write(
    out: &mut dyn Write,
    ctx: &Context,
    bytes: u64,
    codec: Codec<'_>,
    encode: impl FnOnce(&mut dyn Write) -> Result<()>,
) -> Result<()> {
    let chunk = match codec {
        Codec::Gzip(name, _) => {
            // One RFC 1952 member, optional original filename, no timestamp.
            out.write_all(&[
                0x1f,
                0x8b,
                8,
                if name.is_some() { 8 } else { 0 },
                0,
                0,
                0,
                0,
                0,
                255,
            ])?;
            if let Some(name) = name {
                out.write_all(name)?;
                out.write_all(&[0])?;
            }
            1 << 20
        }
        Codec::Zstd(_) => 4 << 20,
    };
    let workers = ctx
        .threads()
        .min(8)
        .min(bytes.div_ceil(chunk as u64) as usize);
    let capacity = chunk * workers;
    let mut batch = Batch {
        out,
        ctx,
        codec,
        chunk,
        capacity,
        input: Vec::with_capacity(capacity),
        pool: rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .build()?,
        crc: Crc::new(),
        history: None,
    };
    encode(&mut batch)?;
    batch.flush()?;
    if let Some(mut enc) = batch.history.take() {
        enc.finish()?;
        batch.out.write_all(enc.pending_output())?;
    }
    if matches!(batch.codec, Codec::Gzip(..)) {
        // Empty final fixed-Huffman block, then CRC32 and ISIZE modulo 2^32.
        batch.out.write_all(&[3, 0])?;
        batch.out.write_all(&batch.crc.sum().to_le_bytes())?;
        batch.out.write_all(&batch.crc.amount().to_le_bytes())?;
    }
    Ok(())
}
