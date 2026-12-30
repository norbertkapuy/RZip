"""Run from the repository root on macOS with Archive Utility set to save beside input."""
import hashlib
import json
import shutil
import subprocess
import tempfile
import time
import zipfile
from pathlib import Path

from benchmark import BIN, MIB, digest, manifest

TOOLS = ['RZip', '7-Zip', 'ditto', 'Archive Utility']


def run(*args):
    start = time.perf_counter_ns()
    subprocess.run(args, check=True, stdout=subprocess.DEVNULL, timeout=180)
    return (time.perf_counter_ns() - start) / 1e6


def generate(folder, case):
    folder.mkdir()
    records = ''.join(f'{i},sensor-{i%173},site-{i%51},{i%738},{i*389%16561},logged\n'
                      for i in range(65000)).encode()[:MIB]
    def noise(i, size):
        return hashlib.shake_256(str(i).encode()).digest(size)
    if case == 'small':
        for i in range(512):
            (folder / f'{i}.txt').write_bytes(records[i*1024:i*1024+16384])
    elif case == 'single':
        (folder / 'data.csv').write_bytes(records * 64)
    elif case == 'mixed':
        for i in range(64):
            (folder / f'{i}.bin').write_bytes(records + noise(i, MIB))
    else:
        (folder / 'noise.bin').write_bytes(noise(0, 32*MIB))


def measure(root, case):
    data = root / 'Data'
    generate(data, case)
    expected = manifest(data)
    common = root / 'common.zip'
    with zipfile.ZipFile(common, 'w', zipfile.ZIP_DEFLATED, compresslevel=6) as z:
        for path in sorted(data.iterdir()):
            z.write(path, 'Data/' + path.name)
    for action in ['create', 'extract']:
        for n in range(9):  # Round zero warms up each tool.
            offset = n % len(TOOLS)
            for tool in TOOLS[offset:] + TOOLS[:offset]:
                with tempfile.TemporaryDirectory(dir=root) as tmp:
                    work = Path(tmp)
                    archive = work / 'Data.zip'
                    out = work / 'out'
                    au = ['open', '-W', '-g', '-n', '-a', 'Archive Utility']
                    if action == 'create':
                        if tool == 'Archive Utility':
                            archive = data.with_suffix('.zip')
                        ms = run(*{
                            'RZip': [BIN, 'create', data, archive, 'plain', '0'],
                            '7-Zip': ['7zz', 'a', '-tzip', '-mm=Deflate', '-mx=6', archive, data],
                            'ditto': ['ditto', '-c', '-k', '--keepParent', data, archive],
                            'Archive Utility': au + [data, '--args', '-archive-format', 'zip'],
                        }[tool])
                        run('ditto', '-x', '-k', archive, out)
                    else:
                        if tool == "Archive Utility":
                            out.mkdir()
                        archive = (out if tool == "Archive Utility" else work) / 'common.zip'
                        shutil.copyfile(common, archive)
                        ms = run(*{
                            'RZip': [BIN, 'extract', archive, out, 'plain', '0'],
                            '7-Zip': ['7zz', 'x', archive, '-o' + str(out)],
                            'ditto': ['ditto', '-x', '-k', archive, out],
                            'Archive Utility': au + [archive],
                        }[tool])
                    size = archive.stat().st_size
                    archive.unlink()
                    if manifest(out / 'Data') != expected:
                        raise ValueError((case, tool, action))
                    print(json.dumps(dict(case=case, action=action, tool=tool,
                                          round=n, ms=ms, bytes=size)), flush=True)


if __name__ == '__main__':
    for sample in ['mixed', 'small', 'single', 'noise']:
        with tempfile.TemporaryDirectory() as directory:
            measure(Path(directory), sample)
