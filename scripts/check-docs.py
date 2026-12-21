#!/usr/bin/env python3
"""Verify that all local relative links and image sources in Markdown files exist."""

import pathlib
import re
import sys


def main() -> int:
    root = pathlib.Path(__file__).resolve().parent.parent
    docs = sorted(
        list(root.glob("*.md"))
        + list((root / "docs").glob("*.md"))
        + list((root / ".github").rglob("*.md"))
    )
    missing: list[tuple[str, str]] = []
    pattern = re.compile(r'(?:\]\(|src=")([^)"#]+)')
    for doc in docs:
        text = doc.read_text(encoding="utf-8")
        for match in pattern.finditer(text):
            target = match.group(1).strip()
            if not target or target.startswith(("http://", "https://", "mailto:")):
                continue
            resolved = (doc.parent / target).resolve()
            if not resolved.exists():
                missing.append((str(doc.relative_to(root)), target))

    if missing:
        for doc_path, target in missing:
            print(f"Broken link in {doc_path}: {target}", file=sys.stderr)
        return 1

    print(f"Verified local links across {len(docs)} markdown files: OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
