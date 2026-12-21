# One-button example

The smallest complete Sindri game in this repository: one scene, five Decay
scripts and a HUD. It is a copy of the project files of
[Flappy](https://github.com/sindri-games/flappy), which is developed in the
`sindri-games` organisation; this copy stays here so the engine owns it.

It is the engine's reference for how a scene, several scripts, shared board
state and a HUD fit together, not a model of game design. The `sindri` command
tests (`crates/sindri-cli/tests`), the bold-font text test in `sindri-render`
and the knowledge pack's wiring chapter all use it, so change it together with
them. It is not published on the site; play the game at
<https://sindri-games.github.io/flappy/>.

Tap, click, Space, W or Arrow Up flaps; the same a moment after a crash
restarts.
