"""Fail closed without printing any embedded local path."""
import os
import sys
from pathlib import Path

binary = Path(sys.argv[1]).read_bytes()
for prefix in ("/Users/", "/home/", "/private/var/folders/", "/var/folders/",
               str(Path.cwd().resolve()), str(Path.home()), os.environ.get("CARGO_HOME")):
    if prefix and len(prefix) > 1 and os.fsencode(prefix) in binary:
        raise SystemExit("Local build path found in executable")
print("No local build prefixes found")
