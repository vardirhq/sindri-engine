"""Replace generated entities in a scene file and leave the rest untouched.

Bellwater's scene is authored with one entity per line. The editor saves the
indented canonical layout. Both work here: every entity the generator does not
own keeps its exact text, and new entities follow the layout around them.
"""

import json
import re

_SPACE = re.compile(r"\s*")
_DECODER = json.JSONDecoder()


def _skip(text, index):
    return _SPACE.match(text, index).end()


def _entities(text):
    """Find the entities array: its bounds and each entity's text span."""
    index = _skip(text, 0)
    if text[index:index + 1] != "{":
        raise ValueError("the scene is not a JSON object")
    index = _skip(text, index + 1)
    while text[index:index + 1] not in ("}", ""):
        key, index = _DECODER.raw_decode(text, index)
        index = _skip(text, index)
        if text[index:index + 1] != ":":
            raise ValueError("the scene is not valid JSON")
        index = _skip(text, index + 1)
        if key == "entities":
            if text[index:index + 1] != "[":
                raise ValueError("the scene's entities are not a list")
            start = index + 1
            spans = []
            index = _skip(text, start)
            while text[index:index + 1] != "]":
                value, end = _DECODER.raw_decode(text, index)
                spans.append((index, end, value))
                index = _skip(text, end)
                if text[index:index + 1] == ",":
                    index = _skip(text, index + 1)
                elif text[index:index + 1] != "]":
                    raise ValueError("the scene's entities are not valid JSON")
            return start, index, spans
        _, index = _DECODER.raw_decode(text, index)
        index = _skip(text, index)
        if text[index:index + 1] == ",":
            index = _skip(text, index + 1)
    raise ValueError("the scene has no entities list")


def pretty(value, level=0):
    """Indent like the editor: two spaces, short arrays of numbers on one line."""
    pad, end = "  " * (level + 1), "  " * level
    if isinstance(value, dict) and value:
        rows = (pad + json.dumps(k) + ": " + pretty(v, level + 1) for k, v in value.items())
        return "{\n" + ",\n".join(rows) + "\n" + end + "}"
    if isinstance(value, list) and value:
        if any(isinstance(v, (dict, list)) for v in value):
            return "[\n" + ",\n".join(pad + pretty(v, level + 1) for v in value) + "\n" + end + "]"
        return "[" + ", ".join(json.dumps(v) for v in value) + "]"
    return json.dumps(value)


def entities(text):
    """The parsed entities, in file order."""
    return [value for _, _, value in _entities(text)[2]]


def replace(text, prefix, generated, before):
    """Swap every entity whose ID starts with prefix for generated ones.

    The new entities go just before the entity with ID `before`.
    """
    start, close, spans = _entities(text)
    kept = [(a, b, value) for a, b, value in spans
            if not str(value.get("id", "")).startswith(prefix)]
    ids = [value.get("id") for _, _, value in kept] + [e["id"] for e in generated]
    duplicates = sorted({i for i in ids if ids.count(i) > 1})
    if duplicates:
        raise ValueError("duplicate scene IDs: " + ", ".join(map(str, duplicates)))
    anchors = [n for n, (_, _, value) in enumerate(kept) if value.get("id") == before]
    if len(anchors) != 1:
        raise ValueError(f"the scene needs exactly one entity with ID {before!r}")
    anchor = anchors[0]
    # Reuse the whitespace that is already there, whichever layout it is.
    lead = text[start:spans[0][0]] if spans else "\n  "
    sep = text[spans[0][1]:spans[1][0]] if len(spans) > 1 else "," + lead
    trail = text[spans[-1][1]:close] if spans else "\n"
    a, b, _ = kept[anchor]
    indented = "\n" in text[a:b]
    indent = lead.rsplit("\n", 1)[-1]
    if indented:
        new = [pretty(e).replace("\n", "\n" + indent) for e in generated]
    else:
        new = [json.dumps(e) for e in generated]
    pieces = [text[a:b] for a, b, _ in kept]
    pieces[anchor:anchor] = new
    return text[:start] + lead + sep.join(pieces) + trail + text[close:]


def _normal(text):
    document = json.loads(text)
    # The editor saves entities sorted by ID, so their order carries no meaning.
    document["entities"] = sorted(document.get("entities", []), key=lambda e: str(e.get("id")))
    return document


def same(left, right):
    """True when two scene texts hold the same data, whatever their layout or order."""
    return _normal(left) == _normal(right)
