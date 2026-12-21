"""Faceted, Z-up, foot-pivot rocks for Bellwater. No packages beyond Python."""
import math
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools"))
from glb import Material, Mesh


def stratum(mesh, rng, origin, radii, height, moss):
    """Offset octagonal rings give each layer an undercut and split edges."""
    x, y, z = origin
    rx, ry = radii
    center = (x, y, z + height * .45)
    lean = rng.uniform(-.27, .27)
    outline = [(math.cos(a) * rng.uniform(.78, 1.14), math.sin(a) * rng.uniform(.90, 1.07),
                rng.uniform(-.15, .12)) for a in [math.tau * (i + .5) / 8 for i in range(8)]]
    previous = None
    for radius, rise, material in [(.79, -.09, "shade"), (1, .16, "shade"),
                                    (.96, .76, "slate"), (.76, .97, "rim")]:
        ring = [(x + rx * (radius * u + rise * lean), y + ry * radius * v,
                 z + height * (rise + tilt)) for u, v, tilt in outline]
        if previous:
            for i in range(8):
                quad = [previous[i-1], previous[i], ring[i], ring[i-1]]
                face = "moss" if material == "rim" and rng.random() < moss * .55 else material
                mesh.polygon(face, quad[:3], center)
                mesh.polygon(face, [quad[0], *quad[2:]], center)
        else:
            mesh.polygon("shade", ring, center)
        previous = ring
    peak = (x, y, z + height * 1.03)
    for i in range(8):
        mesh.polygon("moss" if moss > .3 else "rim", [ring[i-1], ring[i], peak], center)


def write_model(path, recipe, palette):
    rng = random.Random(recipe["seed"])
    mesh = Mesh()
    for x, y, z, width, depth, height in recipe["slabs"]:
        stratum(mesh, rng, (x, y, z), (width / 2, depth / 2), height, recipe["moss"])
    atlas = Path(__file__).with_name("slate-moss.png").read_bytes()

    def project(moss):
        def uv(position, normal):
            x, y, z = position
            u, v = x, y
            if abs(normal[2]) < .65:
                u = x if abs(normal[1]) > abs(normal[0]) else y
                v = z - .46
            return .5 + .52 * u, (.75 if moss else .25) - .36 * v
        return uv

    mats = {key: Material(color) for key, color in palette.items()}
    textures = {k: ({"baseColorTexture": atlas}, project(k == "moss")) for k in mats}
    mesh.write(path, mats, path.stem, textures=textures)
