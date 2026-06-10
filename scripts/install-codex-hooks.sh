#!/bin/bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
CODEX_HOME="${CODEX_HOME:-$HOME/.codex}"
DRY_RUN=0

usage() {
  cat <<'EOF'
Install Harness Bar hooks for OpenAI Codex.

Usage:
  scripts/install-codex-hooks.sh [options]

Options:
  --codex-home PATH  Install into a specific Codex home directory.
                     Defaults to $CODEX_HOME or ~/.codex.
  --dry-run          Print the files that would be written, but do not modify them.
  -h, --help         Show this help message.

After installation, start a new Codex session and run /hooks to review and trust
the Harness Bar command hooks.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --codex-home)
      if [[ $# -lt 2 || -z "$2" ]]; then
        printf "error: --codex-home requires a path\n" >&2
        exit 2
      fi
      CODEX_HOME="$2"
      shift 2
      ;;
    --dry-run)
      DRY_RUN=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      printf "error: unknown option: %s\n\n" "$1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

HOOK_DIR="$CODEX_HOME/hooks"
HOOK_PATH="$HOOK_DIR/harness-bar-codex-hook"
ENRICH_PATH="$HOOK_DIR/enrich-codex-hook.py"
CONFIG_PATH="$CODEX_HOME/hooks.json"

if [[ "$DRY_RUN" -eq 1 ]]; then
  printf "Harness Bar Codex hook install dry run:\n"
  printf "  Codex home: %s\n" "$CODEX_HOME"
  printf "  Hook command: %s\n" "$HOOK_PATH"
  printf "  Enrichment helper: %s\n" "$ENRICH_PATH"
  printf "  Config: %s\n" "$CONFIG_PATH"
  printf "  Events: SessionStart, UserPromptSubmit, PreToolUse, PostToolUse, PermissionRequest, Stop\n"
  exit 0
fi

mkdir -p "$HOOK_DIR"
install -m 755 "$ROOT_DIR/scripts/harness-bar-codex-hook" "$HOOK_PATH"
install -m 755 "$ROOT_DIR/scripts/enrich-codex-hook.py" "$ENRICH_PATH"

python3 - "$CONFIG_PATH" "$HOOK_PATH" <<'PY'
import json
import os
import sys

config_path, hook_path = sys.argv[1:]
if os.path.exists(config_path):
    with open(config_path) as config_file:
        config = json.load(config_file)
else:
    config = {}

hooks = config.setdefault("hooks", {})
events = {
    "SessionStart": ".*",
    "UserPromptSubmit": None,
    "PreToolUse": ".*",
    "PostToolUse": ".*",
    "PermissionRequest": ".*",
    "Stop": None,
}

for event, matcher in events.items():
    groups = hooks.setdefault(event, [])
    for group in groups:
        group["hooks"] = [
            handler
            for handler in group.get("hooks", [])
            if handler.get("command") != hook_path
        ]
    groups[:] = [group for group in groups if group.get("hooks")]

    handler = {
        "type": "command",
        "command": hook_path,
        "timeout": 5,
        "statusMessage": "Update Harness Bar",
    }
    group = {"hooks": [handler]}
    if matcher is not None:
        group["matcher"] = matcher
    groups.append(group)

with open(config_path, "w") as config_file:
    json.dump(config, config_file, indent=2)
    config_file.write("\n")
PY

printf "Installed Harness Bar Codex hooks:\n"
printf "  config: %s\n" "$CONFIG_PATH"
printf "  command: %s\n" "$HOOK_PATH"
printf "\nStart Harness Bar, then run Codex and use /hooks to review and enable the command hooks.\n"
