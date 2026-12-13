#!/usr/bin/env python3
from __future__ import annotations

import subprocess
from pathlib import Path

import yaml

HOOKS = Path(__file__).resolve().parents[1] / ".pre-commit-hooks.yaml"
ENTRIES = {
    "ocomment-check": "ocomment check",
    "ocomment-tidy": "ocomment fix --tidy",
    "ocomment-fix": "ocomment fix",
}


def main() -> int:
    if subprocess.run(
        ["pre-commit", "validate-manifest", str(HOOKS)], check=False
    ).returncode:
        return 1

    hooks = yaml.safe_load(HOOKS.read_text(encoding="utf-8"))
    if len(hooks) != len(ENTRIES) or {hook["id"] for hook in hooks} != ENTRIES.keys():
        print(f"Expected exactly one of each published hook: {', '.join(ENTRIES)}")
        return 1
    for hook in hooks:
        name = hook["id"]
        expected = {
            "id": name,
            "name": name.replace("-", " "),
            "description": hook.get("description"),
            "entry": ENTRIES[name],
            "language": "system",
            "types": ["text"],
        }
        if name != "ocomment-check":
            expected["require_serial"] = True
        if hook != expected or not hook.get("description"):
            print(
                f"{name} must keep its published entry, select all text, and serialize writes"
            )
            return 1
    print(f"{len(hooks)} pre-commit hooks delegate detection to OComment")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
