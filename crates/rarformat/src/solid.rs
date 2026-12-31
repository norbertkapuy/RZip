//! Solid compression trades independent access and parallel encoding for
//! cross-file matches. Only use it on short runs of similar members.
use anyhow::{Result, ensure};
use std::os::unix::fs::{FileExt, OpenOptionsExt};
use zipbase::{Context, Level, Options, Source, probe::Packing};

pub(super) fn order(
    sources: &[Source],
    plan: &[Packing],
    opts: &Options,
    ctx: &Context,
) -> Result<Option<Vec<usize>>> {
    if opts.level == Level::Fast
        || opts.password.is_some()
        || opts.volume.is_some()
        || sources.len() > 256
        || sources.iter().fold(0u64, |n, s| n.saturating_add(s.size)) > 32 << 20
    {
        return Ok(None);
    }
    let mut order = Vec::new();
    let mut stored = Vec::new();
    let mut members = Vec::new();
    for (i, s) in sources.iter().enumerate() {
        if s.is_dir {
            order.push(i);
        } else if s.size == 0 || matches!(plan[i], Packing::Store(_)) {
            // STORE resets the window. Keep these out of the text run.
            stored.push(i);
        } else if (256 << 10..=4 << 20).contains(&s.size)
            && (opts.level == Level::Strong || plan[i] == Packing::Text)
        {
            members.push(i);
        } else {
            return Ok(None);
        }
    }
    // Balanced keeps the fast STORE path on high-entropy files. Strong
    // normally encodes every member, so repeated binaries can participate.
    if !(2..=32).contains(&members.len()) {
        return Ok(None);
    }
    members.sort_by_key(|&i| sources[i].size);
    for group in members.chunk_by(|&a, &b| sources[a].size == sources[b].size) {
        if group.len() < 2 || !similar(group, sources, ctx)? {
            return Ok(None);
        }
    }
    order.extend(members);
    order.extend(stored);
    Ok(Some(order))
}

fn similar(group: &[usize], sources: &[Source], ctx: &Context) -> Result<bool> {
    // These samples affect only the method. The codec always reads and
    // hashes each member in full, including files with identical samples.
    let mut head = [[0u8; 1024]; 3];
    for (i, &id) in group.iter().enumerate() {
        ctx.check()?;
        let s = &sources[id];
        let f = std::fs::File::options()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&s.path)?;
        let meta = f.metadata()?;
        ensure!(
            meta.is_file() && meta.len() == s.size,
            "A forrás megváltozott: {}",
            s.name
        );
        let mut same = 0;
        for (index, reference) in head.iter_mut().enumerate() {
            let mut sample = [0; 1024];
            f.read_exact_at(&mut sample, s.size * (index as u64 + 1) / 4)?;
            if i == 0 {
                *reference = sample;
            }
            // Shared zero-filled padding is weak evidence of similarity.
            same += usize::from(sample == *reference && sample.iter().any(|&b| b != sample[0]));
        }
        if same < 2 {
            return Ok(false);
        }
    }
    Ok(true)
}
