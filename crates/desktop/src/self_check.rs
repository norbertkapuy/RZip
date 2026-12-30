//! Exercise the desktop form and engine in the test target only.
use super::{App, Context, EXTENSIONS, Format, Level, Split};
use anyhow::{Context as _, Result, ensure};
use std::collections::HashSet;
use std::fs;
use std::io::Read;
use zeroize::Zeroizing;

pub(super) fn run() -> Result<()> {
    let dir = tempfile::Builder::new().prefix("RZip-check-").tempdir()?;
    let mut random = fs::File::open("/dev/urandom")?;
    let mut data = vec![0u8; 190_000];
    random.read_exact(&mut data)?;
    let input = dir.path().join("Árvíz.bin");
    fs::write(&input, &data)?;
    let mut seed = [0u8; 16];
    random.read_exact(&mut seed)?;
    let secret = Zeroizing::new(format!("{seed:x?}"));
    for (index, format) in Format::WRITABLE.iter().copied().enumerate() {
        ensure!(
            format.extension().eq_ignore_ascii_case(EXTENSIONS[index]),
            "Eltér a választólista és a formátum."
        );
        let form = App {
            name: "Próba".to_owned(),
            dest: dir.path().to_owned(),
            format_idx: index,
            level_idx: 1,
            lock: format.protected(),
            password: secret.clone(),
            confirm: secret.clone(),
            split: format.protected(),
            mode: 0,
            unit: 1,
            size: "100".to_owned(),
            ..App::default()
        };
        let (output, opts, split) = form.pack_request()?;
        ensure!(opts.level == Level::Balanced);
        let paths = engine::create(
            std::slice::from_ref(&input),
            &output,
            &opts,
            split,
            &Context::default(),
        )?;
        let first = paths.first().context("Hiányzik az archívum.")?;
        let archive = if format == Format::Zip {
            &output
        } else {
            first
        };
        let destination = dir.path().join(format!("ellenőrzés-{index}"));
        if format.protected() {
            ensure!(split == Split::Volumes(100_000) && paths.len() > 1);
            for p in &paths {
                ensure!(p.metadata()?.len() <= 100_000)
            }
            ensure!(
                engine::extract(
                    archive,
                    &destination,
                    Some("incorrect"),
                    None,
                    &Context::default()
                )
                .is_err()
            );
            ensure!(!destination.exists());
        }
        let pass = opts.password.as_deref();
        let listing = engine::list(archive, pass, &Context::default())?;
        ensure!(listing.len() == 1 && !listing[0].is_dir);
        let selection = HashSet::from([listing[0].name.clone()]);
        engine::extract(
            archive,
            &destination,
            pass,
            Some(&selection),
            &Context::default(),
        )?;
        ensure!(fs::read(destination.join(&listing[0].name))? == data);
        println!(
            "{}  OK  {} rész{}",
            EXTENSIONS[index],
            paths.len(),
            if format.protected() {
                " · jelszóval"
            } else {
                ""
            }
        );
    }
    dir.close()?;
    Ok(())
}
#[test]
fn application_roundtrip() {
    run().unwrap();
}
