"""Bake the decor catalogue into prefab references and the build toolbar."""
import argparse
import json
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
ASSETS = HERE.parent / "assets"
VALLEY = ASSETS / "valley"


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
    if item.get("light"):
        components["sindri.light2d"] = dict(enabled=True, color=[1, .54, .19, 1],
            intensity=2.1, radius=3.4, height=1, falloff=1.5, shadows=False)
    root = entity("decor-" + key, components, item["size"])
    entities = [root]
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


def build(check=False):
    outputs = {}
    entries = json.loads((HERE / "catalog.json").read_text())
    for area in ("garden", "cabin"):
        if not any(item["where"] in (area, "both") for item in entries):
            raise ValueError("no items for " + area)
    exports, rows, props, ui = [], [], {}, []
    for item in entries:
        key = item["id"]
        field = "piece_" + key
        if not re.fullmatch("[a-z][a-z0-9_]*", key) or field in props:
            raise ValueError(key)
        if item["where"] not in ("garden", "cabin", "both") or item.get("turn", "mirror") not in ("mirror", "ground", "fence"):
            raise ValueError(key)
        if item["width"] not in (1, 2) or item["size"] <= 0:
            raise ValueError("invalid footprint or size for " + key)
        texture = item.get("texture", "valley/home.png#" + key)
        image, _, frame = texture.partition("#")
        if not (ASSETS / image).is_file():
            raise ValueError("missing texture " + image)
        if frame:
            sheet = json.loads((ASSETS / image).with_suffix(".sheet").read_text())
            if frame not in sheet.get("sprites", {}) and frame not in sheet.get("grid", {}).get("names", []):
                raise ValueError("unknown sprite " + texture)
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
    script = VALLEY / "decor.decay"
    code = script.read_text()
    body = "\n".join(exports + ["", "    fn catalog() {"] + rows + ["    }"])
    outputs[script] = (code.split("// BEGIN catalogue")[0] + "// BEGIN catalogue\n" +
                      body + "\n    // END catalogue" + code.split("// END catalogue")[1])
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
    scene = ASSETS / "valley.scene"
    text = re.sub(r'^  \{"id": "build-.*\},\n', '', scene.read_text(), flags=re.M)
    anchor = '  {"id": "compass",'
    if text.count(anchor) != 1:
        raise ValueError("missing compass anchor")
    outputs[scene] = text.replace(anchor, "".join("  " + json.dumps(e) + ",\n" for e in ui) + anchor)
    for path, data in outputs.items():
        if path.exists() and path.read_text() == data:
            continue
        if check:
            raise SystemExit(f"stale {path.name}, run catalog.py")
        path.write_text(data)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="verify generated files without writing")
    build(parser.parse_args().check)
