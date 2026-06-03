#!/bin/bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
CODEX_HOME="${CODEX_HOME:-$HOME/.codex}"
HOOK_DIR="$CODEX_HOME/hooks"
HOOK_PATH="$HOOK_DIR/harness-bar-codex-hook"
ENRICH_PATH="$HOOK_DIR/enrich-codex-hook.py"
CONFIG_PATH="$CODEX_HOME/hooks.json"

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
