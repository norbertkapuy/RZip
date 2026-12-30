#!/bin/bash
set -euo pipefail
app="$1"
ext="$app/Contents/PlugIns/RZipFinder.appex"
mkdir -p "$ext/Contents/MacOS"
python3 - "$app/Contents/Info.plist" "$ext/Contents/Info.plist" <<'PY'
import plistlib,sys
with open(sys.argv[1],'rb') as f:
    app=plistlib.load(f)
info={k:app[k] for k in ('CFBundleShortVersionString','CFBundleVersion','LSMinimumSystemVersion','CFBundleDevelopmentRegion','CFBundleInfoDictionaryVersion')}
info.update(CFBundleIdentifier=app['CFBundleIdentifier']+'.Finder',
    CFBundleExecutable='RZipFinder',CFBundleName='RZipFinder',CFBundleDisplayName='RZip',
    CFBundlePackageType='XPC!', NSExtension=dict(NSExtensionPointIdentifier='com.apple.FinderSync',
    NSExtensionPrincipalClass='RZipFinder'))
with open(sys.argv[2],'wb') as f:
    plistlib.dump(info,f)
PY
xcrun swiftc -O -target arm64-apple-macos12.0 -application-extension -framework FinderSync -framework Cocoa -Xlinker -e -Xlinker _NSExtensionMain -parse-as-library finder/FinderSync.swift -o "$ext/Contents/MacOS/RZipFinder"
codesign --force --sign - --timestamp=none --entitlements finder/sandbox.plist "$ext"
codesign --verify --strict "$ext"
