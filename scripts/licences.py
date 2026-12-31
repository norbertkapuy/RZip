#!/usr/bin/env python3
"""Regenerate the offline licence inventory from a successful desktop release build.

Run from the root after 'source scripts/env.sh'. --artifacts accepts stdout
from 'cargo build --release --locked -p desktop --bin desktop
--message-format=json-render-diagnostics'. The default requests that same
build offline, allowing Cargo to reuse cached artifacts.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / "docs"
TARGET = "aarch64-apple-darwin"
# Package archives missing workspace-level notices. These files were fetched
# at the precise commits named by the crates' .cargo_vcs_info.json.
UPSTREAM = {
    "blake2s_simd": ("blake2_simd-LICENSE.txt", "LICENSE",
                     {"47714dc3c424e82213d7f2eb4a833e3843017be5"}),
    "objc2": ("objc2-LICENSE.md", "LICENSE.md",
              {"d7d2fa23ceaa5e6096c923b081040e5d81b3b9df",
               "7b1abfd750a2cacaea71d6a56ecfb83cb7de560b",
               "8d214f5477365ffcbcbb7de058c86ed9a518efb7"}),
}
NATIVE = {
    "bzip2-sys", "libz-sys", "libz-ng-sys", "zstd-sys", "lzma-sys",
    "liblzma-sys", "libarchive", "libarchive-sys", "miniz-sys", "minizip-sys",
    "unrar", "unrar_sys", "unrar-sys", "lz4-sys", "cloudflare-zlib-sys",
}
CODECS = {
    "rar-rs", "hivepack", "ms-cabinet", "ms-compress", "sevenz-rust2", "sevenz-turbo", "lzma-turbo", "crc-turbo",
    "bzip2", "bzip2-turbo", "libbz2-rs-sys", "zip", "sirocco", "zflate", "zlib-rs", "flate2", "miniz_oxide",
    "deflate64", "tar", "zstandard", "lzma-rust2", "ppmd-rust", "lz4_flex",
}
NOTICE = re.compile(r"(?:licen[cs]e|copying|notice|copyright|third_party_licenses)(?:$|[._-])", re.I)


def command(*args: str) -> str:
    return subprocess.check_output(args, cwd=ROOT, text=True)


def receipt(path):
    raw = path.read_text() if path else command(
        "cargo", "build", "--release", "--frozen", "-p", "desktop",
        "--bin", "desktop", "--message-format=json-render-diagnostics")
    events = [json.loads(line) for line in raw.splitlines() if line.strip()]
    if not events or events[-1].get("reason") != "build-finished" or not events[-1].get("success"):
        raise SystemExit("Hiányzik a sikeres fordítás záróbejegyzése.")
    features = defaultdict(set)
    binary = None
    linked = set()
    for event in events:
        if event["reason"] == "build-script-executed":
            linked.update(event.get("linked_libs", []))
        if event["reason"] != "compiler-artifact":
            continue
        if event["profile"]["test"]:
            raise SystemExit("A tesztfordítás nem használható kiadási jegyzékként.")
        features[event["package_id"]].update(event["features"])
        if event["target"]["name"] == "desktop" and event.get("executable"):
            if event["profile"]["debug_assertions"] or event["profile"]["opt_level"] == "0":
                raise SystemExit("A desktop fordítási profilja nem optimalizált.")
            binary = Path(event["executable"])
    if binary is None or binary.parent.name != "release" or not binary.is_file():
        raise SystemExit("Hiányzik a desktop release bináris.")
    command("lipo", str(binary), "-verify_arch", "arm64")
    for line in command("otool", "-L", str(binary)).splitlines()[1:]:
        linked.add(line.strip().split(" (compatibility")[0])
    return features, sorted(linked)


def tree(edges):
    text = command("cargo", "tree", "--frozen", "-p", "desktop", "--target",
                   TARGET, "--edges", edges, "--prefix", "none", "-f", "{p}")
    return set(re.findall(r"^([\w-]+) v(\S+)", text, re.M))


def inventory(path):
    features, links = receipt(path)
    meta = json.loads(command("cargo", "metadata", "--format-version", "1",
                              "--filter-platform", TARGET, "--frozen"))
    packages = [p for p in meta["packages"] if p["id"] in features]
    resolved = {(p["name"], p["version"]) for p in packages}
    if set(features) != {p["id"] for p in packages} or resolved != tree("normal,build"):
        raise SystemExit("A fordítási napló és az aktuális függőségi fa eltér. Újraépítés szükséges.")
    normal = tree("normal,no-proc-macro")
    external = []
    for package in packages:
        if package["id"] in meta["workspace_members"]:
            continue
        local_cab = (package["name"] == "ms-compress" and package["source"] is None
                     and Path(package["manifest_path"]).parent == ROOT / "modified-ms-compress")
        if not local_cab and package["source"] != "registry+https://github.com/rust-lang/crates.io-index":
            raise SystemExit(f"Új forrástípus, ellenőrizd a címet: {package['name']}")
        package["enabled"] = features[package["id"]]
        package["runtime"] = (package["name"], package["version"]) in normal
        external.append(package)
    return sorted(external, key=lambda p: (not p["runtime"], p["name"], p["version"])), links


def notices(package):
    """Select shipped notices, excluding fixtures and uncompiled optional codecs."""
    root = Path(package["manifest_path"]).parent
    name = package["name"]
    paths = {f for f in root.iterdir() if f.is_file() and NOTICE.match(f.name)}
    if package["license_file"]:
        paths.add(root / package["license_file"])
    if name == "crc-turbo":
        # The Zlib notice lives in the source file, separate from the root licences.
        data = (root / "src/combine.rs").read_bytes()
        start = data.index(b"/* crccomb.c")
        end = data.index(b"*/", data.index(b"/*", start + 2)) + 2
        yield "src/combine.rs (crccomb.c notice)", data[start:end]
    if name == "rar-rs":
        paths.update((root / "LICENSES").glob("*.txt"))
    if name == "hivepack":
        for feature in package["enabled"]:
            paths.update((root / "src" / feature).rglob("LICENSE*"))
    if name == "ms-compress":
        paths.update((root / "src").glob("*NOTICE.md"))
        paths.add(root / "src/LICENSE-LGPL-2.1")
        for feature, folder in (("deflate", "zlib"), ("lzma", "lzma")):
            if feature in package["enabled"]:
                paths.update((root / "src" / folder).glob("LICENSE*"))
                paths.update((root / "src" / folder).glob("NOTICE*"))
    for file in sorted(paths):
        relative = file.resolve().relative_to(root.resolve())
        if file.is_file():
            yield str(relative), file.read_bytes()
    if not paths and (name in UPSTREAM or name.startswith("objc2-")):
        filename, origin, allowed = UPSTREAM["objc2" if name.startswith("objc2") else name]
        commit = json.loads((root / ".cargo_vcs_info.json").read_text())["git"]["sha1"]
        if commit not in allowed:
            raise SystemExit(f"Az új verzió eredeti licencét ellenőrizni kell: {name} @ {commit}")
        url = f"{package['repository']}/blob/{commit}/{origin}"
        data = (DOCS / "licences/upstream" / filename).read_bytes()
        expected = {
            "objc2-LICENSE.md": "7f976f7e9cb2d87df7230606feb932c3f21ac0e664045a775b600046ff850c54",
            "blake2_simd-LICENSE.txt": "27e0387973d6b8507cb15f825f6f26e0278d4d5857082c1f56b49a7b39a90183",
        }
        if hashlib.sha256(data).hexdigest() != expected[filename]:
            raise SystemExit(f"A tárolt licenc tartalma megváltozott: {filename}")
        yield url, data


def audit(packages, links):
    names = {p["name"] for p in packages}
    risks = set(names.intersection(NATIVE))
    notes = []
    for package in packages:
        root = Path(package["manifest_path"]).parent
        name = package["name"]
        if name == "hivepack" and "rar" in package["enabled"]:
            risks.add("hivepack/rar")
        for file in root.rglob("*"):
            if file.suffix.lower() not in {".c", ".cpp", ".cxx", ".cc", ".o", ".a", ".dylib", ".so"}:
                continue
            relative = file.relative_to(root)
            if relative.parts[0] in {"test", "tests", "examples", "benches"}:
                notes.append(f"{name}/{relative}")
            else:
                risks.add(f"{name}/{relative}")
    for link in links:
        if re.search(r"^(?:lib)?(?:z|bz2|lzma|zstd|lz4|archive|compression|unrar|rar)(?:[.-]|$)",
                     Path(link.split("=")[-1]).name, re.I):
            risks.add(link)
    if risks:
        raise SystemExit("Kézi ellenőrzést igénylő natív kód vagy tiltott függőség: " + ", ".join(sorted(risks)))
    return sorted(notes)


def render(packages, links):
    outputs = {}
    groups = defaultdict(list)
    rows = {True: [], False: []}
    enabled = []
    for pkg in packages:
        name, version = pkg["name"], pkg["version"]
        items = list(notices(pkg))
        if not items or not pkg["license"]:
            raise SystemExit(f"A licencszöveg vagy a licencmező nem található: {name} {version}")
        for source, data in items:
            groups[data].append(f"{name} {version} — {source}")
            if name in {"rar-rs", "ms-compress", "ms-cabinet", "bzip2-turbo"}:
                outputs["licences/" + name + "/" + source] = data
        code = f"https://docs.rs/crate/{name}/{version}/source/"
        rows[pkg["runtime"]].append(f"| [{name}]({code}) | {version} | `{pkg['license']}` |")
        if name in CODECS:
            active = ", ".join(sorted(pkg["enabled"])) or "–"
            enabled.append(f"| {name} {version} | {active} |")

    texts = bytearray()
    for data, owners in groups.items():
        texts.extend(("\n" + "=" * 76 + "\n" + "\n".join(owners) +
                      "\nSHA-256 " + hashlib.sha256(data).hexdigest() + "\n\n").encode())
        texts.extend(data)
        texts.extend(b"\n")
    outputs["licences/THIRD_PARTY.txt"] = bytes(texts)
    tables = []
    for normal, label in ((True, "Normál függőségek"), (False, "Csak a fordításhoz szükséges csomagok és makrók")):
        tables.extend([f"## {label} ({len(rows[normal])})", "",
                       "| Csomag és forrás | Verzió | A csomag licencmezője |", "| --- | --- | --- |",
                       *rows[normal], ""])
    docs = f"""# RZip – Külső függőségek és licencek

A `desktop` kiadási fordítás {len(packages)} külső csomagverziót használ az `{TARGET}` célplatformon. A jegyzék a tényleges Cargo-fordításról készült. A felhasználási és terjesztési jogok megítéléséhez külön vizsgálat szükséges.

Az [eredeti szövegek és forrásmegjelölések](licences/THIRD_PARTY.txt) azonos fájltartalom esetén közös példányban szerepelnek. Minden szöveg előtt megtalálható a hozzá tartozó csomag, a fájlnév vagy az eredeti cím és a forrásfájl SHA-256 lenyomata. Az alábbi táblázatokban a csomag neve az adott verzió forrására mutat.

## Kiemelt feltételek

- **RAR.** A `rar-rs` saját kódjának licence BSD-2-Clause. Az [eredetnyilatkozat](licences/rar-rs/NOTICE) szerint a szerzők nem vettek át kódot a RARLAB UnRAR-megvalósításából. A [külső kódrészek jegyzéke](licences/rar-rs/THIRD_PARTY_LICENSES.md) a rars projektből átvett részeknél külön Apache-2.0 feltételeket rögzít. A rars eredeti szerzőjének [beszámolója](https://bitplane.net/log/2026/05/rars/) és a [RARLAB licencének 10. pontja](https://www.rarlab.com/license.htm) miatt az eredetre vonatkozó kérdést a csomag metaadata önmagában nem dönti el. Az RZiphez nem csomagolunk RARLAB-programot.
- **ISO, CPIO, XAR.** A hivepack csomagszintű licencmezője az opcionális UnRAR modult is felsorolja. A [modulonkénti leírás](https://docs.rs/crate/hivepack/{next(p['version'] for p in packages if p['name']=='hivepack')}/source/LICENSE.md) külön kezeli a részeket. A vizsgált fordításban a `hivepack/rar` funkció ki van kapcsolva.
- **Bzip2.** A bzip2-turbo 0.2.5 kódolója és dekódolója [LGPL-2.1-or-later](licences/bzip2-turbo/COPYING) licencű. A csomag tartalmazza a [7-Zip forrásmegjelölését](licences/bzip2-turbo/LICENSE-7ZIP) és az [adapterek MIT-licencét](licences/bzip2-turbo/LICENSE-BZIP2-MIT). A könyvtár a [helyi újralinkelési útmutató](CAB.md) alapján cserélhető.
- **CAB.** Az [ms-cabinet](licences/ms-cabinet/LICENSE) saját kódja MIT-licencű. Az ms-compress Rustban megvalósított [LZX-dekóderére](licences/ms-compress/src/LZX-NOTICE.md) az LGPL-2.1-or-later, [Quantum-dekóderére](licences/ms-compress/src/QUANTUM-NOTICE.md) az LGPL-2.1-only vonatkozik. A [GNU LGPL 2.1](licences/ms-compress/src/LICENSE-LGPL-2.1) 5–6. szakaszához kapcsolódó [forráscsomag és újralinkelési útmutató](CAB.md) a kiadással együtt biztosítandó.
- **macOS.** Az [objc2 licencjegyzete](licences/upstream/objc2-LICENSE.md) az Apple SDK használatára is kitér. A platform rendszerkönyvtárai, az Xcode és a Rust eszközlánc külön állnak a Cargo-csomagok jegyzékétől.

## Rustban megvalósított archívumkezelés

A vizsgált függőségi fában és a dinamikusan kapcsolt könyvtárak között nem találtunk C/C++-alapú tömörítőmotort. A `libbz2-rs-sys` Rustban készült. A 7z és az XZ gyorsításához használt `lzma-turbo` Rust-kódja az `asm` funkcióval architektúrafüggő assembly rutinokat is tartalmaz. Az archívumkezelő könyvtárak alábbi funkciólistáját a fordítás ténylegesen engedélyezett beállításai adják.

| Csomag | Engedélyezett funkciók |
| --- | --- |
{chr(10).join(sorted(enabled))}

**Közvetlenül kapcsolt könyvtárak és a fordítószkriptek kapcsolási kérései**

{chr(10).join('- `' + link + '`' for link in links)}

## Az ellenőrzés hatóköre

A `scripts/licences.py` a sikeres `cargo build --release -p desktop --bin desktop` JSON-kimenetét veti össze a [Cargo csomagadataival](https://doc.rust-lang.org/cargo/commands/cargo-metadata.html) és a [függőségi fával](https://doc.rust-lang.org/cargo/commands/cargo-tree.html). A normál ág a fordítási függőségek és az eljárásmakrók nélküli részgráf. A csak fejlesztéshez vagy más platformhoz szükséges csomagok kimaradnak. A saját projektcsomagok különálló források.

A vizsgálat a csomagnevekre, az engedélyezett funkciókra, a szokásos natív forrás- és könyvtárkiterjesztésekre, a Cargo kapcsolási kéréseire és az `otool -L` eredményére terjed ki. A fordító a fel nem használt kódot elhagyhatja. Az eredmény korlátozott műszaki ellenőrzés, és nem bizonyítja minden egyes gépi utasítás eredetét.

A meglévő helyi csomaggyorsítótárral a projekt gyökeréből a `source scripts/env.sh`, majd a `python3 scripts/licences.py` parancs állítja elő a jegyzéket. A `--check` kapcsoló a dokumentumok módosítása nélkül ellenőrzi az egyezést.

"""
    outputs["LICENCES.md"] = (docs + "\n".join(tables)).encode()
    return outputs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--artifacts", type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    packages, links = inventory(args.artifacts)
    notes = audit(packages, links)
    if notes:
        print("Excluded native files:", ", ".join(notes))
    outputs = render(packages, links)
    for name, data in outputs.items():
        dest = DOCS / name
        if dest.exists() and dest.read_bytes() == data:
            continue
        if args.check:
            raise SystemExit(f"Eltérés a licencjegyzékben: {name}")
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
    print(f"Licencjegyzék: {len(packages)} külső csomagverzió, {len(outputs)} ellenőrzött fájl.")


if __name__ == "__main__":
    main()
