"""Measure Balanced 7z size against Keka and extraction against BetterZip's 7za.

Run on macOS with the old meres executable and a scratch directory inside
Keka's writable container. Keka and BetterZip need not be open.
"""
import argparse
import json
import shutil
import tempfile
from pathlib import Path

from benchmark import MIB, digest, manifest
from compare_formats import generate, operation, run


def prepare(root, case):
    data = root / 'Data'
    if case != 'distinct':
        generate(data, case)
    else:
        data.mkdir()
        for i in range(8):
            records = ''.join(f'{n},site-{n%79},{(n*1297)%65537},{n%293},logged\n'
                              for n in range(30000*i, 30000*(i+1)))
            (data / f'log-{i}.csv').write_bytes(records.encode()[:MIB//2])
    return manifest(data)


def measure(cfg, root, case):
    expected = prepare(root, case)
    common = root / 'Data.7z'
    for action, rounds, tools in [
        ('create', 3, ['before', 'candidate', 'Keka']),
        ('extract', 12, ['before', 'candidate', 'helper']),
    ]:
        for index in range(rounds + 1):
            shift = index % len(tools)
            for tool in tools[shift:] + tools[:shift]:
                with tempfile.TemporaryDirectory(dir=root) as tmp:
                    work = Path(tmp)
                    ms, size, out = operation(tool, action, '7z', root, work, cfg)
                    if manifest(out / 'Data') != expected:
                        raise ValueError((case, tool, action, index))
                    if action == 'create':
                        archive = work / 'Data.7z'
                        if tool == 'Keka' and index == 0:
                            shutil.copyfile(archive, common)
                        if tool == 'candidate':
                            # Force a second independent read outside the timer.
                            target = work / 'verified'
                            run([cfg.betterzip / 'Contents/Helpers/7za', 'x', archive,
                                 '-o' + str(target)], root)
                            if manifest(target / 'Data') != expected:
                                raise ValueError((case, '7za', index))
                    print(json.dumps(dict(case=case, format='7z', tool=tool,
                                          action=action, round=index, ms=ms, bytes=size,
                                          sha256=digest(common if action == 'extract' else archive))),
                          flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('before', type=Path)
    parser.add_argument('scratch', type=Path)
    parser.add_argument('--keka', type=Path, default=Path('/Applications/Keka.app/Contents/MacOS/Keka'))
    parser.add_argument('--betterzip', type=Path, default=Path('/Applications/BetterZip.app'))
    args = parser.parse_args()
    args.before = args.before.resolve()
    args.keka = args.keka.resolve()
    args.betterzip = args.betterzip.resolve()
    for sample in ['mixed', 'text', 'random', 'distinct']:
        with tempfile.TemporaryDirectory(dir=args.scratch.resolve()) as directory:
            measure(args, Path(directory), sample)
