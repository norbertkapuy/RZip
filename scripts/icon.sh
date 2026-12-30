#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target
temp="$(mktemp -d "$PWD/target/icon.XXXXXXXX")"
trap 'rm -rf "$temp"' EXIT
xcrun actool assets/RZip.icon assets/Images.xcassets \
  --platform macosx --target-device mac --minimum-deployment-target 12.0 \
  --app-icon RZip --compile "$temp" --output-partial-info-plist "$temp/info.plist" \
  --output-format human-readable-text --warnings --errors
for key in CFBundleIconName CFBundleIconFile; do
  test "$(plutil -extract "$key" raw "$temp/info.plist")" = "$(plutil -extract "$key" raw assets/Info.plist)"
done
mv "$temp/RZip.icns" "$temp/Assets.car" target/
