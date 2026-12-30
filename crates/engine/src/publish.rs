//! All destinations are adjacent to a private per-job directory. Rename each
//! without replacement, and move already published files back on error.
use anyhow::{Context as _, Result, bail, ensure};
use std::{
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};
use zipbase::Context;

pub fn parent_of(path: &Path) -> Result<&Path> {
    let p = path.parent().context("Érvénytelen célnév.")?;
    let parent = if p.as_os_str().is_empty() {
        Path::new(".")
    } else {
        p
    };
    ensure!(parent.is_dir(), "Nem található a célmappa.");
    absent(path)?;
    Ok(parent)
}
fn absent(path: &Path) -> Result<()> {
    match path.symlink_metadata() {
        Ok(_) => bail!(
            "Már létezik: {}. Válasszon másik nevet vagy célmappát.",
            path.display()
        ),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}
#[cfg(target_os = "macos")]
fn exclusive(from: &Path, to: &Path) -> Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let a = CString::new(from.as_os_str().as_bytes())?;
    let b = CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: both owned NUL-terminated strings outlive this synchronous system call.
    if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_EXCL) } != 0 {
        return Err(std::io::Error::last_os_error())
            .with_context(|| format!("Sikertelen mentés: {}", to.display()));
    }
    Ok(())
}
#[cfg(target_os = "linux")]
fn exclusive(from: &Path, to: &Path) -> Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let a = CString::new(from.as_os_str().as_bytes())?;
    let b = CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: both owned strings are live and NUL-terminated.
    if unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            a.as_ptr(),
            libc::AT_FDCWD,
            b.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    } != 0
    {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

pub fn publish(pairs: &[(PathBuf, PathBuf)], ctx: &Context) -> Result<()> {
    let mut identities = Vec::with_capacity(pairs.len());
    for (from, to) in pairs {
        ctx.check()?;
        absent(to)?;
        let stat = from.symlink_metadata()?;
        identities.push((stat.dev(), stat.ino()));
    }
    for (i, (from, to)) in pairs.iter().enumerate() {
        if let Err(e) = ctx.check().and_then(|()| exclusive(from, to)) {
            let mut left = Vec::new();
            for j in (0..i).rev() {
                let (stage, published) = &pairs[j];
                if !published
                    .symlink_metadata()
                    .is_ok_and(|s| (s.dev(), s.ino()) == identities[j])
                    || exclusive(published, stage).is_err()
                {
                    left.push(published.display().to_string());
                }
            }
            if !left.is_empty() {
                bail!(
                    "A mentés megszakadt. Ellenőrizze ezeket a részeket: {}. {e}",
                    left.join(", ")
                )
            }
            return Err(e);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn conflict_rollback() -> Result<()> {
        let d = tempfile::tempdir()?;
        let a = d.path().join("a");
        let b = d.path().join("b");
        let dest = d.path().join("collision");
        fs::write(&a, b"first")?;
        fs::write(&b, b"second")?;
        let pairs = [(a.clone(), dest.clone()), (b.clone(), dest.clone())];
        assert!(publish(&pairs, &Context::default()).is_err());
        assert_eq!(fs::read(a)?, b"first");
        assert_eq!(fs::read(b)?, b"second");
        assert!(!dest.exists());
        Ok(())
    }
}
