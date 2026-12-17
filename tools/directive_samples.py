import json
from collections.abc import Iterable, Mapping
from typing import Any

SampleKey = str | tuple[str, str]

NIX_SHELL_INTERPRETERS = {
    "shell": "bash",
    "python": "python3",
    "perl": "perl",
    "ruby": "ruby",
    "r": "Rscript",
    "fish": "fish",
    "nushell": "nu",
    "powershell": "pwsh",
}


def scan_report(data: str | bytes) -> list[dict[str, Any]]:
    match json.loads(data):
        case {"files": [{"report": {"valid": True, "comments": list() as comments}}]}:
            if all(isinstance(item, dict) for item in comments):
                return comments
    message = "Expected one valid scan report for a directive sample"
    raise ValueError(message)


def marker_names(value: object, where: str) -> list[str]:
    if isinstance(value, list) and all(isinstance(name, str) for name in value):
        return value
    message = f"{where} must be a list of marker names"
    raise TypeError(message)


def sample_keys(
    table: Mapping[str, object], tier: str, keys: Iterable[SampleKey]
) -> list[SampleKey]:
    variants = {key[0] for key in keys if isinstance(key, tuple)}
    section = f"{tier}_by_language"
    entries = table.get(section)
    if not isinstance(entries, dict):
        message = f"{section} must be a table"
        raise TypeError(message)
    survey = {
        language: marker_names(names, f"{section}.{language}")
        for language, names in entries.items()
    }
    result: list[SampleKey] = []
    seen: set[str] = set()
    for marker in marker_names(table.get(tier), tier):
        if marker in seen:
            message = f"duplicate marker {marker!r} in {tier}"
            raise ValueError(message)
        seen.add(marker)
        if marker in variants:
            result.extend(
                (marker, language)
                for language, names in survey.items()
                if marker in names
            )
        else:
            result.append(marker)
    return result
