"""Ask the upstream repositories whether the reviewed action pins are true.

`check_ci_contracts.py` holds every third-party action to a reviewed table:
SHA-pinned, in the table, the same SHA, the same version comment. All of that
is decided inside this repository, and it is airtight about everything a file
here can be wrong about.

It cannot be wrong about the one thing that matters most. The table says a SHA
*is* a version, and whether that is true lives in someone else's repository. A
mistyped digest that happens to be a real commit, a bump whose label does not
match the commit it carries, a tag an upstream force-moved after review -- each
of those leaves this repository perfectly self-consistent and running code
nobody looked at.

So this asks. Every entry labelled with a version has to be the commit that
version's tag resolves to, today, according to the repository that publishes
it. An action that ships no version tags at all is a different thing and is
named here with the reason, because a check that silently accepts whatever it
cannot verify is not a check.

    python3 tools/check_action_pins.py
    python3 tools/check_action_pins.py --best-effort   # local use only
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import urllib.error
import urllib.request
from typing import TYPE_CHECKING

if TYPE_CHECKING or __package__:
    from .check_ci_contracts import PINS
else:
    from check_ci_contracts import PINS

API = "https://api.github.com"


class Refused(Exception):
    pass

EXACT_VERSION = re.compile(r"^v\d+(?:\.\d+)+$")

UNTAGGED = {
    "dtolnay/rust-toolchain": "publishes no version tags; `stable` is a branch it force-updates",
}


def github_token() -> str | None:
    for name in ("GITHUB_TOKEN", "GH_TOKEN"):
        if os.environ.get(name):
            return os.environ[name]
    if shutil.which("gh") is None:
        return None
    result = subprocess.run(
        ["gh", "auth", "token"], capture_output=True, text=True, check=False
    )
    return result.stdout.strip() or None if result.returncode == 0 else None


def fetch(path: str) -> object:
    request = urllib.request.Request(f"{API}{path}")
    request.add_header("Accept", "application/vnd.github+json")
    token = github_token()
    if token:
        request.add_header("Authorization", f"Bearer {token}")
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.load(response)
    except urllib.error.HTTPError as error:
        error.close()
        if error.code == 404:
            return None
        message = f"{error.code} {error.reason}"
        raise Refused(message) from error


def tag_target(document: object) -> tuple[str, str] | None:
    match document:
        case {"object": {"type": str() as kind, "sha": str() as digest}}:
            if re.fullmatch(r"[0-9a-f]{40}", digest):
                return kind, digest
    return None


def commit_for_tag(repo: str, tag: str) -> str | None:
    target = tag_target(fetch(f"/repos/{repo}/git/ref/tags/{tag}"))
    if target and target[0] == "tag":
        target = tag_target(fetch(f"/repos/{repo}/git/tags/{target[1]}"))
    return target[1] if target and target[0] == "commit" else None


def repository_of(action: str) -> str:
    return "/".join(action.split("/")[:2])


def check(name: str, digest: str, label: str) -> list[str]:
    repo = repository_of(name)
    if not EXACT_VERSION.match(label):
        if name not in UNTAGGED:
            return [
                (
                    f"{name}: `{label}` is not a version, and the table says nothing "
                    f"about why. A moving tag names whatever its publisher last "
                    f"pointed it at, not the commit that was reviewed."
                )
            ]
        commit = fetch(f"/repos/{repo}/commits/{digest}")
        if not isinstance(commit, dict) or commit.get("sha") != digest:
            return [f"{name}: {digest} is not a commit of {repo}"]
        return []
    if name in UNTAGGED:
        return [f"{name}: carries version {label} and is also listed as untagged"]
    tagged = commit_for_tag(repo, label)
    if tagged is None:
        return [f"{name}: {repo} tag {label} does not resolve to a commit"]
    if tagged != digest:
        return [
            (
                f"{name}: the table says {label} is\n"
                f"  {digest}\n"
                f"but {repo} says {label} is\n"
                f"  {tagged}"
            )
        ]
    return []


def self_test() -> int:
    cases = [
        ("someone/action", "v3", ["is not a version"]),
        ("someone/action", "latest", ["is not a version"]),
        ("someone/action", "stable toolchain action", ["is not a version"]),
    ]
    for name, label, expected in cases:
        failures = check(name, "0" * 40, label)
        if not failures or expected[0] not in failures[0]:
            print(
                f"self-test: `{label}` was accepted as a checkable version",
                file=sys.stderr,
            )
            return 1
    for label in ("v1.0.5", "v0.24.0", "v4.2.2"):
        if not EXACT_VERSION.match(label):
            print(f"self-test: `{label}` was refused as a version", file=sys.stderr)
            return 1
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--best-effort",
        action="store_true",
        help="skip unavailable API responses locally and still fail on mismatched pins",
    )
    arguments = parser.parse_args()

    if self_test() != 0:
        return 1

    failures: list[str] = []
    incomplete = False
    for name, (digest, label) in sorted(PINS.items()):
        try:
            failures.extend(check(name, digest, label))
        except (Refused, urllib.error.URLError, TimeoutError) as error:
            if arguments.best_effort:
                print(f"not checked: {name} could not be read ({error})")
                incomplete = True
                continue
            print(
                f"{name}: could not read the GitHub API ({error}). This is the "
                f"only check that can see an untrue pin, so it fails rather than "
                f"passes when it cannot run.",
                file=sys.stderr,
            )
            return 1

    if failures:
        for failure in failures:
            print(failure, file=sys.stderr)
        return 1
    if incomplete:
        return 0
    exact = sum(1 for _, label in PINS.values() if EXACT_VERSION.match(label))
    print(
        f"{exact} action pins are the commit their version tag names upstream, "
        f"and {len(UNTAGGED)} publishes no version tags and is recorded as such"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
