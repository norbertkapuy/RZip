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
    Mixed,
    Store,
}

fn sample(src: &Source, ctx: &Context, windows: usize) -> Result<Packing> {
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
    for i in 0..windows {
        ctx.check()?;
        let pos = (u128::from(end) * i as u128 / (windows - 1) as u128) as u64;
        f.read_exact_at(&mut sample, pos)?;
        text &= sample
            .iter()
            .all(|b| b.is_ascii_graphic() || b.is_ascii_whitespace());
        // Locally random windows can be copies of the same distant data.
        if i == 0 {
            first.copy_from_slice(&sample[..64]);
        } else if sample[..64] == first {
            return Ok(Packing::Compress);
        }
        deflate.reset();
        deflate.compress(&sample, &mut out, flate2::FlushCompress::Finish)?;
        if deflate.total_out() >= WINDOW as u64 {
            count += 1;
        }
    }
    Ok(if text {
        Packing::Text
    } else if count == windows {
        Packing::Store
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
                *slot = sample(src, ctx, windows)?;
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
