"""Interleaved 7z/RAR/TAR measurements. Launch BetterZip before running.
Use a scratch directory writable by Keka, e.g. its own container's Data/tmp.
The old engine must have the same meres CLI as the current one.
"""
import argparse
import hashlib
import json
import shutil
import subprocess
import tempfile
import time
from pathlib import Path
from benchmark import BIN, MIB, manifest


def generate(data, case):
    data.mkdir()
    records = ''.join(f'{i},sensor-{i%173},site-{i%51},{i%738},{i*389%16561},logged\n'
                      for i in range(65000)).encode()[:MIB]
    for i in range(16):
        random = hashlib.shake_256(f'formats-{i}'.encode()).digest(MIB)
        payload = records if case == 'text' or (case == 'mixed' and i % 2 == 0) else random
        (data / f'part-{i:02}.bin').write_bytes(payload)


def run(cmd, cwd):
    start = time.perf_counter_ns()
    subprocess.run(cmd, check=True, cwd=cwd, stdout=subprocess.DEVNULL)
    return (time.perf_counter_ns() - start) / 1e6


def operation(tool, action, fmt, root, work, cfg):
    create = action == 'create'
    archive = (work if create else root) / f'Data.{fmt}'
    data = root / 'Data'
    out = work / 'out'
    if tool == 'Keka':
        cmd = [cfg.keka, '--ignore-file-access', '--cli']
        if not create:
            out.mkdir()
        if fmt == '7z':
            cmd += (['7zz', 'a', '-t7z', '-mx=5', archive, data] if create
                    else ['7zz', 'x', archive, '-o' + str(out)])
        elif fmt == 'rar':
            cmd += ['unrar', 'x', archive, str(out) + '/']
        else:
            cmd += (['tar', '--no-mac-metadata', '-cf', archive, '-C', root, 'Data'] if create
                    else ['tar', '-xf', archive, '-C', out])
    elif tool == 'helper':
        # Optional control without AppleScript and application-side processing.
        helper = cfg.betterzip / 'Contents' / 'Helpers'
        if fmt == '7z':
            cmd = ([helper / '7za', 'a', '-t7z', '-ms=off', '-snl', archive, 'Data'] if create
                   else [helper / '7za', 'x', archive, '-o' + str(out)])
        elif fmt == 'tar':
            if not create:
                out.mkdir()
            cmd = ([helper / 'gnutar', '-cf', archive, 'Data'] if create
                   else [helper / 'gnutar', '-xf', archive, '-C', out])
        else:
            raise ValueError('The helper control supports 7z and tar only.')
    elif tool == 'BetterZip':
        dest = work if create else out
        if not create:
            out.mkdir()
        script = ('on run argv\ntell application "BetterZip" to ' +
                  ('archive' if create else 'unarchive') +
                  ' {POSIX file (item 1 of argv)} with options {destination:POSIX file (item 2 of argv)' +
                  (', remove Mac stuff:true, format:' + ('sevenzip, compression level:normal' if fmt == '7z' else 'tar') if create else '') +
                  '}\nend run')
        cmd = ['osascript', '-e', script, data if create else archive, dest]
    else:
        cmd = [cfg.before if tool == 'before' else BIN, action,
               data if create else archive, archive if create else out, 'plain', '0']
    ms = run(cmd, root)
    if create:
        if fmt == 'rar':
            out.mkdir()
            run([cfg.keka, '--ignore-file-access', '--cli', 'unrar', 'x', archive, str(out) + '/'], root)
        else:
            run(['7zz', 'x', archive, '-o' + str(out)], root)
    return ms, archive.stat().st_size, out


def measure(cfg, root, case, fmt):
    data = root / 'Data'
    generate(data, case)
    expected = manifest(data)
    common = root / f'Data.{fmt}'
    if fmt == 'rar':
        run([cfg.before, 'create', data, common, 'plain', '0'], root)
    elif fmt == '7z':
        run(['7zz', 'a', '-t7z', '-mx=5', common, 'Data'], root)
    else:
        run(['7zz', 'a', '-ttar', common, 'Data'], root)
    for action in cfg.actions:
        tools = [t for t in cfg.tools if not (fmt == 'rar' and action == 'create'
                                               and t in ('Keka', 'BetterZip'))]
        for n in range(cfg.rounds + 1):
            if not tools:
                break
            k = n % len(tools)
            for tool in tools[k:] + tools[:k]:
                with tempfile.TemporaryDirectory(dir=root) as tmp:
                    if tool == 'BetterZip':
                        # GNU tar in BetterZip cannot reliably read another app's container.
                        # Copy the identical input outside the measured interval.
                        with tempfile.TemporaryDirectory() as external:
                            stage = Path(external)
                            if action == 'create':
                                shutil.copytree(data, stage / 'Data')
                            else:
                                shutil.copyfile(common, stage / common.name)
                            target = stage / 'result'
                            target.mkdir()
                            ms, size, out = operation(tool, action, fmt, stage, target, cfg)
                            actual = manifest(out / 'Data')
                    else:
                        ms, size, out = operation(tool, action, fmt, root, Path(tmp), cfg)
                        actual = manifest(out / 'Data')
                    if expected != actual:
                        raise ValueError((case, fmt, tool, action, set(expected)^set(actual)))
                    print(json.dumps(dict(case=case, format=fmt, action=action, tool=tool,
                                          round=n, ms=ms, bytes=size)), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('before', type=Path)
    parser.add_argument('scratch', type=Path)
    parser.add_argument('--keka', type=Path, default=Path('/Applications/Keka.app/Contents/MacOS/Keka'))
    parser.add_argument('--betterzip', type=Path, default=Path('/Applications/BetterZip.app'))
    parser.add_argument('--tools', nargs='+', default=['before', 'candidate', 'Keka', 'BetterZip'],
                        choices=['before', 'candidate', 'Keka', 'BetterZip', 'helper'])
    parser.add_argument('--actions', nargs='+', choices=['extract', 'create'], default=['extract','create'])
    parser.add_argument('--rounds', type=int, default=4)
    parser.add_argument('--formats', nargs='+', choices=['7z', 'rar', 'tar'], default=['7z','rar','tar'])
    parser.add_argument('--cases', nargs='+', choices=['mixed','text','random'], default=['mixed','text','random'])
    args = parser.parse_args()
    args.betterzip = args.betterzip.resolve()
    args.before = args.before.resolve()
    args.keka = args.keka.resolve()
    for sample in args.cases:
        for kind in args.formats:
            with tempfile.TemporaryDirectory(dir=args.scratch.resolve()) as directory:
                measure(args, Path(directory), sample, kind)
