"""Bake the decor catalogue into prefab references and the build toolbar. Python 3.10+."""
import argparse
import json
import math
import re
from pathlib import Path

import scene_text
import terrain

HERE = Path(__file__).resolve().parent
ASSETS = HERE.parent / "assets"
VALLEY = ASSETS / "valley"
SCENE = ASSETS / "valley.scene"
SCRIPT = VALLEY / "decor.decay"
PREFIX = "build-"
REQUIRED = {"id": str, "name": str, "where": str, "size": (int, float), "width": int}
OPTIONAL = {"texture": str, "offset": (int, float), "turn": str, "solid": bool, "light": bool, "model": str, "cascade": bool}
CHOICES = {"where": ("garden", "cabin", "both"), "turn": ("mirror", "ground", "fence"), "width": (1, 2)}


def validate(entries):
    """Reject a bad entry with a message that names it and says what to fix."""
    if not isinstance(entries, list):
        raise ValueError("catalog.json must contain a list")
    seen = set()
    for number, item in enumerate(entries, 1):
        label = f"catalog.json entry {number}"
        if not isinstance(item, dict):
            raise ValueError(f"{label}: expected an object, got {item!r}")
        if isinstance(item.get("id"), str):
            label += f" ({item['id']})"
        missing = [key for key in REQUIRED if key not in item]
        if missing:
            raise ValueError(f"{label}: missing {', '.join(missing)}")
        unknown = sorted(item.keys() - REQUIRED.keys() - OPTIONAL.keys())
        if unknown:
            raise ValueError(f"{label}: unknown field {', '.join(unknown)}; "
                             f"allowed: {', '.join([*REQUIRED, *OPTIONAL])}")
        for key, value in item.items():
            kind = REQUIRED.get(key) or OPTIONAL[key]
            numeric = kind in (int, (int, float))
            if not isinstance(value, kind) or (numeric and isinstance(value, bool)):
                raise ValueError(f"{label}: {key} has the wrong type, got {value!r}")
            if key in CHOICES and value not in CHOICES[key]:
                raise ValueError(f"{label}: {key} must be one of {', '.join(map(str, CHOICES[key]))}")
        if not re.fullmatch("[a-z][a-z0-9_]*", item["id"]):
            raise ValueError(f"{label}: id must be lowercase letters, digits and underscores, "
                             "starting with a letter")
        if item["id"] in seen:
            raise ValueError(f"{label}: id is used twice")
        seen.add(item["id"])
        if not (math.isfinite(item["size"]) and item["size"] > 0):
            raise ValueError(f"{label}: size must be a positive number")
        if item.get("cascade") or "model" in item:
            if item.get("turn") != "ground" or (item.get("cascade") and "model" in item):
                raise ValueError(f"{label}: use ground turns and one 3D source")
            if "model" in item and not (ASSETS / item["model"]).is_file():
                raise ValueError(f"{label}: missing model {item['model']}")
        texture = item.get("texture", "valley/home.png#" + item["id"])
        image, _, frame = texture.partition("#")
        if not (ASSETS / image).is_file():
            raise ValueError(f"{label}: missing texture assets/{image}")
        if frame:
            sheet_path = (ASSETS / image).with_suffix(".sheet")
            if not sheet_path.is_file():
                raise ValueError(f"{label}: {texture} names a frame but assets/{image} has no .sheet")
            sheet = json.loads(sheet_path.read_text())
            if frame not in sheet.get("sprites", {}) and frame not in sheet.get("grid", {}).get("names", []):
                raise ValueError(f"{label}: {sheet_path.name} has no sprite named {frame!r}")
    for area in ("garden", "cabin"):
        if not any(item["where"] in (area, "both") for item in entries):
            raise ValueError(f"catalog.json needs at least one piece for the {area}")


def entity(key, components, size=1):
    return dict(id=key, name=key, transform_3d=dict(position=[0, 0, 0],
                scale=[size, size, 1], rotation=[0, 0, 0, 1]), components=components)


def prefab(item):
    key = item["id"]
    turn = item.get("turn", "mirror")
    sprite = dict(texture=item.get("texture", "valley/home.png#" + key),
                  offset=[0, item.get("offset", 0)], billboard=turn == "mirror",
                  layer=2 if turn == "ground" else 5, tint=[1, 1, 1, 1])
    components = {"sindri.sprite": sprite}
    if "model" in item:
        components = {"sindri.model": {"asset": item["model"]}}
    if item.get("light"):
        components["sindri.light2d"] = dict(enabled=True, color=[1, .54, .19, 1],
            intensity=2.1, radius=3.4, height=1, falloff=1.5, shadows=False)
    root = entity("decor-" + key, components, item["size"])
    entities = [root]
    if "model" in item or item.get("cascade"):
        root["transform_3d"]["scale"][2] = item["size"]
    if item.get("cascade"):
        root["components"] = {}
        for part in terrain.cascade(key, 0, 1.35, 1.25, .88):
            part["parent"] = root["id"]
            pos = part["transform_3d"]["position"]
            pos[1] -= 2.0
            pos[2] += .69
            entities.append(part)
    if turn == "fence":
        # Turn the upright plane around its post, keeping its feet grounded.
        board = entity("rail", components)
        board["parent"] = root["id"]
        board["transform_3d"]["rotation"] = [.70710678, 0, 0, .70710678]
        root["components"] = {}
        root["transform_3d"]["scale"][2] = item["size"]
        entities.append(board)
    root["components"]["sindri.tags"] = {"tags": ["home-piece"]}
    if item.get("solid"):
        root["components"]["sindri.tags"]["tags"].append("home-solid")
    return dict(format_version=1, metadata={"name": key}, entities=entities)


def plan(entries, scene, script):
    """Return {path: text} for every generated file, given the current scene and script."""
    validate(entries)
    outputs = {}
    exports, rows, props, ui = [], [], {}, []
    for item in entries:
        key = item["id"]
        field = "piece_" + key
        path = "valley/" + key + ".prefab"
        props[field] = path
        exports.append(f"    @export let {field}: Prefab;")
        values = [key, item["name"], item["where"], item["width"], item.get("turn", "mirror")]
        args = ", ".join(k + ": " + json.dumps(v) for k, v in zip(("key", "title", "area", "width", "turn"), values))
        rows.append(f"        this.items.push(Piece({args}, model: this.{field}));")
        outputs[ASSETS / path] = json.dumps(prefab(item), indent=2) + "\n"
        ui.append(entity("build-icon-" + key, {"sindri.ui.image": dict(
            anchor="center", layer=112, texture=item.get("texture", "valley/home.png#" + key))}, .01))
    # Decay exports prefab assets individually so the exporter can bundle them.
    if script.count("// BEGIN catalogue") != 1 or script.count("// END catalogue") != 1:
        raise ValueError("decor.decay needs one '// BEGIN catalogue' and one '// END catalogue' line")
    body = "\n".join(exports + ["", "    fn catalog() {"] + rows + ["    }"])
    outputs[SCRIPT] = (script.split("// BEGIN catalogue")[0] + "// BEGIN catalogue\n" +
                       body + "\n    // END catalogue" + script.split("// END catalogue")[1])
    ui.insert(0, entity("build-controller", {"sindri.script": dict(
        source="valley/decor.decay", script="Decor", properties=props)}))
    ui.append(entity("build-plot", {"sindri.sprite": dict(texture="valley/falloff.png",
        shader="valley/plot.wgsl", layer=3, unlit=True, tint=[1, 1, 1, 1])}))
    for name in ["hammer", "confirm", "rotate", "move", "remove", "close", "prev", "next", "frame"]:
        c = {"sindri.ui.image": dict(anchor="center", layer=110,
             texture="valley/tools.png#" + name, tint=[1, 1, 1, 1])}
        if name != "frame":
            c["sindri.ui.button"] = dict(label=name.title(), autofocus=False, disabled=False)
        ui.append(entity("build-" + name, c, .01))
    ui.append(entity("build-label", {"sindri.ui.text": dict(anchor="center",
        color=[1, .91, .62, 1], font="fonts/Inter.ttf", font_size=.055, line_height=.068,
        layer=115, text="", bold=True, line_align="center",
        shadow=dict(offset=[0, -.004], color=[0, 0, 0, 1], softness=.004))}))
    outputs[SCENE] = scene_text.replace(scene, PREFIX, ui, before="compass")
    return outputs


def stale(path, data):
    """Whether path differs from data. JSON files compare by content, not layout."""
    if not path.exists():
        return True
    current = path.read_text()
    if path.suffix == ".scene":
        return not scene_text.same(current, data)
    if path.suffix == ".prefab":
        return json.loads(current) != json.loads(data)
    return current != data


def build(check=False):
    entries = json.loads((HERE / "catalog.json").read_text())
    outputs = plan(entries, SCENE.read_text(), SCRIPT.read_text())
    changed = [path for path, data in outputs.items() if stale(path, data)]
    if changed and check:
        names = ", ".join(path.relative_to(ASSETS).as_posix() for path in changed)
        raise ValueError(f"stale {names}, run python3 games/lamplighter/valley/catalog.py")
    for path in changed:
        path.write_text(outputs[path])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="verify generated files without writing")
    try:
        build(parser.parse_args().check)
    except (ValueError, json.JSONDecodeError) as error:
        parser.error(str(error))
