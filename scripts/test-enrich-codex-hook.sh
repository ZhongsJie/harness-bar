#!/bin/bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"

output="$(
  TERM_PROGRAM=ghostty \
  TERM_SESSION_ID=ghostty-terminal-42 \
  TERMINAL_EMULATOR=ghostty \
  JETBRAINS_IDE= \
  HARNESS_BAR_SECRET=do-not-forward \
  python3 "$ROOT_DIR/scripts/enrich-codex-hook.py" <<'JSON'
{"hook_event_name":"SessionStart","session_id":"session-1","cwd":"/tmp/project"}
JSON
)"

python3 - "$output" <<'PY'
import json
import sys

payload = json.loads(sys.argv[1])
assert payload["hook_event_name"] == "SessionStart", payload
assert payload["session_id"] == "session-1", payload
assert payload["cwd"] == "/tmp/project", payload
assert payload["harness_bar_host"] == {
    "term_program": "ghostty",
    "term_session_id": "ghostty-terminal-42",
    "terminal_emulator": "ghostty",
}, payload
assert "HARNESS_BAR_SECRET" not in payload["harness_bar_host"], payload
PY

output="$(
  env -i PATH="$PATH" \
  HARNESS_BAR_HOST_APP_BUNDLE_ID=com.trae.app \
  HARNESS_BAR_HOST_APP_NAME=Trae \
  python3 "$ROOT_DIR/scripts/enrich-codex-hook.py" <<'JSON'
{"hook_event_name":"SessionStart","session_id":"session-trae","cwd":"/tmp/project"}
JSON
)"

python3 - "$output" <<'PY'
import json
import sys

payload = json.loads(sys.argv[1])
assert payload["harness_bar_host"] == {
    "app_bundle_id": "com.trae.app",
    "app_name": "Trae",
}, payload
PY

python3 - "$ROOT_DIR/scripts/enrich-codex-hook.py" <<'PY'
import importlib.util
import sys

sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("enrich_codex_hook", sys.argv[1])
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)

assert module.app_path_from_command("/Applications/Trae.app/Contents/MacOS/Trae") == "/Applications/Trae.app"
assert module.app_path_from_command("/Applications/Visual Studio Code.app/Contents/MacOS/Electron") == "/Applications/Visual Studio Code.app"
assert module.app_path_from_command("/bin/zsh") is None
PY

output="$(
  env -i PATH="$PATH" \
  python3 "$ROOT_DIR/scripts/enrich-codex-hook.py" <<'JSON'
{"hook_event_name":"Stop","session_id":"session-2"}
JSON
)"

python3 - "$output" <<'PY'
import json
import sys

payload = json.loads(sys.argv[1])
assert payload == {
    "hook_event_name": "Stop",
    "session_id": "session-2",
}, payload
PY

echo "enrich-codex-hook test passed"
