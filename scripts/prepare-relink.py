import json,shutil,subprocess
from pathlib import Path
root=Path("target/relink")
flags=json.loads(Path("target/ms.json").read_text())
(root/"metadata.txt").write_text(next(x.split("=")[1] for x in flags if x.startswith("metadata=")))
src=Path(flags[3]).parents[1]
assert src.name=="ms-compress-0.2.1"
shutil.copytree(src,root/"ms-compress",ignore=shutil.ignore_patterns(".cargo-ok"))
shutil.copy("scripts/relink.py",root)
shutil.copy("docs/CAB.md",root)
sysroot=Path(subprocess.check_output(["rustc","--print","target-libdir"],text=True).strip())
for p in root.glob("*.rlib"):
    if (sysroot/p.name).exists() or p.name.startswith("libms_compress-"):
        p.unlink()
    else:
        subprocess.run(["ar","-d",str(p),"lib.rmeta","lib.rmeta-link"],check=True)
for p in root.rglob("*"):
    if p.is_file() and (b"/Users/" in p.read_bytes() or p.is_symlink()):
        raise SystemExit(f"Review {p}")
