"""Reproduce the benchmark inputs and exercise macOS write denial and ZIP cancellation."""
import hashlib
import json
from pathlib import Path
import statistics
import subprocess
import tempfile

from benchmark import BIN, ROOT, CASES, manifest, make_data, digest


def verify():
    report = json.loads((ROOT / "reports/perf.json").read_text())
    if report["metadata"]["binary_sha256"] != digest(BIN):
        raise RuntimeError("Eltér a mérőprogram a jelentésben szereplőtől.")
    with tempfile.TemporaryDirectory() as work:
        base = Path(work)
        for key in CASES:
            a = make_data(base / "A" / key, key)
            b = make_data(base / "B" / key, key)
            expected = manifest(a.parent)
            check = hashlib.sha256(json.dumps(expected, sort_keys=True).encode()).hexdigest()
            if manifest(b.parent) != expected or check != report["fixtures"][key]["sha256"]:
                raise RuntimeError("A generált adatok eltérnek a mérési mintától.")
            print(f"{key}  2/2  SHA-256  {check}")
        folder = base / "mixed"
        data = base / "A/mixed/Adatok"
        folder.mkdir()
        archive = base / "valid.zip"
        subprocess.run([BIN, "create", data, archive, "plain", "0"], check=True)
        before = manifest(base)
        folder.chmod(0o500)
        try:
            for task, source, out in (("create", data, "test.zip"), ("extract", archive, "result")):
                p = subprocess.run([BIN, task, source, folder / out, "plain", "0"],
                                   capture_output=True, text=True)
                if p.returncode == 0 or "os error 13" not in p.stderr or manifest(base) != before:
                    raise RuntimeError(f"Váratlan eredmény. {p.stderr}")
                print(f"{task}  EACCES  az eredeti fájlok érintetlenek, a célmappa üres")
        finally:
            folder.chmod(0o700)
        # Repeated input keeps the compressing worker alive long enough to cancel.
        payload = base / "A/text/Adatok/projekt.csv"
        ms = []
        for _ in range(3):
            run = subprocess.run([BIN, "cancel", payload, folder / "stop.zip", "plain", "0"],
                                 check=True, text=True, capture_output=True)
            if list(folder.iterdir()):
                raise RuntimeError("A megszakított ZIP-ből részfájl maradt.")
            ms.append(float(run.stdout))
        print(f"ZIP  16 MiB CSV  megszakítás (ms)  {ms}  medián {statistics.median(ms):.2f}")
        if manifest(base) != before:
            raise RuntimeError("A megszakítás megváltoztatta a mintaadatokat.")
        print("A megszakítási próbák után a minták változatlanok, a cél üres.")


if __name__ == "__main__":
    verify()
