"""Lighting Lab under a sky, with everything an `hdr` world can turn on."""
import argparse
import json
import math
from pathlib import Path
import shutil
import struct
import zlib

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("out", type=Path)
out = parser.parse_args().out
root = Path(__file__).resolve().parents[2]
shutil.copytree(root / "examples/lighting3d", out, dirs_exist_ok=True)


def sky(width=128, height=64):
    """A blue dome over brown ground, with one small bright sun, as a PNG."""
    rows = bytearray()
    for y in range(height):
        rows.append(0)
        for x in range(width):
            up = 1 - 2 * y / height
            sun = math.hypot(x - width * 0.3, y - height * 0.3) < 4
            blue = [int(90 + 60 * (1 - up)), int(140 + 50 * (1 - up)), 230]
            rows += bytes([255, 250, 230] if sun else blue if up > 0 else [80, 62, 45])

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(bytes(rows))) + chunk(b"IEND", b"")


(out / "assets/textures/sky.png").write_bytes(sky())
path = out / "assets/lighting.scene"
scene = json.loads(path.read_text())
world = next(e for e in scene["entities"] if "sindri.environment" in e.get("components", {}))
world["components"]["sindri.environment"].update(
    post_process={"hdr": True, "antialias": True, "tone_mapping": "agx"},
    ambient_occlusion={"enabled": True, "screen_space": True, "radius": 0.6, "strength": 0.8},
    shadows={"enabled": True, "distance": 20, "map_size": 1024, "bias": 0.001, "softness": 1.5},
    bloom={"enabled": True},
)
world["components"]["sindri.sky"] = {"texture": "textures/sky.png"}
path.write_text(json.dumps(scene, indent=2) + "\n")
