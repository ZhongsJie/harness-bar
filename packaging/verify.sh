#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../release"
image="HarnessBar-$(uname -m).dmg"
shasum -a 256 -c "$image.sha256"
stage="$(mktemp -d "$PWD/check.XXXXXX")"
trap 'rmdir "$stage"' EXIT
hdiutil attach -nobrowse -readonly -mountpoint "$stage" "$image"
trap 'hdiutil detach "$stage" && rmdir "$stage"' EXIT
app="$stage/Harness Bar.app"
test -s "$stage/.DS_Store"
test -s "$stage/.background.tiff"
test -s "$stage/.VolumeIcon.icns"
codesign --verify --strict "$app"
test -x "$app/Contents/MacOS/HarnessBar"
test "$(readlink "$stage/Applications")" = /Applications
test "$(plutil -extract LSUIElement raw "$app/Contents/Info.plist")" = true
for logo in ../src/App/Logos/*.png; do
  cmp "$logo" "$app/Contents/Resources/Logos/$(basename "$logo")"
done
for language in en zh-Hans; do
  file="$app/Contents/Resources/$language.lproj/Localizable.strings"
  plutil -lint "$file"
  cmp "$file" "../src/App/$language.lproj/Localizable.strings"
done
