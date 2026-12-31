"""Measure unchanged and candidate ZIP/RAR engines on the same Data folder.

Run on macOS with scripts/env.sh sourced. Both reference engines are built
from the same pre-change sources; the Strong reference also needs the
'strong' command in the measurement example. No external tools ship in RZip.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

from benchmark import BIN, ROOT, digest, manifest
from compare_adaptive import generate, timed
from mac_zip import generate as zip_input

SHARED = ('mixed', 'text', 'random', 'distinct', 'backups', 'packages', 'source',
          'ascii', 'sensor', 'rgb', 'noisy-rgb')
CASES = {
    ('zip', 'create'): SHARED + ('small', 'zipmix'),
    ('rar', 'create'): SHARED,
    ('zip', 'strong'): ('distinct', 'text', 'small', 'sensor'),
    ('rar', 'strong'): ('backups', 'packages', 'text'),
}


def verify(expected, folder):
    if sorted(p.name for p in folder.iterdir()) != ['Data'] or manifest(folder / 'Data') != expected:
        raise ValueError(f'Content mismatch in {folder}')


def measure(cfg, fmt, action, case, root):
    data = root / 'Data'
    if case in ('small', 'zipmix'):
        zip_input(data, 'small' if case == 'small' else 'mixed')
        expected = manifest(data)
    else:
        expected = generate(root, case)
    manifest_hash = hashlib.sha256(json.dumps(expected, sort_keys=True).encode()).hexdigest()
    before = cfg.before if action == 'create' else cfg.strong_before
    tools = [('before', before.resolve()), ('candidate', cfg.candidate.resolve())]
    ids = {name: digest(binary) for name, binary in tools}
    for index in range(cfg.rounds + 1):
        for name, binary in (tools if index % 2 == 0 else tools[::-1]):
            with tempfile.TemporaryDirectory(dir=root) as tmp:
                work = Path(tmp)
                archive = work / ('Data.' + fmt)
                out = work / 'output'
                enc, enc_mem = timed([binary, action, data, archive, 'plain', '0'], work)
                dec, dec_mem = timed([binary, 'extract', archive, out, 'plain', '0'], work)
                verify(expected, out)
                # Independent readers, plus backward compatibility with the
                # preceding engine. Exclude all three reads from both timers.
                checks = [[cfg.seven.resolve(), 'x', archive, '-o' + str(work / 'seven')],
                          [cfg.before.resolve(), 'extract', archive, work / 'old', 'plain', '0']]
                apple = work / 'apple'
                if fmt == 'zip':
                    checks.append(['ditto', '-x', '-k', archive, apple])
                else:
                    apple.mkdir()
                    checks.append(['bsdtar', '-xf', archive, '-C', apple])
                for cmd, folder in zip(checks, [work / 'seven', work / 'old', apple]):
                    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, cwd=work)
                    verify(expected, folder)
                print(json.dumps(dict(format=fmt, level='balanced' if action == 'create' else 'strong',
                                      case=case, tool=name, round=index, binary=ids[name],
                                      input_sha256=manifest_hash,
                                      input_bytes=sum(n for n, _ in expected.values()),
                                      bytes=archive.stat().st_size, sha256=digest(archive),
                                      create_ms=enc, extract_ms=dec, create_rss=enc_mem,
                                      extract_rss=dec_mem)), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('before', type=Path)
    parser.add_argument('strong_before', type=Path)
    parser.add_argument('--candidate', default=BIN, type=Path)
    parser.add_argument('--seven', default=ROOT / '.tools/rar/ref7z/7zz', type=Path)
    parser.add_argument('--rounds', default=4, type=int)
    parser.add_argument('--small-only', action='store_true',
                        help='Repeat the small-file ZIP control for both levels')
    args = parser.parse_args()
    for (kind, mode), samples in CASES.items():
        for sample in samples:
            if args.small_only and sample != 'small':
                continue
            with tempfile.TemporaryDirectory() as directory:
                measure(args, kind, mode, sample, Path(directory).resolve())
