"""Run with python3 games/lamplighter/valley/test_build.py."""

import json
import unittest

from build import HERE, SCENE, build


class RouteTests(unittest.TestCase):
    def setUp(self):
        self.scene = SCENE.read_text()
        self.routes = json.loads((HERE / "routes.json").read_text())

    def test_current_scene_and_second_branch(self):
        self.assertEqual(build(self.scene, self.routes), self.scene)
        routes = self.routes + [
            {"id": "test-orchard", "from": "falls", "to": [-6, 4]},
            {"id": "test-south", "from": "falls", "via": [[-9, 4], [-9, -1]], "to": [-6, -3]},
        ]
        expanded = build(self.scene, routes)
        entities = {e["id"]: e for e in json.loads(expanded)["entities"]}
        for key in ("route-test-orchard", "route-test-south"):
            components = entities[key]["components"]
            self.assertEqual(components["sindri.script"]["properties"]["source"], "route-falls")
            self.assertNotIn("sindri.tags", components)
            self.assertIn(key + "-spark-0", entities)
        self.assertEqual(build(expanded, routes), expanded)
        self.assertEqual(build(expanded, self.routes), self.scene)

    def test_invalid_extensions(self):
        for entry in [
            {"id": "falls", "from": "willow-star", "to": [6, 4]},
            {"id": "loop", "from": "loop", "to": [6, 4]},
            {"id": "pool", "from": "falls", "to": [4, -3]},
            {"id": "typo", "from": "falls", "to": ["west", 4]},
        ]:
            with self.subTest(entry=entry), self.assertRaises(ValueError):
                build(self.scene, self.routes + [entry])


if __name__ == "__main__":
    unittest.main()
