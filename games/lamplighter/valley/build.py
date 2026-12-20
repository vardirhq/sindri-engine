"""Build the wayfinding lights in valley.scene from routes.json. Python 3.10+."""

import argparse
import copy
import json
import math
import re
from pathlib import Path

import scene_text

HERE = Path(__file__).resolve().parent
SCENE = HERE.parent / "assets/valley.scene"
KEEPER = HERE.parent / "assets/valley/keeper.decay"
PREFIX = "route-"
# The Keeper's walking limits, declared once as constants in keeper.decay.
LIMITS = ("VALLEY_WEST", "VALLEY_EAST", "VALLEY_SOUTH", "VALLEY_NORTH",
          "BROOK_SOUTH", "BROOK_NORTH", "WEST_BRIDGE", "EAST_BRIDGE", "DECK_HALF_WIDTH",
          "SHELF_SOUTH", "SHELF_WEST", "SHELF_EAST", "TERRACE_SOUTH", "TERRACE_EAST")


def limits(source=None):
    """Read the walking limits from keeper.decay, so both agree by construction."""
    source = KEEPER.read_text() if source is None else source
    found = {name: float(value) for name, value in re.findall(
        r"^const ([A-Z_]+): number = (-?\d+(?:\.\d+)?);", source, re.M)}
    missing = [name for name in LIMITS if name not in found]
    if missing:
        raise ValueError("keeper.decay no longer declares " + ", ".join(missing) +
                         "; update LIMITS and walkable() in build.py")
    return found


def walkable(x, y, c):
    """Mirror of the outdoor movement rules in Keeper.update."""
    if not (c["VALLEY_WEST"] <= x <= c["VALLEY_EAST"] and c["VALLEY_SOUTH"] <= y <= c["VALLEY_NORTH"]):
        return False
    if (c["BROOK_SOUTH"] < y < c["BROOK_NORTH"] and
            min(abs(x - c["WEST_BRIDGE"]), abs(x - c["EAST_BRIDGE"])) > c["DECK_HALF_WIDTH"]):
        return False
    if y > c["SHELF_SOUTH"] and not c["SHELF_WEST"] <= x <= c["SHELF_EAST"]:
        return False
    return not (y > c["TERRACE_SOUTH"] and x > c["TERRACE_EAST"])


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


def generate(base, routes, bounds):
    # A lit destination can start another route. Require parents first so a
    # typo or a cycle cannot silently leave a whole branch unreachable.
    if not isinstance(routes, list):
        raise ValueError("routes.json must contain a list")
    for key in ("willow-star", "waylamp-0"):
        if key not in base:
            raise ValueError(f"the scene has no {key!r} entity to build from")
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
            for i in range(101):
                x, y = [u + (v - u) * i / 100 for u, v in zip(a, b)]
                if not walkable(x, y, bounds):
                    raise ValueError(f"{name}: blocked near ({x:.2f}, {y:.2f}), add a via point")
        start = source if source == "willow-star" else PREFIX + source
        target = PREFIX + name
        lamp = copy.deepcopy(base["waylamp-0"])
        lamp["id"] = lamp["name"] = target
        lamp["transform_3d"]["position"] = [*end, 0.97]
        components = lamp["components"]
        components.pop("sindri.tags", None)  # The cabin only controls its own lamps.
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


def build(text, routes, bounds=None):
    """Return the scene text with the route entities rebuilt from routes."""
    bounds = limits() if bounds is None else bounds
    base = {e["id"]: e for e in scene_text.entities(text) if not e["id"].startswith(PREFIX)}
    generated = list(generate(base, routes, bounds))
    result = scene_text.replace(text, PREFIX, generated, before="willow-star")
    # Formatting alone is never a reason to rewrite: the editor may own it.
    return text if scene_text.same(result, text) else result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="fail if the scene needs rebuilding")
    args = parser.parse_args()
    original = SCENE.read_text()
    try:
        result = build(original, json.loads((HERE / "routes.json").read_text()))
    except (ValueError, KeyError, TypeError) as error:
        parser.error(f"{type(error).__name__}: {error}" if not isinstance(error, ValueError) else str(error))
    if result != original:
        if args.check:
            parser.error("stale routes, run python3 games/lamplighter/valley/build.py")
        SCENE.write_text(result)
