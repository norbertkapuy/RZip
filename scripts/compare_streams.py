"""Interleaved end-to-end file benchmarks for Gzip, Zstandard, XZ and Bzip2.
Use a scratch directory inside Keka's Data/tmp. All inputs are synthetic.
Keka --cli and BetterZip's bundled helpers are not GUI measurements.
"""
import argparse
import json
import os
import subprocess
import tempfile
import time
from pathlib import Path

from benchmark import BIN, digest, manifest
from compare_formats import generate


def run(cmd, cwd, out=None):
    with open(out or os.devnull, 'wb') as stream:
        subprocess.run(cmd, check=True, cwd=cwd, stdout=stream, stdin=subprocess.DEVNULL,
                       env={**os.environ, 'COPYFILE_DISABLE': '1'})


def external(cfg, tool, create, root, work, archive, tar, suffix):
    keka = tool == 'Keka'
    cli = [cfg.keka, '--ignore-file-access', '--cli']
    helpers = cfg.betterzip / 'Contents/Helpers'
    tar_cmd = cli + ['tar', '--no-mac-metadata'] if keka else [helpers / 'gnutar']
    plain = work / ('Data.tar' if tar else 'sample.bin')
    if create and tar:
        run(tar_cmd + ['-cf', plain, '-C', root, 'Data'], root)
    if suffix in ('bz2', 'xz'):
        binary = 'pbzip2' if suffix == 'bz2' else 'xz'
        cmd = cli + [binary] if keka else [helpers / binary]
        run(cmd + ['-k', '-6' if create else '-d', plain if create else archive], work)
    elif suffix == 'zst':
        zstd = cli + ['zstd'] if keka else [helpers / 'zstd']
        run(zstd + ['-q', '-3' if create else '-d', plain if create else archive,
                    '-o', archive if create else plain], work)
    elif keka:
        run(cli + ['pigz', '-k', '-6' if create else '-d', plain if create else archive], work)
    elif create:
        run([helpers / '7za', 'a', '-tgzip', '-mx=5', archive, plain.name], work)
    else:
        run([helpers / '7za', 'x', '-tgzip', '-so', archive], work, plain)
    if tar and not create:
        run(tar_cmd + ['-xf', plain, '-C', work], work)


def measure(cfg, root, case, fmt):
    tar, suffix = fmt.startswith('tar.'), fmt.split('.')[-1]
    data = root / 'Data'
    generate(data, case)
    src = data if tar else root / 'sample.bin'
    if not tar:
        src.write_bytes(b''.join(p.read_bytes() for p in sorted(data.iterdir())))
    verify = manifest if tar else digest
    expected = verify(src)
    raw = root / 'Data.tar' if tar else src
    if tar:
        run(['bsdtar', '--no-xattrs', '--no-mac-metadata', '-cf', raw, 'Data'], root)
    common = root / (raw.name + '.' + suffix)
    codec = {'gz': 'gzip', 'zst': 'zstd', 'xz': 'xz', 'bz2': 'bzip2'}[suffix]
    run([codec, '-3' if suffix == 'zst' else '-6', '-c', raw], root, common)
    reference = digest(common)
    for action in ('create', 'extract'):
        create = action == 'create'
        for n in range(cfg.rounds + 1):
            k = n % len(cfg.tools)
            for tool in cfg.tools[k:] + cfg.tools[:k]:
                with tempfile.TemporaryDirectory(dir=root) as tmp:
                    work = Path(tmp)
                    archive = work / common.name
                    result = work / 'output'
                    if not create:
                        os.link(common, archive)
                    elif not tar:
                        os.link(src, work / src.name)
                    start = time.perf_counter_ns()
                    if tool in ('Keka', 'BetterZip'):
                        external(cfg, tool, create, root, work, archive, tar, suffix)
                        result = work
                    else:
                        exe = cfg.before if tool == 'before' else BIN
                        run([exe, action, src if create else archive,
                             archive if create else result, 'plain', '0'], root)
                    ms = (time.perf_counter_ns() - start) / 1e6
                    if create:
                        # Independent decoding and verification are outside the timer.
                        result = work / 'check'
                        result.mkdir()
                        decoded = result / raw.name
                        run([codec, '-dc', archive], work, decoded)
                        if tar:
                            run(['bsdtar', '-xf', decoded], result)
                    if verify(result / src.name) != expected:
                        raise ValueError((case, fmt, action, tool, n))
                    print(json.dumps(dict(case=case, format=fmt, action=action, tool=tool,
                                          round=n, ms=ms, bytes=archive.stat().st_size,
                                          sha256=digest(archive))), flush=True)
    if digest(common) != reference:
        raise ValueError('Reference archive changed')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('before', type=Path)
    parser.add_argument('scratch', type=Path)
    parser.add_argument('--keka', type=Path, default=Path('/Applications/Keka.app/Contents/MacOS/Keka'))
    parser.add_argument('--betterzip', type=Path, default=Path('/Applications/BetterZip.app'))
    tools = ['before', 'candidate', 'Keka', 'BetterZip']
    parser.add_argument('--tools', choices=tools, nargs='+', default=tools)
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--cases', nargs='+', default=['mixed', 'text', 'random'],
                        choices=['mixed', 'text', 'random'])
    default = ['gz', 'tar.gz', 'zst', 'tar.zst']
    parser.add_argument('--formats', nargs='+', default=default,
                        choices=default + ['xz', 'tar.xz', 'bz2', 'tar.bz2'])
    args = parser.parse_args()
    args.before = args.before.resolve()
    args.keka = args.keka.resolve()
    args.betterzip = args.betterzip.resolve()
    for sample in args.cases:
        for kind in args.formats:
            with tempfile.TemporaryDirectory(dir=args.scratch.resolve()) as directory:
                measure(args, Path(directory), sample, kind)
