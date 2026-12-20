"""Build the wayfinding lights in valley.scene from routes.json. Python 3.10+."""

import argparse
import copy
import json
import math
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCENE = HERE.parent / "assets/valley.scene"
PREFIX = "route-"


def point(value):
    if not (isinstance(value, list) and len(value) == 2 and
            all(type(v) in (int, float) and math.isfinite(v) for v in value)):
        raise ValueError(f"expected [x, y], got {value!r}")
    return value


def markers(points):
    """Space the pulses evenly, carrying distance around corners."""
    distance = 0
    next_mark = 0.8
    for a, b in zip(points, points[1:]):
        length = math.dist(a, b)
        if not 0 < length <= 64:
            raise ValueError(f"invalid segment {a} to {b}")
        while next_mark < distance + length:
            t = (next_mark - distance) / length
            xy = [round(x + (y - x) * t, 3) for x, y in zip(a, b)]
            yield xy, round(next_mark / 4, 3)
            next_mark += 1.1
        distance += length


def generate(base, routes):
    # A lit destination can start another route. Require parents first so a
    # typo or a cycle cannot silently leave a whole branch unreachable.
    if not isinstance(routes, list):
        raise ValueError("routes.json must contain a list")
    # The first spark starts on the path just in front of the shrine.
    x, y, _ = base["willow-star"]["transform_3d"]["position"]
    sources = {"willow-star": [x, round(y - 0.9, 3)]}
    for route in routes:
        if not isinstance(route, dict) or not {"from", "id", "to"} <= route.keys() <= {"from", "id", "to", "via"}:
            raise ValueError(f"expected id, from, to and optional via, got {route!r}")
        name, source = route["id"], route["from"]
        if not isinstance(name, str) or not re.fullmatch("[a-z][a-z0-9-]*", name) or name in sources:
            raise ValueError(f"duplicate or invalid route id {name!r}")
        if not isinstance(source, str) or source not in sources:
            raise ValueError(f"{name}: start at willow-star or an earlier route id")
        via = route.get("via", [])
        if not isinstance(via, list):
            raise ValueError(f"{name}: via must be a list of points")
        end = point(route["to"])
        points = [sources[source], *map(point, via), end]
        for a, b in zip(points, points[1:]):
            # Use the same bank and terrace limits as the Keeper.
            for i in range(101):
                x, y = [u + (v - u) * i / 100 for u, v in zip(a, b)]
                if (not (-12.7 <= x <= 23.45 and -6.7 <= y <= 6.7)
                        or (-0.15 < y < 3.15 and min(abs(x + 9), abs(x - 20)) > 0.86)
                        or (y > 4.8 and not -11.8 <= x <= 0.8)
                        or (y > 5.8 and x > -4.2)):
                    raise ValueError(f"{name}: blocked near ({x:.2f}, {y:.2f}), add a via point")
        start = source if source == "willow-star" else PREFIX + source
        target = PREFIX + name
        lamp = copy.deepcopy(base["waylamp-0"])
        lamp["id"] = lamp["name"] = target
        lamp["transform_3d"]["position"] = [*end, 0.97]
        components = lamp["components"]
        del components["sindri.tags"]  # The cabin only controls its own lamps.
        components["sindri.script"] = {
            "source": "valley/beacon.decay", "script": "Beacon", "properties": {"source": start}}
        yield lamp
        for index, (xy, delay) in enumerate(markers(points)):
            key = f"{target}-spark-{index}"
            yield {"id": key, "name": key,
                   "transform_3d": {"position": [*xy, 0.62], "scale": [0.45, 0.45, 1],
                                    "rotation": [0, 0, 0, 1]},
                   "components": {
                       "sindri.sprite": {"texture": "valley/falloff.png", "layer": 6,
                                         "billboard": True, "unlit": True, "tint": [1, 1, 1, 0],
                                         "shader": "valley/firefly.wgsl"},
                       "sindri.script": {"source": "valley/guide.decay", "script": "Guide",
                                         "properties": {"source": start, "target": target, "delay": delay}}}}
        sources[name] = end


def build(text, routes):
    # Preserve authored terrain and unrelated formatting byte for byte.
    base = {e["id"]: e for e in json.loads(text)["entities"] if not e["id"].startswith(PREFIX)}
    generated = list(generate(base, routes))
    names = [e["id"] for e in generated]
    if len(names) != len(set(names)):
        raise ValueError("route IDs collide with generated spark IDs")
    text = re.sub(r'^  \{"id": "route-.*\},\n', '', text, flags=re.M)
    anchor = '  {"id": "willow-star",'
    if text.count(anchor) != 1 or len(json.loads(text)["entities"]) != len(base):
        raise ValueError("scene formatting changed, refusing to overwrite")
    return text.replace(anchor, ''.join('  ' + json.dumps(e) + ',\n' for e in generated) + anchor)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="fail if the scene needs rebuilding")
    args = parser.parse_args()
    original = SCENE.read_text()
    try:
        result = build(original, json.loads((HERE / "routes.json").read_text()))
    except (ValueError, KeyError) as error:
        parser.error(str(error))
    if result != original:
        if args.check:
            parser.error("stale routes, run build.py without --check")
        SCENE.write_text(result)
