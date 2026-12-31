//! A restricted LZMA2 encoder for aligned copies of already packed data.
//! Store changed pieces verbatim. Each identical piece is a normal LZMA
//! distance match followed by long rep0 matches, with a fresh probability
//! model but the same dictionary. No special decoder or archive extension.
use std::io::{self, Write};

const MATCH: usize = 273;
pub(super) const CHUNK: usize = MATCH * 240; // fits one raw LZMA2 chunk
pub(super) const LIMIT: u64 = 8 << 20;

// Range coder for a single repeated piece. All symbols except the distance
// take fixed paths in their respective probability trees.
struct Range {
    bytes: Vec<u8>,
    low: u64,
    width: u32,
    cache: u8,
    pending: usize,
}

impl Range {
    fn shift(&mut self) {
        let low = self.low as u32;
        let carry = (self.low >> 32) as u8;
        if low < 0xff00_0000 || carry != 0 {
            self.bytes.push(self.cache.wrapping_add(carry));
            self.bytes.extend(std::iter::repeat_n(
                0xffu8.wrapping_add(carry),
                self.pending,
            ));
            self.pending = 0;
            self.cache = (low >> 24) as u8;
        } else {
            self.pending += 1;
        }
        self.low = u64::from(low << 8);
    }

    fn split(&mut self, bound: u32, one: bool) {
        if one {
            self.low += u64::from(bound);
            self.width -= bound;
        } else {
            self.width = bound;
        }
        if self.width < 1 << 24 {
            self.width <<= 8;
            self.shift();
        }
    }

    fn bit(&mut self, prob: &mut u32, one: bool) {
        self.split((self.width >> 11) * *prob, one);
        if one {
            *prob -= *prob >> 5;
        } else {
            *prob += (2048 - *prob) >> 5;
        }
    }

    fn initial(&mut self, one: bool) {
        self.bit(&mut 1024, one);
    }
}

fn matches(distance: u32, count: usize) -> Vec<u8> {
    debug_assert!((1..=CHUNK / MATCH).contains(&count));
    debug_assert!((129..=LIMIT as u32).contains(&distance));
    let mut rc = Range {
        bytes: Vec::new(),
        low: 0,
        width: u32::MAX,
        cache: 0,
        pending: 0,
    };
    // State 0. Match, not a repeat, high length 255 + 18.
    rc.initial(true);
    rc.initial(false);
    for _ in 0..10 {
        rc.initial(true);
    }
    // Distances above 127 use a 6-bit slot, direct bits and 4 reverse
    // alignment bits. Each tree node here is visited exactly once.
    let d = distance - 1;
    let bits = d.ilog2() - 1;
    let slot = (bits + 1) * 2 + ((d >> bits) & 1);
    for i in (0..6).rev() {
        rc.initial(slot & (1 << i) != 0);
    }
    for i in (4..bits).rev() {
        rc.width >>= 1;
        if d & (1 << i) != 0 {
            rc.low += u64::from(rc.width);
        }
        if rc.width < 1 << 24 {
            rc.width <<= 8;
            rc.shift();
        }
    }
    for i in 0..4 {
        rc.initial(d & (1 << i) != 0);
    }
    // After the ordinary match, the first rep uses state 7, all others
    // state 11. The rep length tree is shared. pb=0 means one position.
    let mut flags = [[1024; 4]; 2];
    let mut length = [1024; 10];
    for i in 1..count {
        let state = &mut flags[usize::from(i > 1)];
        for (prob, one) in state.iter_mut().zip([true, true, false, true]) {
            rc.bit(prob, one);
        }
        for prob in &mut length {
            rc.bit(prob, true);
        }
    }
    for _ in 0..5 {
        rc.shift();
    }
    rc.bytes
}

pub(super) struct Copies {
    previous: Vec<u8>,
    full: Vec<u8>,
    first: bool,
}

impl Copies {
    pub(super) fn new(size: usize) -> Self {
        Self {
            previous: vec![0; size],
            full: matches(size as u32, CHUNK / MATCH),
            first: true,
        }
    }

    fn emit_match(&self, out: &mut impl Write, len: usize) -> io::Result<()> {
        if len == 0 {
            return Ok(());
        }
        let tail;
        let encoded = if len == CHUNK {
            &self.full
        } else {
            tail = matches(self.previous.len() as u32, len / MATCH);
            &tail
        };
        // 0xc0 resets properties and state, retaining the dictionary.
        out.write_all(&[0xc0])?;
        out.write_all(&((len - 1) as u16).to_be_bytes())?;
        out.write_all(&((encoded.len() - 1) as u16).to_be_bytes())?;
        out.write_all(&[0])?; // lc = lp = pb = 0
        out.write_all(encoded)
    }

    pub(super) fn chunk(
        &mut self,
        out: &mut impl Write,
        offset: usize,
        data: &[u8],
    ) -> io::Result<()> {
        let end = offset + data.len();
        let old = &self.previous[offset..end];
        // A small edit need not cost the entire 64 KiB piece. Keep the two
        // equal ends in whole matches and store the changed middle literally.
        let (prefix, suffix) = if self.first {
            (0, 0)
        } else if old == data {
            (data.len() / MATCH * MATCH, 0)
        } else {
            let prefix = old
                .as_chunks::<MATCH>()
                .0
                .iter()
                .zip(data.as_chunks::<MATCH>().0)
                .take_while(|(a, b)| a == b)
                .count()
                * MATCH;
            let suffix = old[prefix..]
                .rchunks_exact(MATCH)
                .zip(data[prefix..].rchunks_exact(MATCH))
                .take_while(|(a, b)| a == b)
                .count()
                * MATCH;
            (prefix, suffix)
        };
        self.emit_match(out, prefix)?;
        let raw = &data[prefix..data.len() - suffix];
        if !raw.is_empty() {
            out.write_all(&[if self.first && offset == 0 { 1 } else { 2 }])?;
            out.write_all(&((raw.len() - 1) as u16).to_be_bytes())?;
            out.write_all(raw)?;
            self.previous[offset + prefix..end - suffix].copy_from_slice(raw);
        }
        self.emit_match(out, suffix)?;
        if end == self.previous.len() {
            self.first = false;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn every_length_and_dictionary_edges() -> io::Result<()> {
        // Exercise range carries, distance slots, final raw tails and
        // dictionary wrap with the independent general-purpose decoder.
        let mut sizes: Vec<_> = (1..=240).map(|n| 4 * CHUNK + n * MATCH + n % 17).collect();
        for power in 18..=23 {
            let size = 1 << power;
            sizes.extend([
                size - 1,
                size,
                size + 1,
                size + size / 2 - 1,
                size + size / 2,
            ]);
        }
        for size in sizes.into_iter().filter(|&n| n <= LIMIT as usize) {
            let original: Vec<_> = (0..size)
                .map(|n| (n ^ (n >> 9) ^ (n >> 16)) as u8)
                .collect();
            let mut writer = Copies::new(size);
            let mut stream = Vec::new();
            for _ in 0..2 {
                for (i, data) in original.chunks(CHUNK).enumerate() {
                    writer.chunk(&mut stream, i * CHUNK, data)?;
                }
            }
            stream.push(0);
            let prop = ((size.next_power_of_two().ilog2() - 12) * 2) as u8;
            let mut decoder = lzma_turbo::Lzma2Reader::new(&stream[..], prop)?;
            let mut buffer = vec![0; size];
            for _ in 0..2 {
                decoder.read_exact(&mut buffer)?;
                assert!(buffer == original, "distance {size}");
            }
            assert_eq!(decoder.read(&mut buffer)?, 0);
        }
        Ok(())
    }
}
