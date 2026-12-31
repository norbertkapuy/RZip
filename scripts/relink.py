"""Rebuild ms-compress and bzip2-turbo and link them into a local RZip executable."""
import json
import os
from pathlib import Path
import subprocess as sp

os.chdir(Path(__file__).resolve().parent)
os.environ["MACOSX_DEPLOYMENT_TARGET"] = "12.0"
args = json.loads(Path("args.json").read_text())


def library(name):
    return next(a for a in args if a.startswith(f"lib{name}-") and a.endswith(".rlib"))


def rebuild(name, version, features, extra=()):
    crate = name.replace("-", "_")
    metadata = Path(f"{name}.metadata").read_text().strip()
    flags = [value for feature in features for value in ("--cfg", f'feature="{feature}"')]
    sp.run(["rustc", "--crate-name", crate, "--edition=2024", f"{name}/src/lib.rs",
            "--crate-type", "lib", "-C", "opt-level=3", "-C", "embed-bitcode=no",
            *flags, *extra, "-C", f"metadata={metadata}", "-o", library(crate)],
           env={**os.environ, "CARGO_PKG_VERSION": version}, check=True)


rebuild("ms-compress", "0.2.1", ("deflate", "lzx", "quantum"))
rebuild("bzip2-turbo", "0.2.5", ("default", "compress"),
        ("--extern", "crc_turbo=" + library("crc_turbo")))
sysroot = Path(sp.check_output(["rustc", "--print", "target-libdir"], text=True).strip())
# Match the release build's stripped debug information. Otherwise ld
# records absolute paths to the local Rust standard library in the binary.
sp.run(["cc", "-Wl,-S", *[str(sysroot / a) if not Path(a).exists() and a.endswith(".rlib")
                else a for a in args]], check=True)
