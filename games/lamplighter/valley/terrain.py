"""Build Bellwater's reusable stone models and cascade assemblies."""
import argparse
import json
import math
import re
from pathlib import Path
from tempfile import TemporaryDirectory

import scene_text
from stone import write_model

HERE = Path(__file__).resolve().parent
ASSETS = HERE.parent / "assets"
SCENE = ASSETS / "valley.scene"


def entity(name, position, size, components, pitch=0, yaw=0):
    s, c = math.sin(pitch/2), math.cos(pitch/2)
    a, b = math.sin(yaw/2), math.cos(yaw/2)
    transform = dict(position=list(position), scale=list(size), rotation=[s*b, s*a, c*a, c*b])
    return dict(id="stone-" + name, name="stone-" + name, transform_3d=transform, components=components)


def rock(name, shape, x, y, z, size, degrees):
    return entity(name, (x, y, z), [size]*3, {"sindri.model": {"asset": f"valley/{shape}.glb"}},
                  yaw=math.radians(degrees))


def cascade(id, x, width, height, speed):
    """The spill, its lip and its impact travel together when edited."""
    if not re.fullmatch("[a-z]+", id) or not (0 < width <= 4 and .4 <= height <= 2.5 and 0 < speed <= 3):
        raise ValueError(f"invalid falls: {id}")
    bed = -.69
    lip = rock(id + "-lip", "shelf", x, 2.79, bed, width * 1.25, 0)
    lip["transform_3d"]["scale"][2] = height * 2.83
    yield lip
    for sign in [-1, 1]:
        yield rock(f"{id}-cheek{sign}", "spire", x + sign * width * .72, 2.52,
                   bed, height * (1.18 + sign * .15), sign * 17)
        yield rock(f"{id}-foot{sign}", "skerry", x + sign * width * .64, 1.62,
                   bed - .09, width * .75, sign * 33)
    for name, center, scale, pitch, mode in [
        ("veil", (x, 2, bed + height/2), (width, math.hypot(1.1, height), 1),
         math.atan2(height, 1.1), 0),
        ("pool", (x, 1.45, bed+.04), (width * 1.9, 1.62, 1), 0, 1)
    ]:
        sprite = dict(texture="valley/falloff.png", layer=1, shader="valley/cascade.wgsl",
                      shader_params=[1, speed, mode, x], unlit=True)
        yield entity(id + "-" + name, center, scale, {"sindri.sprite": sprite,
                     "sindri.tags": {"tags": ["brook"]}}, pitch=pitch)


def build(config, scene, folder):
    generated = []
    for key in ("shade", "slate", "rim", "moss"):
        if not re.fullmatch("#[0-9a-fA-F]{6}", config["palette"].get(key, "")):
            raise ValueError(f"palette.{key} needs a #rrggbb color")
    missing = {"shelf", "spire", "skerry"} - config["rocks"].keys()
    if missing:
        raise ValueError(f"missing waterfall rocks: {', '.join(sorted(missing))}")
    for name, recipe in config["rocks"].items():
        if not re.fullmatch("[a-z]+", name) or not 0 <= recipe["moss"] <= 1:
            raise ValueError(f"invalid rock: {name}")
        if not recipe.get("slabs"):
            raise ValueError(f"{name} needs at least one slab")
        for i, slab in enumerate(recipe["slabs"]):
            if (len(slab) != 6 or not all(isinstance(v, (int, float)) and math.isfinite(v)
                                          for v in slab) or min(slab[3:]) <= 0):
                raise ValueError(f"{name} slab {i} needs x, y, z and positive width, depth, height")
        write_model(folder / (name + ".glb"), recipe, config["palette"])
    for index, (shape, x, y, z, size, degrees) in enumerate(config["outcrops"]):
        if shape not in config["rocks"] or size <= 0:
            raise ValueError(f"invalid outcrop {index}")
        generated.append(rock(str(index), shape, x, y, z, size, degrees))
    for fall in config["falls"]:
        generated.extend(cascade(**fall))
    return scene_text.replace(scene, "stone-", generated, "banks")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        scene = SCENE.read_text()
        result = build(json.loads((HERE / "terrain.json").read_text()), scene, Path(tmp))
        for path in Path(tmp).glob("*.glb"):
            target = ASSETS / "valley" / path.name
            if not target.exists() or target.read_bytes() != path.read_bytes():
                if args.check:
                    parser.error(f"stale {target.name}")
                target.write_bytes(path.read_bytes())
        if not scene_text.same(scene, result):
            if args.check:
                parser.error("stale stone assemblies in valley.scene")
            SCENE.write_text(result)


if __name__ == "__main__":
    main()
