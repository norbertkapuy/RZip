#!/usr/bin/env python3
"""Save the exact library inputs used by the local relink kit."""
import json
import os
from pathlib import Path
import sys

args = sys.argv[2:]
if '--crate-name' in args:
    name = args[args.index('--crate-name') + 1]
    if name in ('ms_compress', 'bzip2_turbo'):
        capture = Path(os.environ['CAPTURE'])
        if name == 'bzip2_turbo':
            capture = capture.with_name('bzip2.json')
        capture.write_text(json.dumps(args))
os.execvp(sys.argv[1], sys.argv[1:])
