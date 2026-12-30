"""Rebuild ms-compress and link it into a local RZip executable."""
import json
import os
from pathlib import Path
import subprocess as sp

os.chdir(Path(__file__).resolve().parent)
os.environ.update(CARGO_PKG_VERSION="0.2.1", MACOSX_DEPLOYMENT_TARGET="12.0")
args = json.loads(Path("args.json").read_text())
lib = next(a for a in args if a.startswith("libms_compress-"))
sp.run(["rustc", "--crate-name", "ms_compress", "--edition=2024",
        "ms-compress/src/lib.rs", "--crate-type", "lib", "-C", "opt-level=3",
        "-C", "embed-bitcode=no", "--cfg", 'feature="deflate"', "--cfg",
        'feature="lzx"', "--cfg", 'feature="quantum"', "-C",
        "metadata=" + Path("metadata.txt").read_text().strip(), "-o", lib], check=True)
sysroot = Path(sp.check_output(["rustc","--print","target-libdir"],text=True).strip())
sp.run(["cc", *[str(sysroot/a) if not Path(a).exists() and a.endswith(".rlib")
                else a for a in args]], check=True)
