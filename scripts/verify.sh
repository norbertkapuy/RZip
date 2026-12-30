#!/bin/bash
# Verify the actual packaged binary without external runtime helpers.
set -euo pipefail
cd "$(dirname "$0")/.."
if [ -x .tools/cargo/bin/cargo ]; then source scripts/env.sh; fi
if [[ $# -gt 1 || ( $# -eq 1 && "$1" != --benchmark ) ]]; then
    echo "Usage: scripts/verify.sh [--benchmark]" >&2
    exit 2
fi
app=dist/RZip.app
exe="$app/Contents/MacOS/RZip"
plutil -lint "$app/Contents/Info.plist"
codesign --verify --strict --verbose=2 "$app"
ext="$app/Contents/PlugIns/RZipFinder.appex"
codesign --verify --strict "$ext"
plutil -lint "$ext/Contents/Info.plist"
python3 scripts/check-paths.py "$ext/Contents/MacOS/RZipFinder"
lipo "$exe" -verify_arch arm64
python3 scripts/check-paths.py "$exe"
otool -L "$exe"
if otool -L "$exe" | tail -n +2 | grep -vE '^[[:space:]]+(/System/Library/|/usr/lib/)' ; then exit 1;fi
cmp target/RZip.icns "$app/Contents/Resources/RZip.icns"
cmp target/Assets.car "$app/Contents/Resources/Assets.car"
assetutil -I "$app/Contents/Resources/Assets.car" | python3 -c '
import json, sys
assets = json.load(sys.stdin)
for name, kind, base in [("RZip", "IconImageStack", "NSAppearanceNameAqua"),
                         ("WelcomeIcon", "Image", None)]:
    variants = {item.get("Appearance") for item in assets
                if item.get("Name") == name and item.get("AssetType") == kind}
    if not {base, "NSAppearanceNameDarkAqua"} <= variants:
        sys.exit(f"Missing light or dark artwork for {name}")
'
for notice in LICENSE NOTICE docs/CAB.md; do
    cmp "$notice" "$app/Contents/Resources/${notice##*/}"
done
cmp docs/LICENCES.md "$app/Contents/Resources/LICENCES.md"
diff -qr docs/licences "$app/Contents/Resources/licences"
python3 scripts/licences.py --check --artifacts target/build.jsonl
cmp assets/Info.plist "$app/Contents/Info.plist"
for lang in en hu; do
    diff -qr "assets/$lang.lproj" "$app/Contents/Resources/$lang.lproj"
    plutil -lint "$app/Contents/Resources/$lang.lproj/"*.strings
done
if LC_ALL=C grep -aq -- '--self-check' "$exe"; then
    echo "Unexpected diagnostic command in app" >&2
    exit 1
fi
shasum -a 256 -c reports/rar/SHA256SUMS
# The measurement host, compiler and standalone example are separate from RZip.app.
if [[ ${1:-} != --benchmark ]]; then
    echo "Bundle checks passed. Historical performance comparison requires --benchmark."
    exit 0
fi
source scripts/release-env.sh
cargo build --release --locked -p engine --example meres
python3 -B - <<'PY'
from scripts.benchmark import ROOT,metadata
import json
measured=json.loads((ROOT/'reports/perf.json').read_text())['metadata']
diff=[k for k,v in metadata(8,3).items() if k != 'date' and measured.get(k)!=v]
if diff: raise SystemExit('A mérés óta megváltozott: '+', '.join(diff))
print('A mérés forrás- és eszközazonosítói egyeznek.')
PY
