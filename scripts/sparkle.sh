#!/bin/bash
set -euo pipefail
app="$1/Contents"
cache="$PWD/.tools/sparkle"
mkdir -p "$cache" "$app/Frameworks"
archive="$cache/archive"
if ! test -s "$archive"; then
  curl -fsSL --retry 3 https://github.com/sparkle-project/Sparkle/releases/download/2.11.2/Sparkle-2.11.2.tar.xz -o "$archive.tmp"
  mv "$archive.tmp" "$archive"
fi
echo "5bf1bedbee125ed4de7fa2499969976ba5bd8e2a5bd0c2e3a6ad8757178ac528  $archive" | shasum -a 256 -c -
tar xf "$archive" -C "$cache" ./Sparkle.framework ./LICENSE ./bin
ditto "$cache/Sparkle.framework" "$app/Frameworks/Sparkle.framework"
cp "$cache/LICENSE" "$app/Resources/Sparkle-LICENSE"
bridge="$app/PlugIns/Updates.bundle/Contents"
mkdir -p "$bridge/MacOS"
plutil -create xml1 "$bridge/Info.plist"
plutil -insert CFBundleExecutable -string Updates "$bridge/Info.plist"
plutil -insert CFBundleIdentifier -string io.github.norbertkapuy.RZip.Updates "$bridge/Info.plist"
plutil -insert NSPrincipalClass -string RZipUpdates "$bridge/Info.plist"
xcrun clang -Os -fobjc-arc -bundle -framework Cocoa -F"$cache" -framework Sparkle -Wl,-rpath,@executable_path/../Frameworks finder/Updates.m -o "$bridge/MacOS/Updates"
codesign -s - --timestamp=none "$app/PlugIns/Updates.bundle"
