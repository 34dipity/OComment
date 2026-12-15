from collections.abc import Iterable

SampleKey = str | tuple[str, str]


def sample_keys(
    table: dict, tier: str, keys: Iterable[SampleKey]
) -> list[SampleKey]:
    variants = {key[0] for key in keys if isinstance(key, tuple)}
    survey = table[f"{tier}_by_language"]
    result: list[SampleKey] = []
    seen: set[str] = set()
    for marker in table[tier]:
        if marker in seen:
            raise ValueError(f"duplicate marker {marker!r} in {tier}")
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
