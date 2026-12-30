#!/bin/bash
# Native, local-only build. Leave the user's file associations and signing identities alone.
set -euo pipefail
cd "$(dirname "$0")/.."
if [ -x .tools/cargo/bin/cargo ]; then source scripts/env.sh; fi
if ! command -v cargo >/dev/null; then echo 'Telepítse a Rust eszközláncát. Lásd a README-t.' >&2; exit 1; fi
[ "$(uname -s)-$(uname -m)" = Darwin-arm64 ] || { echo "Apple Silicon Mac szükséges."; exit 1; }
source scripts/release-env.sh
mkdir -p dist target
cargo build --release --locked -p desktop --bin desktop --message-format=json-render-diagnostics > target/build.jsonl
python3 scripts/licences.py --artifacts target/build.jsonl
scripts/icon.sh
plutil -lint assets/Info.plist
work="$(mktemp -d "$PWD/dist/.rzip-build.XXXXXXXX")"
trap 'rm -rf "$work"' EXIT
app="$work/RZip.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp -R assets/en.lproj assets/hu.lproj "$app/Contents/Resources/"
cp assets/Info.plist "$app/Contents/"
cp target/Assets.car target/RZip.icns "$app/Contents/Resources/"
cp target/release/desktop "$app/Contents/MacOS/RZip"
cp LICENSE NOTICE docs/CAB.md docs/LICENCES.md "$app/Contents/Resources/"
cp -R docs/licences "$app/Contents/Resources/"
test -s "$app/Contents/Resources/licences/ms-compress/src/LICENSE-LGPL-2.1"
bash scripts/finder.sh "$app"
bash scripts/sparkle.sh "$app"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict --verbose=2 "$app"
bin="$app/Contents/MacOS/RZip"
lipo "$bin" -verify_arch arm64
python3 scripts/check-paths.py "$bin"
otool -L "$bin"
if otool -L "$bin" | tail -n +2 | grep -vE '^[[:space:]]+(/System/Library/|/usr/lib/)' ; then
   echo 'Nem rendszerkönyvtár került a binárisba.' >&2; exit 1
fi
dest="$PWD/dist/RZip.app"
if [ -e "$dest" ]; then
  [ ! -L "$dest" ] && [ "$(plutil -extract CFBundleIdentifier raw "$dest/Contents/Info.plist")" = io.github.norbertkapuy.RZip ] || exit 1
  prev="$(mktemp -d "$PWD/target/previous.XXXXXXXX")"
  mv "$dest" "$prev/previous-bundle"
fi
if ! mv "$app" "$dest"; then
   if [ -n "${prev:-}" ]; then mv "$prev/previous-bundle" "$dest"; fi
   exit 1
fi
echo "$dest"
