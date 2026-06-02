#!/bin/bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

export CODEX_HOME="$TMP_DIR/.codex"
mkdir -p "$CODEX_HOME"
cat > "$CODEX_HOME/hooks.json" <<'JSON'
{
  "hooks": {
    "Stop": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "/tmp/existing-hook"
          }
        ]
      }
    ]
  }
}
JSON

bash "$ROOT_DIR/scripts/install-codex-hooks.sh"
bash "$ROOT_DIR/scripts/install-codex-hooks.sh"

python3 - "$CODEX_HOME/hooks.json" "$CODEX_HOME/hooks/harness-bar-codex-hook" <<'PY'
import json
import os
import sys

config_path, hook_path = sys.argv[1:]
with open(config_path) as config_file:
    config = json.load(config_file)

hooks = config["hooks"]
expected_events = {
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PermissionRequest",
    "Stop",
}
assert expected_events.issubset(hooks), hooks.keys()
assert os.access(hook_path, os.X_OK), hook_path

stop_commands = [
    handler["command"]
    for group in hooks["Stop"]
    for handler in group["hooks"]
]
assert "/tmp/existing-hook" in stop_commands, stop_commands
assert stop_commands.count(hook_path) == 1, stop_commands

for event in expected_events:
    harness_handlers = [
        handler
        for group in hooks[event]
        for handler in group["hooks"]
        if handler.get("command") == hook_path
    ]
    assert len(harness_handlers) == 1, (event, harness_handlers)
PY

echo "install-codex-hooks test passed"
