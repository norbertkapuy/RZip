#!/usr/bin/env python3
"""macOS benchmark for RZip. Example from the project root:

    source scripts/env.sh
    python3 scripts/benchmark.py --extended

Uses only generated data. The optional smoke test --check-control needs only 7zz.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import re
import statistics
import subprocess
import tempfile
import time
import unicodedata
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRATCH = ROOT / ".tools" / "bench"
BIN = ROOT / "target" / "release" / "examples" / "meres"
CONTROL = Path("/opt/homebrew/bin/7zz")
MIB = 1024**2
CASES = {"tiny": "Sok kis fájl", "text": "Szöveg", "mixed": "Vegyes", "noise": "Véletlenszerű"}
PARAMS = {
    "zip": ["-tzip", "-mm=Deflate", "-mx=6"],
    "7z": ["-t7z", "-mx5", "-m0=LZMA2:d=8m:fb=32:mf=bt4:c=8m", "-ms=256m", "-mf=off"],
}
TOOLS = ("RZip", "7-Zip")
# Additional controls for the inputs where a single 7zz command can approximate
# the current adaptive profile. The mixed sample contains both COPY and LZMA2.
MATCHED = {
    "tiny": ["-t7z", "-mx4", "-m0=LZMA2:d=4m:fb=32:mf=bt4:c=4m:a=1", "-ms=256m", "-mf=off"],
    "text": ["-t7z", "-mx3", "-m0=LZMA2:d=4m:fb=273:mf=hc4:c=16m:a=0", "-ms=256m", "-mf=off"],
    "noise": ["-t7z", "-mx0"],
}
DEMO = b"synthetic-test-only-3zip"


def digest(path):
    checksum = hashlib.sha256()
    with path.open("rb") as f:
        for buf in iter(lambda: f.read(MIB), b""):
            checksum.update(buf)
    return checksum.hexdigest()


def manifest(root):
    files = {}
    for p in root.rglob("*"):
        if p.is_symlink():
            raise ValueError(f"Váratlan hivatkozás: {p.name}")
        name = unicodedata.normalize("NFC", p.relative_to(root).as_posix())
        if name in files:
            raise ValueError(f"Névütközés: {name}")
        files[name] = (p.stat().st_size, digest(p)) if p.is_file() else (0, "dir")
    return files


def make_data(parent, case):
    data = parent / "Adatok"
    data.mkdir(parents=True)
    records = "".join(
        f"{i:05d},Érzékelő-{i % 173:03d},Adattár-{i % 51:02d},{i % 738},{i * 389 % 16561},Rögzítve\n"
        for i in range(24_000)
    ).encode()[:MIB]

    def noise(i, n):
        return hashlib.shake_256(f"3Zip/bench/v1/{i}".encode()).digest(n)

    if case == "tiny":
        for i in range(512):
            directory = data / f"mappa-{i // 32:02d}"
            directory.mkdir(exist_ok=True)
            index = 1024 * i
            (directory / f"lista-{i:03d}.txt").write_bytes(records[index : index + 16384])
    elif case == "text":
        (data / "projekt.csv").write_bytes(records * 16)
    elif case == "mixed":
        for i in range(12):
            n = (i % 3) * MIB // 2
            (data / f"mentés-{i:02d}.bin").write_bytes(records[n:] + noise(i, n))
    elif case == "noise":
        (data / "adat.bin").write_bytes(noise(13, 8 * MIB))
    return data


def run(cmd, cwd=ROOT, **kwargs):
    return (
        subprocess.run(
            cmd,
            check=True,
            cwd=cwd,
            capture_output=True,
            timeout=300,
            **kwargs,
        )
        .stdout.decode()
        .strip()
    )


def measure(command, cwd, threads, protected=False):
    # time(1) truncates the wall clock to centiseconds. Use perf_counter_ns for
    # elapsed time and Darwin's per-child maximum resident set size in bytes.
    env = dict(
        os.environ,
        THREEZIP_THREADS=str(threads),
        RAYON_NUM_THREADS=str(threads),
        LC_ALL="C",
        TZ="UTC",
    )
    start = time.perf_counter_ns()
    proc = subprocess.run(
        ["/usr/bin/time", "-lp", *command],
        check=False,
        cwd=cwd,
        env=env,
        input=DEMO if protected else b"",
        capture_output=True,
        timeout=240,
    )
    nanos = time.perf_counter_ns() - start
    stderr = proc.stderr.decode(errors="replace")
    if proc.returncode:
        raise RuntimeError(
            f"{Path(command[0]).name} {command[1]} ({proc.returncode})\n{stderr[:900]}"
        )
    rss = re.search(r"^\s*(\d+)\s+maximum resident set size", stderr, re.MULTILINE)
    if not rss:
        raise RuntimeError("Hiányzik a macOS /usr/bin/time -lp memóriaadata.")
    cpu = {k: float(v) for k, v in re.findall(r"^(user|sys) +([.0-9]+)", stderr, re.MULTILINE)}
    return {
        "ns": nanos,
        "rss_bytes": int(rss[1]),
        "user_s": cpu["user"],
        "sys_s": cpu["sys"],
    }, proc.stdout.decode().strip()


def measure_pair(
    data,
    expected,
    base,
    fmt,
    threads,
    repetition,
    tools,
    *,
    protected=False,
    volume=0,
    variant="main",
):
    """Measure create once per writer, extract the very same archive by each reader."""
    source_bytes = sum(length for length, _ in expected.values())
    results = []
    order = tools if repetition % 2 == 0 else tools[::-1]
    secret = "protected" if protected else "plain"
    ctrl = [f"-mmt{threads}", "-bd", "-y", "-bso0", "-bsp0"]
    for writer in order:
        with tempfile.TemporaryDirectory(dir=base) as tmp:
            work = Path(tmp)
            outdir = work / "archives"
            outdir.mkdir()
            archive = outdir / f"mentes.{fmt}"
            if writer == "RZip":
                cmd = [BIN, "create", data, archive, secret, str(volume)]
            else:
                params = MATCHED[data.parent.name] if variant == "matched" else PARAMS[fmt]
                cmd = [CONTROL, "a", *params, *ctrl, archive, data.name]
            created, _ = measure(cmd, data.parent, threads, protected)
            parts = list(outdir.iterdir())
            if not parts or any(not part.is_file() for part in parts):
                raise ValueError("Érvénytelen archívumkimenet.")
            sizes = [part.stat().st_size for part in parts]
            if volume:
                if max(sizes) > volume or len(parts) < 2:
                    raise ValueError("A kötethatár vagy a kötetek száma hibás.")
                if fmt == "7z":
                    archive = archive.with_suffix(".7z.001")
            item = {
                "case": data.parent.name,
                "format": fmt,
                "variant": variant,
                "writer": writer,
                "run": repetition + 1,
                "threads": threads,
                "protected": protected,
                "volume_bytes": volume,
                "input_bytes": source_bytes,
                "output_bytes": sum(sizes),
                "parts": len(parts),
            }
            results.append(dict(item, stage="create", tool=writer, **created))
            for reader in order:
                dest = work / f"kibontas-{reader}"
                if reader == "RZip":
                    cmd = [BIN, "extract", archive, dest, secret, "0"]
                else:
                    cmd = [CONTROL, "x", *ctrl, f"-o{dest}", archive]
                extracted, _ = measure(cmd, work, threads, protected)
                actual = manifest(dest)
                if expected != actual:
                    mismatch = sorted(
                        n for n in set(expected) | set(actual) if expected.get(n) != actual.get(n)
                    )
                    raise ValueError(f"{fmt} {writer} → {reader} tartalmi eltérés: {mismatch[:4]}")
                results.append(dict(item, stage="extract", tool=reader, **extracted))
    return results


def cancellation(data, base, threads):
    with tempfile.TemporaryDirectory(dir=base) as directory:
        out = Path(directory) / "stop.7z"
        _, milliseconds = measure([BIN, "cancel", data, out, "plain", "0"], base, threads)
        if list(Path(directory).iterdir()):
            raise ValueError("A megszakítás után munkafájl maradt.")
        return float(milliseconds)


def metadata(threads, repeats):
    src = hashlib.sha256()
    files = [ROOT / "Cargo.toml", ROOT / "Cargo.lock", ROOT / "crates/engine/examples/meres.rs"]
    for crate in (ROOT / "crates").iterdir():
        if crate.is_dir() and crate.name != "desktop":
            files += [crate / "Cargo.toml", *(crate / "src").rglob("*.rs")]
    for path in sorted(files):
        src.update(str(path.relative_to(ROOT)).encode())
        src.update(bytes.fromhex(digest(path)))
    return {
        "date": datetime.now(timezone.utc).isoformat(),
        "system": run(["sw_vers", "-productVersion"]),
        "architecture": platform.machine(),
        "chip": run(["sysctl", "-n", "machdep.cpu.brand_string"]),
        "cpu_count": os.cpu_count(),
        "memory": int(run(["sysctl", "-n", "hw.memsize"])),
        "threads": threads,
        "repeats": repeats,
        "archive_options": PARAMS,
        "matched_controls": MATCHED,
        "compiler": run(["rustc", "-V"]),
        "control": run([CONTROL, "-h"]).splitlines()[0].split(" : ")[0],
        "engine_source_sha256": src.hexdigest(),
        "control_sha256": digest(CONTROL),
        "binary_sha256": digest(BIN),
        "driver_sha256": digest(Path(__file__)),
        "lock_sha256": digest(ROOT / "Cargo.lock"),
    }


def summarize(rows, n):
    groups = {}
    for row in rows:
        key = tuple(
            row[k] for k in ("format", "case", "stage", "tool", "writer", "variant", "threads")
        )
        groups.setdefault(key, []).append(row)
    summary = {}
    for key, group in groups.items():
        if len(group) != n:
            raise ValueError(f"Hiányzó ismétlés: {key}")
        duration = statistics.median(v["ns"] for v in group) / 1e9
        cpu_s = statistics.median(v["user_s"] + v["sys_s"] for v in group)
        summary[key] = {
            "cpu_s": cpu_s,
            "seconds": duration,
            "mibps": group[0]["input_bytes"] / MIB / duration,
            "rss": statistics.median(v["rss_bytes"] for v in group) / MIB,
            "output": statistics.median(v["output_bytes"] for v in group),
        }
    return summary


def markdown(meta, fixtures, raw, extra, cancelled, baseline=None):
    n, threads = meta["repeats"], meta["threads"]
    s = summarize(raw, n)
    lines = [
        "# RZip és 7-Zip a helyi Macen",
        "",
        (
            f"{meta['chip']}, {meta['cpu_count']} processzormag, {meta['memory'] / 2**30:.0f} GiB memória, "
            f"macOS {meta['system']}, {meta['architecture']}. A mérés kezdete UTC szerint {meta['date'][:19]}."
        ),
        "",
        (
            f"Az RZip optimalizált Rust-motorja és a {meta['control']} parancssori program szerepel az összevetésben. "
            f"Az alapmérésben {threads} feldolgozószál a beállított keret mindkét programnál. A tényleges párhuzamosság adatonként és eljárásonként változhat."
        ),
        "",
        "## Eredmények a 7-Ziphez viszonyítva",
        "",
        "A negatív érték rövidebb időt vagy kisebb kimenetet jelöl. Az eltérések ezekre a mesterséges mintákra és a megadott beállításokra érvényesek.",
        "",
        "| Formátum | Minta | Írási idő | Archívumméret | Olvasási idő |",
        "|---|---|---:|---:|---:|",
    ]
    for fmt in PARAMS:
        for case in fixtures:
            a, b = [s[fmt, case, "create", t, t, "main", threads] for t in TOOLS]
            x, y = [s[fmt, case, "extract", t, "7-Zip", "main", threads] for t in TOOLS]
            lines.append(
                f"| {fmt} | {CASES[case]} | {a['seconds'] / b['seconds'] - 1:+.1%} | "
                f"{a['output'] / b['output'] - 1:+.3%} | {x['seconds'] / y['seconds'] - 1:+.1%} |"
            )
    if extra:
        lines += [
            "",
            "## További 7z-beállítások külön próbája",
            "",
            "A 7-Zip korábbi összehasonlító beállításait megtartottuk. A szöveges mintákon a két kódoló eltérő keresési módot használhat. Mindkét író a véletlenszerű fájlt tömörítés nélkül tárolja. A vegyes mappára az RZip fájlonként dönt a tárolásról, ezért egységes 7-Zip-kapcsolóval ez az eset nem feleltethető meg.",
            "",
            "| Minta | RZip (s) | 7-Zip (s) | RZip (bájt) | 7-Zip (bájt) |",
            "|---|---:|---:|---:|---:|",
        ]
        for case in MATCHED:
            a = s["7z", case, "create", "RZip", "RZip", "main", threads]
            b = s["7z", case, "create", "7-Zip", "7-Zip", "matched", threads]
            lines.append(
                f"| {CASES[case]} | {a['seconds']:.4f} | {b['seconds']:.4f} | {a['output']:.0f} | {b['output']:.0f} |"
            )
        lines += [
            "",
            *(
                f"- {CASES[case]} — `{' '.join(params)} -mmt{threads}`"
                for case, params in MATCHED.items()
            ),
        ]
    if baseline:
        before = json.loads(baseline.read_text(encoding="utf-8"))
        if before["fixtures"] != fixtures or before["metadata"]["threads"] != threads:
            raise ValueError("Az előzetes méréssel eltérő minta vagy szálkorlát nem vethető össze.")
        # The historical reference predates the rename to RZip.
        for row in before["rows"]:
            for field in ("writer", "tool"):
                if row[field] == "3Zip":
                    row[field] = "RZip"
        prev = summarize(before["rows"], before["metadata"]["repeats"])
        lines += [
            "",
            "## A 7z-írás hangolásának hatása",
            "",
            (
                f"Kiindulás a `{baseline.name}` mérés 5-ös LZMA2 fokozattal és 8 MiB-os szótárral. "
                "A kezdeti mérés első, apró fájlos próbái alatt egy másik ellenőrzés is futott, így az eltérés tájékoztató jellegű."
            ),
            "",
            "| Minta | Korábban (s) | Most (s) | Korábban (bájt) | Most (bájt) |",
            "|---|---:|---:|---:|---:|",
        ]
        for case in fixtures:
            key = ("7z", case, "create", "RZip", "RZip", "main", threads)
            a, b = prev[key], s[key]
            lines.append(
                f"| {CASES[case]} | {a['seconds']:.4f} | {b['seconds']:.4f} | {a['output']:.0f} | {b['output']:.0f} |"
            )
    lines += ["", "## Minták", "", "| Tartalom | Fájlok | Bemenet (MiB) |", "|---|---:|---:|"]
    for case, f in fixtures.items():
        lines.append(f"| {CASES[case]} | {f['files']} | {f['bytes'] / MIB:.2f} |")
    lines += [
        "",
        (
            "A véletlenszerű állomány nehezen tömöríthető bemenetet modellez. "
            "A mérés azonos meghajtón, generált mintákkal, a rendszer gyorsítótárának ürítése nélkül futott. A lemezes gyorsítótár, a rendszerterhelés és az indulási idő különösen a rövid próbák eredményét befolyásolja."
        ),
        "",
        "## Mérési mód",
        "",
        (
            f"Az értékek {n} ismétlés mediánjai. Az eltelt idő a folyamatindítást és a lemezműveleteket is tartalmazza. "
            "A SHA-256, méret és relatív útvonal ellenőrzése külön, a mérési időn kívül történik. "
            "A CPU-idő a felhasználói és a rendszeridő összege, századmásodperces felbontással. Az RSS a folyamat csúcsmemóriája a macOS `/usr/bin/time -lp` mérése szerint. "
            "Az átvitel a kitömörített bájtok számából adódik. A grafikus ablak és a fizikai adathordozó tartós írási ideje külön nem szerepel."
        ),
        "",
        (
            "Az RZip Kiegyensúlyozott profilját a következő 7-Zip-beállításokkal vetettük össze. "
            "Az RZip 7z-írója a bemenethez igazítja a kódolást. Ha a fájl három vizsgált részlete sem tömöríthető, "
            "az RZip tömörítés nélkül tárolhatja a fájlt. A véletlenszerű minta eredményében ez az eljárás is szerepet játszik. "
            "A kontroll fix LZMA2-beállítást kapott. Az idő és a kimeneti méret így együtt értékelhető."
        ),
        "",
        *(f"- `{' '.join(params)} -mmt{threads}`" for params in meta["archive_options"].values()),
        "",
        "## Tömörítés",
        "",
        "| Formátum | Minta | Író | Idő (s) | CPU (s) | MiB/s | RSS (MiB) | Kimenet (bájt) |",
        "|---|---|---|---:|---:|---:|---:|---:|",
    ]
    for fmt in PARAMS:
        for case in fixtures:
            for writer in TOOLS:
                a = s[fmt, case, "create", writer, writer, "main", threads]
                lines.append(
                    f"| {fmt} | {CASES[case]} | {writer} | {a['seconds']:.4f} | {a['cpu_s']:.2f} | {a['mibps']:.1f} | {a['rss']:.1f} | {a['output']:.0f} |"
                )
    lines += [
        "",
        "## Kibontás",
        "",
        (
            "A táblázatban mindkét program ugyanazt a 7-Zippel készített archívumot olvasta. "
            "Az RZippel készült archívumok mindkét olvasóval ellenőrzött eredményei is szerepelnek a nyers adatokban."
        ),
        "",
        "| Formátum | Minta | Olvasó | Idő (s) | CPU (s) | MiB/s | RSS (MiB) |",
        "|---|---|---|---:|---:|---:|---:|",
    ]
    for fmt in PARAMS:
        for case in fixtures:
            for reader in TOOLS:
                a = s[fmt, case, "extract", reader, "7-Zip", "main", threads]
                lines.append(
                    f"| {fmt} | {CASES[case]} | {reader} | {a['seconds']:.4f} | {a['cpu_s']:.2f} | {a['mibps']:.1f} | {a['rss']:.1f} |"
                )
    verified = sum(r["stage"] == "extract" for r in raw if r["variant"] == "main")
    lines += [
        "",
        f"Mind a {verified} alapmérési kibontásnál megegyezett az eredeti és a kibontott fájljegyzék, fájlméret és SHA-256 lenyomat.",
    ]
    if extra:
        lines += [
            "",
            "## Kiegészítő RZip-próbák",
            "",
            (
                "A szálvizsgálat a sok kis fájlt ZIP, a vegyes mintát 7z formátumba tömöríti. A jelszó és az 1 MiB-os kötetek hatását a vegyes mintán vizsgáljuk. "
                "Ahol kevesebb a feldolgozható blokk, a magasabb szálkorlát hatása kisebb lehet."
            ),
            "",
            "| Mód | Formátum | Szálkorlát | Írás (s) | Írás RSS (MiB) | Olvasás (s) | Kimenet (bájt) |",
            "|---|---|---:|---:|---:|---:|---:|",
        ]
        names = {
            "main": "Vegyes alap",
            "protected": "Jelszó",
            "volume": "Darabolás",
            "both": "Jelszó és darabolás",
        }
        for fmt, case, name, t in extra:
            a = s[fmt, case, "create", "RZip", "RZip", name, t]
            b = s[fmt, case, "extract", "RZip", "RZip", name, t]
            label = CASES[case] if name in ("main", "threads") else names[name]
            lines.append(
                f"| {label} | {fmt} | {t} | {a['seconds']:.4f} | {a['rss']:.1f} | {b['seconds']:.4f} | {a['output']:.0f} |"
            )
        lines.extend(
            [
                "",
                (
                    f"A megszakítási kérés és a 7z-művelet visszatérése között a vegyes mintán a medián {statistics.median(cancelled):.1f} ms volt. "
                    "A kérés a bemenet felmérése után 15 ms-mal érkezett. A kimeneti könyvtár mindegyik próbánál üres maradt."
                ),
            ]
        )
    lines += [
        "",
        "## Megismétlés",
        "",
        "A projekt gyökeréből, a Rust-környezet betöltése után futtatható.",
        "",
        "```sh",
        "source scripts/env.sh",
        "source scripts/release-env.sh",
        f"python3 scripts/benchmark.py --threads {threads} --repeats {n}"
        + (" --extended" if extra else "")
        + (" --baseline" if baseline else ""),
        "```",
        "",
        f"A mérőprogram SHA-256 lenyomata `{meta['binary_sha256']}`. A JSON-jelentés az egyedi futásokat és a forrásállapot azonosítóit is tartalmazza.",
    ]
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--check-control", action="store_true", help="Smoke-test only 7zz, no report."
    )
    parser.add_argument("--threads", type=int, default=min(8, os.cpu_count() or 1))
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--extended", action="store_true")
    parser.add_argument(
        "--baseline", action="store_true", help="Compare with the included original 7z profile."
    )
    parser.add_argument("--label", default="", help="Optional suffix for a separate report.")
    args = parser.parse_args()
    if args.label == "before" or (args.baseline and args.threads != 8):
        parser.error("The original reference file is reserved and uses eight threads.")
    if not (
        1 <= args.threads <= 16 and args.repeats >= 3 and re.fullmatch(r"[a-z0-9_-]*", args.label)
    ):
        parser.error(
            "Use 1–16 threads, at least 3 repeats and lowercase ASCII/digits/-/_ in the label."
        )
    if platform.system() != "Darwin" or not CONTROL.is_file():
        parser.error("Requires macOS and Homebrew's /opt/homebrew/bin/7zz.")
    SCRATCH.mkdir(exist_ok=True, parents=True)
    if not args.check_control:
        subprocess.run(
            ["cargo", "build", "--release", "--locked", "-p", "engine", "--example", "meres"],
            check=True,
            cwd=ROOT,
        )
        meta = metadata(args.threads, args.repeats)
    rows, fixtures, extra, cancelled = [], {}, [], []
    with tempfile.TemporaryDirectory(dir=SCRATCH) as tmp:
        base = Path(tmp)
        for case in CASES:
            data = make_data(base / case, case)
            expected = manifest(data.parent)
            fixtures[case] = {
                "files": sum(digest != "dir" for _, digest in expected.values()),
                "bytes": sum(size for size, _ in expected.values()),
                "sha256": hashlib.sha256(json.dumps(expected, sort_keys=True).encode()).hexdigest(),
            }
            print(f"{case}: {fixtures[case]}", flush=True)
            for fmt in PARAMS:
                if args.check_control:
                    measure_pair(data, expected, base, fmt, args.threads, 0, ("7-Zip",))
                    continue
                print(f"  {fmt} / {args.threads}", flush=True)
                for r in range(args.repeats):
                    rows.extend(measure_pair(data, expected, base, fmt, args.threads, r, TOOLS))
                if args.extended and fmt == "7z" and case in MATCHED:
                    for r in range(args.repeats):
                        rows.extend(
                            measure_pair(
                                data,
                                expected,
                                base,
                                fmt,
                                args.threads,
                                r,
                                ("7-Zip",),
                                variant="matched",
                            )
                        )
                if args.extended and (case, fmt) in [("mixed", "7z"), ("tiny", "zip")]:
                    for t in sorted({1, 4, 8, 12, 16, args.threads}):
                        extra.append((fmt, case, "main" if t == args.threads else "threads", t))
                        if t != args.threads:
                            for r in range(args.repeats):
                                rows.extend(
                                    measure_pair(
                                        data,
                                        expected,
                                        base,
                                        fmt,
                                        t,
                                        r,
                                        ("RZip",),
                                        variant="threads",
                                    )
                                )
                if args.extended and case == "mixed":
                    if fmt == "zip":
                        extra.append((fmt, case, "main", args.threads))
                    for name, password, limit in [
                        ("protected", True, 0),
                        ("volume", False, MIB),
                        ("both", True, MIB),
                    ]:
                        extra.append((fmt, case, name, args.threads))
                        print(f"  {fmt} / {name}", flush=True)
                        for r in range(args.repeats):
                            rows.extend(
                                measure_pair(
                                    data,
                                    expected,
                                    base,
                                    fmt,
                                    args.threads,
                                    r,
                                    ("RZip",),
                                    protected=password,
                                    volume=limit,
                                    variant=name,
                                )
                            )
                    if fmt == "7z":
                        cancelled = [
                            cancellation(data, base, args.threads) for _ in range(args.repeats)
                        ]
    if args.check_control:
        print("7-Zip kontrollmérések rendben.")
        return
    if digest(BIN) != meta["binary_sha256"]:
        raise RuntimeError("A mérőprogram futás közben megváltozott. A mérést meg kell ismételni.")
    report = ROOT / "reports" / ("perf" + ("-" + args.label if args.label else ""))
    report.parent.mkdir(exist_ok=True)
    report.with_suffix(".json").write_text(
        json.dumps(
            {
                "metadata": meta,
                "fixtures": fixtures,
                "rows": rows,
                "cancel_ms": cancelled,
                "extras": extra,
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
    )
    baseline = ROOT / "reports" / "perf-before.json" if args.baseline else None
    report.with_suffix(".md").write_text(
        markdown(meta, fixtures, rows, extra, cancelled, baseline), encoding="utf-8"
    )
    print(report.with_suffix(".md"))


if __name__ == "__main__":
    main()
