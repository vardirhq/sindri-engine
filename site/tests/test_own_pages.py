import copy
import json
import sys
import unittest
from pathlib import Path

SITE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SITE))

import build_play  # noqa: E402

ENTRY = {
    "title": "Cold & Bright",
    "description": "A game.",
    "path": "examples/cold/",
    "url": "https://sindri-games.github.io/cold/",
    "play": {"page": "https://sindri-games.github.io/cold/home/", "shot": "cold.jpg"},
}


class OwnPages(unittest.TestCase):
    def test_the_games_own_page_is_shown_with_its_name_and_picture(self):
        html = build_play.own_page((SITE / "own.html").read_text(), ENTRY)
        self.assertIn('src="https://sindri-games.github.io/cold/home/"', html)
        self.assertIn("<title>Cold &amp; Bright</title>", html)
        self.assertIn("../../assets/screenshots/cold.jpg", html)
        self.assertNotIn("{{", html)

    def test_a_page_somewhere_else_is_refused(self):
        entries = json.loads((SITE / "directory.json").read_text())
        real = next(e for e in entries if "page" in e.get("play", {}))
        self.assertEqual(build_play.playable([real]), [real])
        for page in ("https://example.com/", real["url"] + "home"):
            entry = copy.deepcopy(real)
            entry["play"]["page"] = page
            with self.assertRaises(SystemExit):
                build_play.playable([entry])


if __name__ == "__main__":
    unittest.main()
