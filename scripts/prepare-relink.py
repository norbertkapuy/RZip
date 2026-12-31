"""Stage the two replaceable libraries and compiled inputs for offline relinking."""
import json
import shutil
import subprocess
from pathlib import Path

root = Path("target/relink")
for crate, version, capture in (("ms-compress", "0.2.1", "ms"),
                                ("bzip2-turbo", "0.2.5", "bzip2")):
    flags = json.loads(Path(f"target/{capture}.json").read_text())
    metadata = next(x.split("=")[1] for x in flags if x.startswith("metadata="))
    source = next(Path(x) for x in flags if x.endswith("/src/lib.rs")).parents[1]
    if source.name != f"{crate}-{version}":
        raise SystemExit(f"Unexpected source for {crate}")
    (root / f"{crate}.metadata").write_text(metadata)
    shutil.copytree(source, root / crate, ignore=shutil.ignore_patterns(".cargo-ok"))

shutil.copy("scripts/relink.py", root)
shutil.copy("docs/CAB.md", root)
sysroot = Path(subprocess.check_output(["rustc", "--print", "target-libdir"], text=True).strip())
for p in root.glob("*.rlib"):
    if (sysroot / p.name).exists() or p.name.startswith(("libms_compress-", "libbzip2_turbo-")):
        p.unlink()
    elif not p.name.startswith("libcrc_turbo-"):
        # rustc needs crc-turbo metadata to compile the Bzip2 codec.
        subprocess.run(["ar", "-d", str(p), "lib.rmeta", "lib.rmeta-link"], check=True)
for p in root.rglob("*"):
    if p.is_symlink() or (p.is_file() and b"/Users/" in p.read_bytes()):
        raise SystemExit(f"Review {p}")
