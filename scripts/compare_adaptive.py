"""Interleaved 7z Balanced benchmarks with independent extraction checks.

Run from the repository root with the project's Cargo environment active.
Round 0 warms up each command. The external reader is only a test oracle.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile
import time

from benchmark import BIN, MIB, digest, manifest
from compare_7z import prepare

ORIGINAL = ('mixed', 'text', 'random', 'distinct')
CASES = ORIGINAL + ('backups', 'packages', 'source', 'ascii', 'sensor', 'rgb', 'noisy-rgb')


def cargo_file(pattern):
    cargo = Path(os.environ.get('CARGO_HOME', Path.home() / '.cargo'))
    return next((cargo / 'registry').glob(pattern))


def generate(root, case):
    if case in ORIGINAL:
        return prepare(root, case)
    data = root / 'Data'
    data.mkdir()
    if case == 'backups':
        seed = hashlib.shake_256(b'backup').digest(2 * MIB - 3)
        for i in range(8):
            b = bytearray(seed)
            b[i * 73917] = i
            (data / f'snapshot{i}.dat').write_bytes(b)
    elif case == 'packages':
        for name in ('lzma-turbo-0.12.6.crate', 'sevenz-turbo-0.31.10.crate'):
            source = cargo_file('cache/*/' + name)
            for i in range(4):
                shutil.copyfile(source, data / f'{i}-{name}')
    elif case == 'ascii':
        source = cargo_file('src/*/lzma-turbo-0.12.6/src')
        content = b''.join(p.read_bytes() for p in sorted(source.rglob('*.rs')))
        (data / 'combined.txt').write_bytes(content.decode().encode('ascii', 'backslashreplace'))
    elif case == 'source':
        source = cargo_file('src/*/lzma-turbo-0.12.6/src')
        for path in sorted(source.rglob('*.rs')):
            dest = data / path.relative_to(source)
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, dest)
    elif case == 'sensor':
        with (data / 'sensor.bin').open('wb') as f:
            for i in range(262144):
                f.write(struct.pack('<IIII', i * 1009, 1536000 + i * 17,
                                    1000000000 - i * 13, 150000 + i * 31))
    elif case in ('rgb', 'noisy-rgb'):
        pixels = bytearray()
        for y in range(1024):
            for x in range(1024):
                pixels.extend(((x + y) & 255, (x + 3 * y) & 255, (x * y // 512) & 255))
        if case == 'noisy-rgb':
            noise = hashlib.shake_256(b'rgb').digest(len(pixels))
            pixels = bytes((x + (n & 7)) & 255 for x, n in zip(pixels, noise))
        (data / 'render.ppm').write_bytes(b'P6\n1024 1024\n255\n' + pixels)
    return manifest(data)


def timed(cmd, cwd):
    start = time.perf_counter_ns()
    with subprocess.Popen(cmd, cwd=cwd, stdout=subprocess.DEVNULL) as proc:
        _, status, usage = os.wait4(proc.pid, 0)
        end = time.perf_counter_ns()
        proc.returncode = os.waitstatus_to_exitcode(status)
        if proc.returncode:
            raise subprocess.CalledProcessError(proc.returncode, cmd)
    return (end - start) / 1e6, usage.ru_maxrss


def measure(cfg, root, case):
    expected = generate(root, case)
    total = sum(size for size, _ in expected.values())
    tools = [('before', cfg.before.resolve()), ('candidate', cfg.candidate.resolve()),
             ('7zz', Path(shutil.which('7zz')))]
    identities = {name: digest(path) for name, path in tools}
    for index in range(cfg.rounds + 1):
        shift = index % len(tools)
        for name, binary in tools[shift:] + tools[:shift]:
            with tempfile.TemporaryDirectory(dir=root) as tmp:
                work = Path(tmp)
                archive = work / 'Data.7z'
                out = work / 'out'
                if name == '7zz':
                    create = [binary, 'a', '-t7z', '-mx=5', archive, 'Data']
                    extract = [binary, 'x', archive, '-o' + str(out)]
                    check = [cfg.candidate.resolve(), 'extract', archive,
                             work / 'verified', 'plain', '0']
                else:
                    create = [binary, 'create', root / 'Data', archive, 'plain', '0']
                    extract = [binary, 'extract', archive, out, 'plain', '0']
                    check = ['7zz', 'x', archive, '-o' + str(work / 'verified')]
                pack, rss = timed(create, root)
                unpack, read_rss = timed(extract, root)
                subprocess.run(check, check=True, stdout=subprocess.DEVNULL, cwd=root)
                for target in [out, work / 'verified']:
                    if sorted(p.name for p in target.iterdir()) != ['Data'] or manifest(target / 'Data') != expected:
                        raise ValueError((case, name, index, target))
                print(json.dumps(dict(case=case, tool=name, round=index, input_bytes=total,
                                      bytes=archive.stat().st_size, create_ms=pack,
                                      extract_ms=unpack, create_rss=rss, extract_rss=read_rss,
                                      binary=identities[name], sha256=digest(archive))), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('before', type=Path)
    parser.add_argument('--candidate', default=BIN, type=Path)
    parser.add_argument('--rounds', default=6, type=int)
    parser.add_argument('--cases', choices=CASES, nargs='+', default=CASES)
    args = parser.parse_args()
    for sample in args.cases:
        with tempfile.TemporaryDirectory() as directory:
            measure(args, Path(directory).resolve(), sample)
