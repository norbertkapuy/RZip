//! Compatibility for zero-byte files emitted by rar-rs 0.25.0.
//! Only our own freshly staged, single-volume, unencrypted RAR5 output
//! (no quick-open or recovery records) reaches this code.
use anyhow::{Context as _, Result, ensure};
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::Path;
use zipbase::Context;

const BAD: &str = "Hibás RAR5-fejléc az új archívumban.";

// RAR5 variable-length unsigned integer, including padded size fields.
fn vint(data: &[u8], pos: &mut usize) -> Result<u64> {
    let mut value = 0;
    for shift in (0..64).step_by(7) {
        let b = *data.get(*pos).context(BAD)?;
        *pos += 1;
        ensure!(shift < 63 || b <= 1, BAD);
        value |= u64::from(b & 127) << shift;
        if b < 128 {
            return Ok(value);
        }
    }
    anyhow::bail!(BAD)
}

pub(super) fn normalize(path: &Path, mut empty: usize, ctx: &Context) -> Result<()> {
    let file = File::options().read(true).write(true).open(path)?;
    let len = file.metadata()?.len();
    let mut signature = [0; 8];
    file.read_exact_at(&mut signature, 0)?;
    ensure!(&signature == b"Rar!\x1a\x07\x01\x00", BAD);
    let mut offset = 8;
    let mut header = Vec::new();
    while empty > 0 {
        ctx.check()?;
        // Four CRC bytes, then at most three bytes of header length.
        let mut prefix = [0; 7];
        file.read_exact_at(&mut prefix, offset)?;
        let mut pos = 4;
        let size = vint(&prefix, &mut pos)? as usize;
        ensure!((2..1 << 21).contains(&size), BAD);
        header.resize(pos + size, 0);
        file.read_exact_at(&mut header, offset)?;
        ensure!(
            crc32fast::hash(&header[4..]).to_le_bytes() == header[..4],
            BAD
        );
        let kind = vint(&header, &mut pos)?;
        let flag_pos = pos;
        let flags = vint(&header, &mut pos)?;
        if flags & 1 != 0 {
            vint(&header, &mut pos)?; // extra area length
        }
        let packed = if flags & 2 != 0 {
            vint(&header, &mut pos)?
        } else {
            0
        };
        if kind == 2 && packed == 0 {
            let at = pos;
            let file_flags = vint(&header, &mut pos)?;
            let unpacked = vint(&header, &mut pos)?;
            if file_flags & 1 == 0 && unpacked == 0 {
                if flags & 2 == 0 {
                    // libarchive expects an explicit data area on regular
                    // files. Reuse the padding of the two-byte unpacked zero
                    // for a packed zero. No offsets or payloads move.
                    ensure!(header[at..pos] == [file_flags as u8, 0x80, 0], BAD);
                    header[flag_pos] |= 2;
                    header[at..pos].copy_from_slice(&[0, file_flags as u8, 0]);
                    let crc = crc32fast::hash(&header[4..]);
                    header[..4].copy_from_slice(&crc.to_le_bytes());
                    file.write_all_at(&header, offset)?;
                }
                empty -= 1;
            }
        }
        offset = offset
            .checked_add(header.len() as u64)
            .and_then(|n| n.checked_add(packed))
            .filter(|&n| n <= len)
            .context(BAD)?;
    }
    Ok(())
}
