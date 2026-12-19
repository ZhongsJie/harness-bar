#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MAKEFILE="$ROOT_DIR/Makefile"

app_body="$(awk '
  /^app:/ { in_target = 1; next }
  in_target && /^[^[:space:]].*:/ { exit }
  in_target { print }
' "$MAKEFILE")"
app_header="$(awk '/^app:/ { print; exit }' "$MAKEFILE")"

dmg_body="$(awk '
  /^dmg:/ { in_target = 1; next }
  in_target && /^[^[:space:]].*:/ { exit }
  in_target { print }
' "$MAKEFILE")"

if grep -q -- '--bundles app,dmg' <<<"$app_body"; then
  echo "app target must not build the dmg" >&2
  exit 1
fi

if grep -q -- 'install-codex-hooks' <<<"$app_header"; then
  echo "app target must not install Codex hooks on the build machine" >&2
  exit 1
fi

if ! grep -q -- '--bundles app' <<<"$app_body"; then
  echo "app target must build the app bundle before signing" >&2
  exit 1
fi

if ! grep -q -- 'codesign --force --deep --sign - --identifier cn.atomage.harnessbar "$(TAURI_APP)"' <<<"$app_body"; then
  echo "app target must sign the app bundle" >&2
  exit 1
fi

if grep -q -- 'npm run tauri -- bundle' <<<"$dmg_body"; then
  echo "dmg target must not rebuild the app after signing" >&2
  exit 1
fi

if ! grep -q -- 'hdiutil create' <<<"$dmg_body"; then
  echo "dmg target must create the dmg from the signed app" >&2
  exit 1
fi
