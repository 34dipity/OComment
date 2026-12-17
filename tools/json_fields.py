import json


def decode_json(text: str | bytes, origin: str) -> object:
    def unique(pairs: list[tuple[str, object]]) -> dict[str, object]:
        fields: dict[str, object] = {}
        for key, value in pairs:
            if key in fields:
                message = f"{origin}: duplicate JSON field {key!r}"
                raise ValueError(message)
            fields[key] = value
        return fields

    return json.loads(text, object_pairs_hook=unique)
