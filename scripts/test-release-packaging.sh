#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MAKEFILE="$ROOT_DIR/Makefile"

release_body="$(awk '
  /^release:/ { in_target = 1; next }
  in_target && /^[^[:space:]].*:/ { exit }
  in_target { print }
' "$MAKEFILE")"
release_header="$(awk '/^release:/ { print; exit }' "$MAKEFILE")"

release_dmg_body="$(awk '
  /^release-dmg:/ { in_target = 1; next }
  in_target && /^[^[:space:]].*:/ { exit }
  in_target { print }
' "$MAKEFILE")"

if grep -q -- '--bundles app,dmg' <<<"$release_body"; then
  echo "release target must not build the dmg before signing the app" >&2
  exit 1
fi

if grep -q -- 'install-codex-hooks' <<<"$release_header"; then
  echo "release target must not install Codex hooks on the build machine" >&2
  exit 1
fi

if ! grep -q -- '--bundles app' <<<"$release_body"; then
  echo "release target must build the app bundle before signing" >&2
  exit 1
fi

if ! grep -q -- 'codesign --force --deep --sign - --identifier cn.atomage.harnessbar "$(TAURI_APP)"' <<<"$release_body"; then
  echo "release target must sign the app bundle" >&2
  exit 1
fi

if grep -q -- 'npm run tauri -- bundle' <<<"$release_dmg_body"; then
  echo "release-dmg target must not rebuild the app after signing" >&2
  exit 1
fi

if ! grep -q -- 'hdiutil create' <<<"$release_dmg_body"; then
  echo "release-dmg target must create the dmg from the signed app" >&2
  exit 1
fi
