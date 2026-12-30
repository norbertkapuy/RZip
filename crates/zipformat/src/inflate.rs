//! Raw DEFLATE for unencrypted ZIP entries. zip-rs bounds the compressed input;
//! Sink meters the output and validates its declared size.
use anyhow::{Result, ensure};
use sirocco::{Format, inflate::Decoder};
use std::io::{BufRead, BufReader, Read, Write};
use zipbase::{Context, Sink};

const CHUNK: usize = 512 * 1024;
const HISTORY: usize = 32 * 1024;

fn fill(
    input: &mut impl BufRead,
    decoder: &mut Decoder,
    buf: &mut [u8],
    ctx: &Context,
) -> Result<(usize, bool)> {
    let mut produced = 0;
    loop {
        ctx.check()?;
        let src = input.fill_buf()?;
        let p = decoder.decompress(src, buf, src.is_empty())?;
        input.consume(p.consumed);
        produced += p.output.len();
        if p.done || p.full {
            return Ok((produced, p.done));
        }
    }
}

// One workspace per archive. Never allocate in proportion to an entry's
// declared size. A completed Decoder starts a new stream on the next call.
pub(super) struct Inflater {
    decoder: Box<Decoder>,
    buf: Vec<u8>,
    next: Vec<u8>,
}

impl Inflater {
    pub(super) fn new() -> Self {
        Self {
            decoder: Box::new(Decoder::new(Format::Deflate)),
            buf: vec![0; CHUNK],
            next: Vec::new(),
        }
    }

    pub(super) fn decode(
        &mut self,
        raw: impl Read + Send,
        size: u64,
        crc: u32,
        sink: &mut Sink<'_>,
    ) -> Result<()> {
        let mut input = BufReader::with_capacity(256 * 1024, raw);
        let Self { decoder, buf, next } = self;
        let mut hash = crc32fast::Hasher::new();
        let ctx = sink.context().clone();
        let mut write = |bytes: &[u8]| -> Result<()> {
            hash.update(bytes);
            sink.write_all(bytes)?;
            Ok(())
        };
        if size >= 4 << 20 && ctx.threads() > 1 {
            super::workers(&ctx)?.install(|| -> Result<()> {
                next.resize(CHUNK, 0);
                let mut offset = 0;
                let (mut n, mut done) = fill(&mut input, decoder, buf, &ctx)?;
                while !done {
                    // DEFLATE references at most the last 32 KiB. Preserve that
                    // history before writing the completed chunk on another worker.
                    next[CHUNK - HISTORY..].copy_from_slice(&buf[CHUNK - HISTORY..]);
                    let dropped = decoder.make_room(next);
                    let (written, decoded) = rayon::join(
                        || write(&buf[offset..offset + n]),
                        || fill(&mut input, decoder, next, &ctx),
                    );
                    written?;
                    (n, done) = decoded?;
                    std::mem::swap(buf, next);
                    offset = CHUNK - dropped;
                }
                write(&buf[offset..offset + n])
            })?;
        } else {
            let mut offset = 0;
            loop {
                let (n, done) = fill(&mut input, decoder, buf, &ctx)?;
                write(&buf[offset..offset + n])?;
                if done {
                    break;
                }
                offset = CHUNK - decoder.make_room(buf);
            }
        }
        ensure!(hash.finalize() == crc, "Sérült ZIP-adat (CRC32).");
        Ok(())
    }
}
