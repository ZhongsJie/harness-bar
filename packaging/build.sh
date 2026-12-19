#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
swift build -c release -Xswiftc -warnings-as-errors
bin="$(swift build -c release --show-bin-path)"
mkdir -p release
stage="$(mktemp -d "$PWD/release/stage.XXXXXX")"
trap 'rm -rf "$stage"' EXIT
app="$stage/Harness Bar.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m755 "$bin/HarnessBar" "$app/Contents/MacOS/"
cp packaging/Info.plist "$app/Contents/"
cp packaging/AppIcon.icns LICENSE "$app/Contents/Resources/"
cp -R src/App/Logos "$app/Contents/Resources/"
cp -R src/App/*.lproj "$app/Contents/Resources/"
cp NOTICE "$app/Contents/Resources/"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ln -s /Applications "$stage/Applications"
image="HarnessBar-$(uname -m).dmg"
hdiutil create -quiet -ov -volname "Harness Bar" -srcfolder "$stage" -format UDZO "release/$image"
cd release
hdiutil verify -quiet "$image"
shasum -a 256 "$image" > "$image.sha256"
