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
if [[ ! -x .build/dmg-env/bin/dmgbuild ]]; then
  python3 -m venv .build/dmg-env
  .build/dmg-env/bin/python -m pip install dmgbuild==1.6.5 ds_store==1.3.4 mac_alias==2.2.4
fi
swiftc -parse-as-library src/App/Mark.swift packaging/Installer.swift -o .build/draw-installer
.build/draw-installer "$stage"
image="HarnessBar-$(uname -m).dmg"
.build/dmg-env/bin/dmgbuild -s packaging/dmg.py -Dapp="$app" -Dbackground="$stage/install.png" "Harness Bar" "$stage/$image"
mv "$stage/$image" "release/$image"
cd release
hdiutil verify -quiet "$image"
shasum -a 256 "$image" > "$image.sha256"
