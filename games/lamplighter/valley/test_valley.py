"""Run with python3 games/lamplighter/valley/test_valley.py."""

import json
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

import terrain

import build
import catalog
import scene_text
from build import HERE, SCENE


def editor_layout(text):
    """The indented, ID-sorted layout the editor saves a scene in."""
    document = json.loads(text)
    document["entities"].sort(key=lambda e: e["id"])
    return scene_text.pretty(document) + "\n"


ORCHARD = {"id": "test-orchard", "from": "falls", "to": [-6, 4]}
SOUTH = {"id": "test-south", "from": "falls", "via": [[-9, 4], [-9, -1]], "to": [-6, -3]}
BLUEBELLS = {"id": "bluebells", "name": "Bluebells", "texture": "valley/grove.png#flowers",
             "where": "garden", "size": 1.5, "width": 1, "offset": -0.125}


class RouteTests(unittest.TestCase):
    def setUp(self):
        self.scene = SCENE.read_text()
        self.routes = json.loads((HERE / "routes.json").read_text())

    def test_current_scene_and_second_branch(self):
        self.assertEqual(build.build(self.scene, self.routes), self.scene)
        routes = self.routes + [ORCHARD, SOUTH]
        expanded = build.build(self.scene, routes)
        entities = {e["id"]: e for e in json.loads(expanded)["entities"]}
        for key in ("route-test-orchard", "route-test-south"):
            components = entities[key]["components"]
            self.assertEqual(components["sindri.script"]["properties"]["source"], "route-falls")
            self.assertNotIn("sindri.tags", components)
            self.assertIn(key + "-spark-0", entities)
        self.assertEqual(build.build(expanded, routes), expanded)
        self.assertEqual(build.build(expanded, self.routes), self.scene)

    def test_editor_layout(self):
        saved = editor_layout(self.scene)
        # A save from the editor is not stale, and rebuilding leaves it alone.
        self.assertEqual(build.build(saved, self.routes), saved)
        expanded = build.build(saved, self.routes + [ORCHARD])
        self.assertNotEqual(expanded, saved)
        self.assertIn('\n    {\n      "id": "route-test-orchard",', expanded)
        ids = [e["id"] for e in scene_text.entities(expanded)]
        self.assertIn("route-test-orchard-spark-0", ids)
        # Authored entities keep their exact text.
        for entity in scene_text.entities(saved):
            if not entity["id"].startswith(build.PREFIX):
                text = scene_text.pretty(entity).replace("\n", "\n    ")
                self.assertIn(text, expanded)
        self.assertTrue(scene_text.same(build.build(expanded, self.routes), saved))

    def test_invalid_extensions(self):
        for entry in [
            {"id": "falls", "from": "willow-star", "to": [6, 4]},
            {"id": "loop", "from": "loop", "to": [6, 4]},
            {"id": "pool", "from": "falls", "to": [4, -3]},
            {"id": "typo", "from": "falls", "to": ["west", 4]},
        ]:
            with self.subTest(entry=entry), self.assertRaises(ValueError):
                build.build(self.scene, self.routes + [entry])

    def test_limits_come_from_the_keeper(self):
        bounds = build.limits()
        self.assertEqual(set(build.LIMITS), set(bounds) & set(build.LIMITS))
        self.assertTrue(build.walkable(-3, -3.2, bounds))
        self.assertFalse(build.walkable(4, 1.5, bounds), "the brook between bridges")
        self.assertTrue(build.walkable(bounds["EAST_BRIDGE"], 1.5, bounds), "on the east deck")
        # Moving a bank in keeper.decay moves it here too.
        moved = dict(bounds, VALLEY_EAST=10.0)
        with self.assertRaisesRegex(ValueError, "blocked"):
            build.build(self.scene, self.routes, moved)
        with self.assertRaisesRegex(ValueError, "VALLEY_WEST"):
            build.limits("const VALLEY_EAST: number = 1.0;")


class TerrainTests(unittest.TestCase):
    def setUp(self):
        self.config = json.loads((HERE / "terrain.json").read_text())
        self.scene = SCENE.read_text()
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)

    def test_current_scene_and_models_are_fresh(self):
        saved = editor_layout(self.scene)
        result = terrain.build(self.config, saved, self.folder)
        self.assertTrue(scene_text.same(saved, result))
        for name in self.config["rocks"]:
            model = name + ".glb"
            self.assertEqual((self.folder / model).read_bytes(),
                             (terrain.ASSETS / "valley" / model).read_bytes())

    def test_moving_a_waterfall_moves_every_part(self):
        fall = self.config["falls"][0]
        fall["x"] += 1
        result = terrain.build(self.config, self.scene, self.folder)
        original = {e["id"]: e for e in scene_text.entities(self.scene)}
        for e in scene_text.entities(result):
            if e["id"].startswith("stone-" + fall["id"] + "-"):
                before = original[e["id"]]["transform_3d"]["position"]
                self.assertAlmostEqual(e["transform_3d"]["position"][0], before[0] + 1)

    def test_invalid_slab(self):
        self.config["rocks"]["spire"]["slabs"][0][-1] = 0
        with self.assertRaisesRegex(ValueError, "spire slab 0"):
            terrain.build(self.config, self.scene, self.folder)


class CatalogTests(unittest.TestCase):
    def setUp(self):
        self.entries = json.loads((HERE / "catalog.json").read_text())
        self.scene = SCENE.read_text()
        self.script = catalog.SCRIPT.read_text()

    def test_current_outputs_are_fresh(self):
        for path, data in catalog.plan(self.entries, self.scene, self.script).items():
            with self.subTest(path=path.name):
                self.assertFalse(catalog.stale(path, data))

    def test_new_piece_in_both_layouts(self):
        for scene in (self.scene, editor_layout(self.scene)):
            outputs = catalog.plan(self.entries + [BLUEBELLS], scene, self.script)
            ids = [e["id"] for e in scene_text.entities(outputs[catalog.SCENE])]
            self.assertIn("build-icon-bluebells", ids)
            self.assertIn("piece_bluebells", outputs[catalog.SCRIPT])
            self.assertIn(catalog.ASSETS / "valley/bluebells.prefab", outputs)

    def test_editor_layout_is_not_stale(self):
        saved = editor_layout(self.scene)
        outputs = catalog.plan(self.entries, saved, self.script)
        self.assertTrue(scene_text.same(outputs[catalog.SCENE], saved))

    def test_errors_name_the_entry_and_the_fix(self):
        cases = [
            ({"id": "x", "name": "X", "where": "garden"}, f"entry {len(self.entries) + 1} \\(x\\): missing size, width"),
            (dict(BLUEBELLS, model="missing.glb", turn="ground"), "missing model"),
            (dict(BLUEBELLS, cascade=True), "use ground turns"),
            (dict(BLUEBELLS, colour="blue"), "unknown field colour"),
            (dict(BLUEBELLS, where="attic"), "where must be one of"),
            (dict(BLUEBELLS, width=3), "width must be one of"),
            (dict(BLUEBELLS, size="big"), "size has the wrong type"),
            (dict(BLUEBELLS, id="Blue"), "id must be lowercase"),
            (dict(BLUEBELLS, id="flowers"), "id is used twice"),
            (dict(BLUEBELLS, texture="valley/none.png"), "missing texture"),
            (dict(BLUEBELLS, texture="valley/grove.png#none"), "no sprite named 'none'"),
        ]
        for entry, message in cases:
            with self.subTest(message=message), self.assertRaisesRegex(ValueError, message):
                catalog.plan(self.entries + [entry], self.scene, self.script)


if __name__ == "__main__":
    unittest.main()
