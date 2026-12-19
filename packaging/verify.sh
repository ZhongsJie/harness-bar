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
codesign --verify --strict "$app"
test -x "$app/Contents/MacOS/HarnessBar"
test "$(readlink "$stage/Applications")" = /Applications
test "$(plutil -extract LSUIElement raw "$app/Contents/Info.plist")" = true
for logo in ../src/App/Logos/*.png; do
  cmp "$logo" "$app/Contents/Resources/Logos/$(basename "$logo")"
done
