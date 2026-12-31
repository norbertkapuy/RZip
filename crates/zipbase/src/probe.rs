//! Bounded incompressibility estimates, never used to decode archive data.
use crate::{Context, Level, Source};
use anyhow::{Result, ensure};
use std::fs::File;
use std::os::unix::fs::{FileExt, OpenOptionsExt};

const WINDOW: usize = 16 * 1024;
const MIN_SIZE: u64 = 256 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Packing {
    #[default]
    Compress,
    Text,
    NumericText,
    Mixed,
    // A grouping hint only. Encoders must compare actual bytes before reuse.
    Store(u64),
    Delta(u8),
}

// Rank byte strides cheaply, then require a large, consistent improvement
// in actual compressed size. A low difference alone also occurs in zero runs.
fn stride(data: &[u8]) -> Option<u8> {
    let (cost, distance) = [1u8, 2, 3, 4, 6, 8, 12, 16, 24, 32]
        .into_iter()
        .map(|d| {
            let at = usize::from(d);
            let cost: u32 = data[at..at + 2048]
                .iter()
                .zip(data)
                .map(|(&a, &b)| u32::from(a.wrapping_sub(b).cast_signed().unsigned_abs()))
                .sum();
            (cost, d)
        })
        .min()?;
    (cost < 2048 * 32).then_some(distance)
}

fn sample(src: &Source, ctx: &Context, windows: usize, adaptive: bool) -> Result<Packing> {
    let f = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&src.path)?;
    let meta = f.metadata()?;
    ensure!(
        meta.is_file() && meta.len() == src.size,
        "A forrás megváltozott: {}",
        src.name
    );
    let mut sample = [0; WINDOW];
    let mut out = [0; WINDOW];
    let mut deflate = flate2::Compress::new(flate2::Compression::fast(), false);
    let mut count = 0;
    let end = src.size - WINDOW as u64;
    let mut first = [0; 64];
    let mut text = true;
    let mut numeric = adaptive;
    let mut delta = None;
    let mut hint = 0;
    for i in 0..windows {
        ctx.check()?;
        let pos = (u128::from(end) * i as u128 / (windows - 1) as u128) as u64;
        f.read_exact_at(&mut sample, pos)?;
        text &= sample
            .iter()
            .all(|b| b.is_ascii_graphic() || b.is_ascii_whitespace());
        if numeric && text {
            numeric = sample.iter().filter(|b| b.is_ascii_digit()).count() * 3 >= WINDOW;
        }
        // Locally random windows can be copies of the same distant data.
        if i == 0 {
            first.copy_from_slice(&sample[..64]);
        } else if sample[..64] == first {
            return Ok(Packing::Compress);
        }
        deflate.reset();
        deflate.compress(&sample, &mut out, flate2::FlushCompress::Finish)?;
        let raw = deflate.total_out();
        if adaptive && !text {
            if i == 1 {
                hint = u64::from_le_bytes(sample[..8].try_into().unwrap());
            }
            if i == 0 && raw >= WINDOW as u64 / 16 {
                delta = stride(&sample);
            }
            if let Some(distance) = delta {
                let d = usize::from(distance);
                for j in (d..WINDOW).rev() {
                    sample[j] = sample[j].wrapping_sub(sample[j - d]);
                }
                deflate.reset();
                deflate.compress(&sample, &mut out, flate2::FlushCompress::Finish)?;
                // Do not replace the very cheap COPY path with expensive
                // compression for a marginal win on high-entropy input.
                if deflate.total_out() * 5 >= raw * 4
                    || (raw == WINDOW as u64 && deflate.total_out() > raw / 4)
                {
                    delta = None;
                }
            }
        }
        if raw >= WINDOW as u64 {
            count += 1;
        }
    }
    Ok(if text && numeric {
        Packing::NumericText
    } else if text {
        Packing::Text
    } else if let Some(distance) = delta {
        Packing::Delta(distance)
    } else if count == windows {
        Packing::Store(hint)
    } else if count > 0 {
        Packing::Mixed
    } else {
        Packing::Compress
    })
}

/// Keep source order and join the workers before starting the actual encoders.
pub fn packing(
    sources: &[Source],
    level: Level,
    ctx: &Context,
    format: crate::Format,
) -> Result<Vec<Packing>> {
    ctx.check()?;
    let mut result = vec![Packing::Compress; sources.len()];
    if level == Level::Strong {
        return Ok(result);
    }
    let windows = if format == crate::Format::Rar { 5 } else { 3 };
    let eligible = |s: &Source| !s.is_dir && s.size >= MIN_SIZE;
    let count = sources.iter().filter(|s| eligible(s)).count();
    let workers = ctx.threads().min(8).min(count.div_ceil(2));
    let probe = |files: &[Source], slots: &mut [Packing]| -> Result<()> {
        for (src, slot) in files.iter().zip(slots) {
            ctx.check()?;
            if eligible(src) {
                *slot = sample(
                    src,
                    ctx,
                    windows,
                    format == crate::Format::Seven && level == Level::Balanced,
                )?;
            }
        }
        Ok(())
    };
    if workers > 1 {
        let width = sources.len().div_ceil(workers);
        std::thread::scope(|scope| -> Result<()> {
            let mut tasks = Vec::new();
            for (files, slots) in sources.chunks(width).zip(result.chunks_mut(width)) {
                tasks.push(
                    std::thread::Builder::new().spawn_scoped(scope, move || probe(files, slots))?,
                );
            }
            for task in tasks {
                task.join()
                    .map_err(|_| std::io::Error::other("A fájlminták beolvasása sikertelen."))??;
            }
            Ok(())
        })?;
    } else if count != 0 {
        probe(sources, &mut result)?;
    }
    Ok(result)
}
