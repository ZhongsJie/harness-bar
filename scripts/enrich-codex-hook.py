#!/usr/bin/env python3
import json
import os
import subprocess
import sys


ENV_FIELDS = {
    "TERM_PROGRAM": "term_program",
    "TERM_SESSION_ID": "term_session_id",
    "TERMINAL_EMULATOR": "terminal_emulator",
    "JETBRAINS_IDE": "jetbrains_ide",
    "TTY": "tty",
    "HARNESS_BAR_HOST_APP_BUNDLE_ID": "app_bundle_id",
    "HARNESS_BAR_HOST_APP_NAME": "app_name",
}


def process_command(pid: str) -> str | None:
    if not pid or not pid.isdigit():
        return None
    try:
        output = subprocess.check_output(
            ["/bin/ps", "-p", pid, "-o", "comm="],
            stderr=subprocess.DEVNULL,
            text=True,
            timeout=1,
        )
    except (OSError, subprocess.SubprocessError):
        return None
    command = output.strip()
    return command or None


def process_parent_pid(pid: str) -> str | None:
    if not pid or not pid.isdigit():
        return None
    try:
        output = subprocess.check_output(
            ["/bin/ps", "-p", pid, "-o", "ppid="],
            stderr=subprocess.DEVNULL,
            text=True,
            timeout=1,
        )
    except (OSError, subprocess.SubprocessError):
        return None
    parent_pid = output.strip()
    return parent_pid if parent_pid.isdigit() and parent_pid != "0" else None


def ancestor_process_ids(start_pid: str, limit: int = 16) -> list[str]:
    process_ids = []
    seen = set()
    pid = start_pid
    while pid and pid not in seen and len(process_ids) < limit:
        seen.add(pid)
        process_ids.append(pid)
        pid = process_parent_pid(pid) or ""
    return process_ids


def app_path_from_command(command: str) -> str | None:
    marker = ".app/Contents/"
    index = command.find(marker)
    if index < 0:
        return None
    return command[: index + len(".app")]


def bundle_id_for_app(app_path: str) -> str | None:
    try:
        output = subprocess.check_output(
            ["/usr/bin/mdls", "-name", "kMDItemCFBundleIdentifier", "-raw", app_path],
            stderr=subprocess.DEVNULL,
            text=True,
            timeout=1,
        )
    except (OSError, subprocess.SubprocessError):
        return None
    bundle_id = output.strip()
    if not bundle_id or bundle_id == "(null)":
        return None
    return bundle_id


def app_name_from_path(app_path: str) -> str:
    return os.path.basename(app_path).removesuffix(".app")


def detect_host_app() -> dict[str, str]:
    host = {}
    candidate_pids = []
    for env_name in ("VSCODE_PID", "TRAE_PID"):
        if pid := os.environ.get(env_name):
            candidate_pids.append(pid)
    candidate_pids.extend(ancestor_process_ids(str(os.getpid())))

    seen = set()
    for pid in candidate_pids:
        if pid in seen:
            continue
        seen.add(pid)
        command = process_command(pid)
        if not command:
            continue
        app_path = app_path_from_command(command)
        if not app_path:
            continue
        if bundle_id := bundle_id_for_app(app_path):
            host["app_bundle_id"] = bundle_id
        host["app_name"] = app_name_from_path(app_path)
        break
    return host


def main() -> None:
    payload = json.load(sys.stdin)
    host = {
        field: value
        for env_name, field in ENV_FIELDS.items()
        if (value := os.environ.get(env_name))
    }
    host.update({key: value for key, value in detect_host_app().items() if key not in host})
    if host:
        payload["harness_bar_host"] = host
    json.dump(payload, sys.stdout, separators=(",", ":"))


if __name__ == "__main__":
    main()
