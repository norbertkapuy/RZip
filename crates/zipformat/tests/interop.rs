//! Two-way compatibility with a pinned, independent implementation. No network
//! access during tests. Java and Zip4j are test tools only, never linked to 3Zip.
//!
//! From the project root (JDK 21):
//!   source scripts/env.sh
//!   mkdir -p .tools/zip/interop
//!   curl -fLsS https://repo.maven.apache.org/maven2/net/lingala/zip4j/zip4j/2.12.0/zip4j-2.12.0.jar -o .tools/zip/interop/zip4j-2.12.0.jar
//!   JAVA_HOME="$(/usr/libexec/java_home)" cargo test -p zipformat --test interop -- --ignored --nocapture

use anyhow::{Context as _, Result, ensure};
use std::{env, fs, path::Path, process::Command};
use zipbase::{Context, Format, Options, Sink, Source};

const LIMIT: u64 = 128 * 1024;
const PASSWORD: &str = "Minta-őŰ-2026";
const SHA256: &str = "952cb751cd8ea7ec0397edc598ba8c9c772bdb4ab8caf4aa36f32653f0ce8cfa";

// Run in source-file mode. Both metadata and payload are checked, so a ZIP
// that only *claims* password protection or isn't really split cannot pass.
const REFERENCE: &str = r#"
import java.io.File;
import java.util.ArrayList;
import net.lingala.zip4j.ZipFile;
import net.lingala.zip4j.model.ZipParameters;
import net.lingala.zip4j.model.enums.*;

class Interop {
    public static void main(String[] args) throws Exception {
        try (ZipFile zip = new ZipFile(args[1], args[0].toCharArray())) {
            zip.setUseUtf8CharsetForPasswords(true);
            if (args[2].equals("create")) {
                var files = new ArrayList<File>();
                for (int i = 4; i < args.length; i++) files.add(new File(args[i]));
                var options = new ZipParameters();
                options.setEncryptFiles(true);
                options.setEncryptionMethod(EncryptionMethod.AES);
                options.setAesKeyStrength(AesKeyStrength.KEY_STRENGTH_256);
                zip.createSplitZipFile(files, options, true, Long.parseLong(args[3]));
            } else {
                if (!zip.isSplitArchive()) throw new AssertionError("Not a split ZIP");
                for (var entry : zip.getFileHeaders()) {
                    if (!entry.isEncrypted() || entry.getEncryptionMethod() != EncryptionMethod.AES
                            || entry.getAesExtraDataRecord().getAesKeyStrength() != AesKeyStrength.KEY_STRENGTH_256) {
                        throw new AssertionError("Not AES-256: " + entry.getFileName());
                    }
                }
                zip.extractAll(args[3]);
            }
        }
    }
}
"#;

fn test_both_directions(from_java: bool) -> Result<()> {
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.tools/zip/interop");
    let jar = tools.join("zip4j-2.12.0.jar");
    let digest = Command::new("shasum")
        .args(["-a", "256"])
        .arg(&jar)
        .output()?;
    ensure!(
        digest.status.success()
            && String::from_utf8_lossy(&digest.stdout)
                .split_whitespace()
                .next()
                == Some(SHA256),
        "Hiányzó vagy eltérő Zip4j. Lásd a tests/interop.rs elejét."
    );
    let temp = tempfile::tempdir_in(&tools)?;
    let dir = temp.path();
    let reference = dir.join("Interop.java");
    fs::write(&reference, REFERENCE)?;
    let inputs = dir.join("in");
    let parts = dir.join("parts");
    let extracted = dir.join("out");
    for folder in [&inputs, &parts, &extracted] {
        fs::create_dir(folder)?;
    }
    let archive = parts.join("átadás.zip");
    let mut java = Command::new(
        Path::new(&env::var_os("JAVA_HOME").context("Hiányzik a JAVA_HOME")?).join("bin/java"),
    );
    java.arg("-cp")
        .arg(jar)
        .arg(reference)
        .arg(PASSWORD)
        .arg(&archive);
    let mut state = 1234567_u32;
    let mut sources = Vec::new();
    for (name, length) in [
        ("árvíztűrő tükörfúrógép.bin", 295_301),
        ("fénykép-猫.dat", 119_777),
        ("jegyzék.txt", 37),
    ] {
        let path = inputs.join(name);
        let sample: Vec<u8> = (0..length)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state >> 24) as u8
            })
            .collect();
        fs::write(&path, &sample)?;
        sources.push(Source {
            path,
            name: name.into(),
            is_dir: false,
            size: sample.len() as u64,
        });
    }
    let ctx = Context::default();
    if from_java {
        java.arg("create")
            .arg(LIMIT.to_string())
            .args(sources.iter().map(|s| &s.path));
        ensure!(java.status()?.success(), "Zip4j létrehozási hiba");
        let mut sink = Sink::new(&ctx, Some(&extracted), None);
        zipformat::read(&archive, Some(PASSWORD), &mut sink)?;
        ensure!(sink.finish()?.len() == sources.len());
    } else {
        let mut opts = Options::new(Format::Zip);
        opts.password = Some(PASSWORD.into());
        opts.volume = Some(LIMIT);
        zipformat::create(&archive, &sources, &opts, &ctx)?;
        java.arg("extract").arg(&extracted);
        ensure!(java.status()?.success(), "Zip4j kibontási hiba");
    }
    ensure!(
        archive.is_file()
            && archive.with_extension("z01").is_file()
            && archive.with_extension("z02").is_file()
    );
    for volume in fs::read_dir(&parts)? {
        let volume = volume?;
        ensure!(
            volume.metadata()?.len() <= LIMIT,
            "Túl nagy kötet: {:?}",
            volume.path()
        );
    }
    ensure!(fs::read_dir(&extracted)?.count() == sources.len());
    for source in sources {
        ensure!(
            fs::read(source.path)? == fs::read(extracted.join(&source.name))?,
            "Eltérő adat: {}",
            source.name
        );
    }
    Ok(())
}

#[test]
#[ignore = "JDK és Zip4j 2.12.0 szükséges"]
fn zip4j_to_3zip_aes256_split() -> Result<()> {
    test_both_directions(true)
}

#[test]
#[ignore = "JDK és Zip4j 2.12.0 szükséges"]
fn threezip_to_zip4j_aes256_split() -> Result<()> {
    test_both_directions(false)
}
