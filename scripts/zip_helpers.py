"""Compare the RZip engine, Keka CLI and BetterZip 7za on identical ZIP inputs."""
import argparse
import json
import subprocess
import tempfile
import time
import zipfile
from pathlib import Path
from benchmark import BIN, manifest, digest
from mac_zip import generate

def measure(root, case, cfg):
    data = root / 'Data'
    generate(data, case)
    expected = manifest(data)
    common = root / 'common.zip'
    with zipfile.ZipFile(common, 'w', zipfile.ZIP_DEFLATED, compresslevel=6) as z:
        for path in sorted(data.iterdir()):
            z.write(path, 'Data/' + path.name)
    engines = [('RZip', [BIN]), ('Keka', [cfg.keka.resolve(), '--ignore-file-access', '--cli', '7zz']),
               ('BetterZip', [cfg.betterzip.resolve() / 'Contents/Helpers/7za'])]
    for action in ['create', 'extract']:
        for n in range(7):
            shift = n % len(engines)
            for name, prefix in engines[shift:] + engines[:shift]:
                with tempfile.TemporaryDirectory(dir=root) as tmp:
                    out = Path(tmp) / 'out'
                    create = action == 'create'
                    archive = Path(tmp) / 'Data.zip' if create else common
                    if name == 'RZip':
                        args = [action, data if create else archive, archive if create else out, 'plain', '0']
                    else:
                        args = (['a', '-tzip', '-mm=Deflate', '-mx=6', archive, data] if create
                                else ['x', archive, '-o' + str(out)])
                    start = time.perf_counter_ns()
                    subprocess.run(prefix + args, cwd=root, stdout=subprocess.DEVNULL, check=True)
                    ms = (time.perf_counter_ns() - start) / 1e6
                    if create:
                        subprocess.run(['ditto', '-x', '-k', archive, out], check=True)
                    if manifest(out / 'Data') != expected:
                        raise ValueError((case, action, name, n))
                    print(json.dumps(dict(case=case, action=action, tool=name, round=n, ms=ms,
                                          bytes=archive.stat().st_size, sha256=digest(archive))), flush=True)

if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('scratch', type=Path)
    parser.add_argument('--keka', type=Path, default=Path('/Applications/Keka.app/Contents/MacOS/Keka'))
    parser.add_argument('--betterzip', type=Path, default=Path('/Applications/BetterZip.app'))
    args = parser.parse_args()
    for sample in ['mixed', 'small']:
        with tempfile.TemporaryDirectory(dir=args.scratch.resolve()) as directory:
            measure(Path(directory), sample, args)
