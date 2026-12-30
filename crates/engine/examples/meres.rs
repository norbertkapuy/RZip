//! Test harness only. Package the desktop executable, never this example.
use anyhow::{Context as _, Result, bail, ensure};
use engine::{Context, Format, Options, Split, create, extract};
use std::io::{self, Read};
use std::path::Path;
use std::time::{Duration, Instant};

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [action, input, out, protected, limit] = args.as_slice() else {
        bail!(
            "meres <create|extract|cancel> <bemenet> <kimenet> <plain|protected> <kötetméret bájtban, 0 = nincs>"
        );
    };
    let ctx = Context::default();
    let mut secret = String::new();
    let password = match protected.as_str() {
        "plain" => None,
        "protected" => {
            io::stdin().read_to_string(&mut secret)?;
            ensure!(!secret.is_empty(), "A próbajelszó üres.");
            Some(secret.as_str())
        }
        _ => bail!("Ismeretlen védelem."),
    };
    let input = Path::new(input);
    let out = Path::new(out);
    if action == "extract" {
        extract(input, out, password, None, &ctx)?;
        return Ok(());
    }
    let kind = engine::detect(out).context("Ismeretlen kimeneti formátum.")?;
    ensure!(
        matches!(
            kind,
            Format::Zip | Format::Seven | Format::Tar | Format::TarGz | Format::Rar
        ),
        "ZIP, 7z, TAR, TAR.GZ vagy RAR szükséges."
    );
    let mut opts = Options::new(kind);
    opts.password = password.map(str::to_owned);
    let split = match limit.parse::<u64>()? {
        0 => Split::None,
        n => Split::Volumes(n),
    };
    let inputs = [input.to_owned()];
    match action.as_str() {
        "create" => {
            create(&inputs, out, &opts, split, &ctx)?;
        }
        "cancel" => {
            std::thread::scope(|scope| -> Result<()> {
                let worker = scope.spawn(|| create(&inputs, out, &opts, split, &ctx));
                let deadline = Instant::now() + Duration::from_secs(2);
                while ctx.total() == 0 && !worker.is_finished() && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(1));
                }
                std::thread::sleep(Duration::from_millis(15));
                ensure!(
                    !worker.is_finished(),
                    "A művelet a kérés előtt befejeződött."
                );
                let start = Instant::now();
                ctx.cancel();
                let result = worker
                    .join()
                    .map_err(|_| anyhow::anyhow!("A mérőszál leállt."))?;
                let latency = start.elapsed().as_secs_f64() * 1000.0;
                let error = result.err().context("A megszakítás nem sikerült.")?;
                ensure!(
                    !out.exists() && format!("{error:#}").contains("megszakít"),
                    "Nem várt megszakítási eredmény: {error:#}"
                );
                println!("{latency:.4}");
                Ok(())
            })?;
        }
        _ => bail!("Ismeretlen mérési művelet."),
    }
    Ok(())
}
