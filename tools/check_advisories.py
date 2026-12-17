"""Hold both lockfiles to a ledger of advisories somebody decided about.

GitHub raises Dependabot alerts on this repository and they are worth having,
but they answer a different question than a gate does. An alert arrives after a
change is merged, and it can be triaged away: both `qs` advisories here had
been raised and auto-dismissed as low-impact development dependencies, so a run
asking for *open* alerts saw none while the lockfile still carried them. The
fixed version had been permitted by the declared range the whole time.

So this asks OSV, which aggregates RustSec and the GitHub Advisory Database,
about every version in `rust/Cargo.lock` and `editors/vscode/package-lock.json`,
and holds the answer to a ledger below. Two ways to fail, because a list that
only grows is one that ends up describing a repository that no longer exists:

  * an advisory nobody has written down -- somebody has to decide about it
  * a ledger entry OSV no longer reports -- the reason for it is gone, and an
    entry kept past its reason is an exemption nobody is reading

No advisory is classified automatically. OSV does not carry RustSec's
`informational` flag, and the difference between "unmaintained" and "exploitable
tomorrow" is a judgement about this project rather than a field to read. Every
entry therefore carries the argument for itself.

    python3 tools/check_advisories.py
    python3 tools/check_advisories.py --best-effort   # local use only
"""

from __future__ import annotations

import argparse
import json
import pathlib
import sys
import tomllib
import urllib.error
import urllib.request
from http import HTTPStatus
from http.client import HTTPException
from typing import TYPE_CHECKING

if TYPE_CHECKING or __package__:
    from .json_fields import decode_json
else:
    from json_fields import decode_json

ROOT = pathlib.Path(__file__).resolve().parents[1]
OSV = "https://api.osv.dev/v1/querybatch"
MAX_BATCH_PAGES = 10

Package = tuple[str, str]
Affected = dict[str, set[Package]]

ACCEPTED: dict[str, tuple[Package, str]] = {
    "RUSTSEC-2025-0141": (
        ("crates.io", "bincode"),
        (
            "Unmaintained, not a vulnerability. Reached through `wasmtime-environ`, "
            "which this crate uses to read component-model metadata and never to "
            "execute anything. Replacing it means replacing that dependency, which "
            "is a change to how plugins are parsed rather than a patch."
        ),
    ),
    "RUSTSEC-2025-0057": (
        ("crates.io", "fxhash"),
        (
            "Unmaintained, not a vulnerability. Used only by the vendored "
            "`wasm_component_layer` and `wasm_runtime_layer` under "
            "`rust/ocomment/src/runtime/`, which is kept close to upstream on "
            "purpose; swapping the hasher there is a divergence with no security "
            "argument behind it."
        ),
    ),
    "RUSTSEC-2024-0436": (
        ("crates.io", "paste"),
        (
            "Unmaintained, not a vulnerability. A proc-macro reached through "
            "`wasmi_core`, so it runs at build time and ships nothing."
        ),
    ),
}


class InvalidLockError(ValueError):
    @classmethod
    def npm_entry(cls, field: str, path: str) -> InvalidLockError:
        return cls(f"package-lock.json has an invalid {field} for {path}")


class InvalidResponseError(ValueError):
    def __init__(self, message: str, found: Affected | None = None) -> None:
        super().__init__(message)
        self.found = {} if found is None else found


class UnavailableError(Exception):
    def __init__(self, error: OSError, found: Affected) -> None:
        super().__init__(str(error))
        self.found = found
        self.temporary = (
            not isinstance(error, urllib.error.HTTPError)
            or error.code in {HTTPStatus.REQUEST_TIMEOUT, HTTPStatus.TOO_MANY_REQUESTS}
            or error.code >= HTTPStatus.INTERNAL_SERVER_ERROR
        )


def crates() -> list[tuple[str, str, str]]:
    lock = tomllib.loads((ROOT / "rust/Cargo.lock").read_text(encoding="utf-8"))
    packages = lock.get("package")
    if not isinstance(packages, list):
        message = "Cargo.lock has no package list"
        raise InvalidLockError(message)
    found = []
    for package in packages:
        if not isinstance(package, dict):
            message = "Cargo.lock has an invalid package"
            raise InvalidLockError(message)
        if "source" not in package:
            continue
        name = package.get("name")
        version = package.get("version")
        if not isinstance(name, str) or not name.strip():
            message = "Cargo.lock has an invalid crate name"
            raise InvalidLockError(message)
        if not isinstance(version, str) or not version.strip():
            message = f"Cargo.lock has an invalid version for {name}"
            raise InvalidLockError(message)
        found.append(("crates.io", name, version))
    return found


def npm_packages() -> list[tuple[str, str, str]]:
    lock = decode_json(
        (ROOT / "editors/vscode/package-lock.json").read_text(encoding="utf-8"), "package-lock.json"
    )
    packages = lock.get("packages") if isinstance(lock, dict) else None
    if not isinstance(packages, dict):
        message = "package-lock.json has no package map"
        raise InvalidLockError(message)
    found = []
    for path, meta in packages.items():
        if not path:
            continue
        if not isinstance(meta, dict):
            raise InvalidLockError.npm_entry("record", path)
        if meta.get("link") is True:
            target = meta.get("resolved")
            record = packages.get(target) if isinstance(target, str) and target else None
            if not isinstance(record, dict) or record.get("link") is True:
                raise InvalidLockError.npm_entry("link", path)
            continue
        name = meta.get("name", path.rsplit("node_modules/", 1)[-1])
        version = meta.get("version")
        if not isinstance(name, str) or not name.strip():
            raise InvalidLockError.npm_entry("name", path)
        if not isinstance(version, str) or not version.strip():
            raise InvalidLockError.npm_entry("version", path)
        if "node_modules" in path.split("/"):
            archive = f"{name.rsplit('/', 1)[-1]}-{version}.tgz"
            if meta.get("resolved") != f"https://registry.npmjs.org/{name}/-/{archive}":
                raise InvalidLockError.npm_entry("resolved", path)
        found.append(("npm", name, version))
    return found


def result_page(result: object) -> tuple[list[str], str]:
    if not isinstance(result, dict) or "error" in result:
        message = "OSV returned an invalid package result"
        raise InvalidResponseError(message)
    vulnerabilities = result.get("vulns", [])
    if not isinstance(vulnerabilities, list):
        message = "OSV returned an invalid vulnerability list"
        raise InvalidResponseError(message)
    identifiers = []
    for item in vulnerabilities:
        identifier = item.get("id") if isinstance(item, dict) else None
        if not isinstance(identifier, str) or not identifier.strip():
            message = "OSV returned an invalid advisory identifier"
            raise InvalidResponseError(message)
        identifiers.append(identifier)
    token = result.get("next_page_token", "")
    if not isinstance(token, str):
        message = "OSV returned an invalid continuation token"
        raise InvalidResponseError(message)
    return identifiers, token


def batch_results(document: object, count: int) -> list[tuple[list[str], str]]:
    if not isinstance(document, dict) or "error" in document:
        message = "OSV returned an invalid batch"
        raise InvalidResponseError(message)
    results = document.get("results")
    if not isinstance(results, list) or len(results) != count:
        message = f"OSV must return exactly {count} package results"
        raise InvalidResponseError(message)
    return [result_page(result) for result in results]


def fetch_page(queries: list[dict[str, object]]) -> list[tuple[list[str], str]]:
    request = urllib.request.Request(
        OSV,
        data=json.dumps({"queries": queries}).encode("utf-8"),
        headers={"Content-Type": "application/json"},
    )
    with urllib.request.urlopen(request, timeout=60) as response:
        return batch_results(decode_json(response.read(), "OSV"), len(queries))


def advisories(packages: list[tuple[str, str, str]]) -> Affected:
    queries: list[dict[str, object]] = [
        {"package": {"name": name, "ecosystem": ecosystem}, "version": version}
        for ecosystem, name, version in packages
    ]
    pending = list(range(len(packages)))
    seen: set[tuple[int, str]] = set()
    found: Affected = {}
    pages = 0
    while pending:
        if pages >= MAX_BATCH_PAGES:
            message = f"OSV exceeded the page limit of {MAX_BATCH_PAGES}"
            raise InvalidResponseError(message, found)
        pages += 1
        try:
            results = fetch_page([queries[index] for index in pending])
        except (ValueError, HTTPException) as error:
            raise InvalidResponseError(str(error), found) from error
        except (urllib.error.URLError, TimeoutError) as error:
            if isinstance(error, urllib.error.HTTPError):
                error.close()
            raise UnavailableError(error, found) from error
        following = []
        for index, (identifiers, token) in zip(pending, results, strict=True):
            ecosystem, name, _ = packages[index]
            for identifier in identifiers:
                found.setdefault(identifier, set()).add((ecosystem, name))
            if token:
                if (index, token) in seen:
                    message = "OSV repeated a continuation token"
                    raise InvalidResponseError(message, found)
                seen.add((index, token))
                queries[index]["page_token"] = token
                following.append(index)
        pending = following
    return found


def reported_failures(found: Affected) -> list[str]:
    failures = []
    for identifier, packages in sorted(found.items()):
        names = ", ".join(f"{system}:{name}" for system, name in sorted(packages))
        if identifier not in ACCEPTED:
            failures.append(
                f"{identifier} is reported against {names} and "
                f"is not in the ledger. Fix it, or write down why it is accepted."
            )
            continue
        package, _ = ACCEPTED[identifier]
        if packages != {package}:
            failures.append(
                f"{identifier} is accepted here for `{package[0]}:{package[1]}` and OSV now "
                f"reports it against {names}"
            )
    return failures


def judge(found: Affected) -> list[str]:
    failures = reported_failures(found)
    for identifier, (package, _) in sorted(ACCEPTED.items()):
        if identifier not in found:
            failures.append(
                f"{identifier} ({package[0]}:{package[1]}) is in the ledger and OSV no longer "
                f"reports it. Remove the entry: an exemption kept past its reason "
                f"is one nobody is reading."
            )
    return failures


def self_test() -> int:
    unknown = judge({"GHSA-nobody-wrote-this": {("npm", "somewhere")}})
    if not any("not in the ledger" in failure for failure in unknown):
        print("self-test: an unrecorded advisory was accepted", file=sys.stderr)
        return 1
    stale = judge({})
    if len(stale) != len(ACCEPTED):
        print("self-test: a ledger entry OSV no longer reports was kept", file=sys.stderr)
        return 1
    moved = judge({next(iter(ACCEPTED)): {("crates.io", "a-different-crate")}})
    if not any("now reports it against" in failure for failure in moved):
        print("self-test: an entry excused a package it is not about", file=sys.stderr)
        return 1
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--best-effort",
        action="store_true",
        help="allow temporary outages when no failure is known (local checks only)",
    )
    arguments = parser.parse_args()

    if self_test() != 0:
        return 1

    try:
        packages = crates() + npm_packages()
    except tomllib.TOMLDecodeError as error:
        print(f"invalid Cargo.lock ({error})", file=sys.stderr)
        return 1
    except json.JSONDecodeError as error:
        print(f"invalid package-lock.json ({error})", file=sys.stderr)
        return 1
    except (OSError, ValueError) as error:
        print(f"cannot read locked packages ({error})", file=sys.stderr)
        return 1
    return check_packages(packages, best_effort=arguments.best_effort)


def check_packages(packages: list[tuple[str, str, str]], *, best_effort: bool) -> int:
    try:
        found = advisories(packages)
    except InvalidResponseError as error:
        for failure in reported_failures(error.found):
            print(failure, file=sys.stderr)
        print(f"invalid OSV response ({error})", file=sys.stderr)
        return 1
    except UnavailableError as error:
        failures = reported_failures(error.found)
        for failure in failures:
            print(failure, file=sys.stderr)
        if best_effort and error.temporary and not failures:
            print(f"not checked: OSV could not be read ({error})")
            return 0
        print(
            f"could not read OSV ({error}). A dependency gate that passes when it "
            f"cannot run is not a gate.",
            file=sys.stderr,
        )
        return 1

    failures = judge(found)
    if failures:
        for failure in failures:
            print(failure, file=sys.stderr)
        return 1
    print(
        f"{len(packages)} pinned versions carry {len(found)} advisories, "
        f"every one of them written down"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
