#!/usr/bin/env python3
import json
import os
import sys


ENV_FIELDS = {
    "TERM_PROGRAM": "term_program",
    "TERM_SESSION_ID": "term_session_id",
    "TERMINAL_EMULATOR": "terminal_emulator",
    "JETBRAINS_IDE": "jetbrains_ide",
    "TTY": "tty",
}


def main() -> None:
    payload = json.load(sys.stdin)
    host = {
        field: value
        for env_name, field in ENV_FIELDS.items()
        if (value := os.environ.get(env_name))
    }
    if host:
        payload["harness_bar_host"] = host
    json.dump(payload, sys.stdout, separators=(",", ":"))


if __name__ == "__main__":
    main()
