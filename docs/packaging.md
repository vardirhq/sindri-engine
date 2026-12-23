# Packaging a game

```bash
sindri project export my-game --target windows
sindri project export my-game --target linux
sindri project export my-game --target web
```

Each makes a folder that plays and a zip of it to hand out, beside the project
in `my-game-export/`, or wherever `--out` says. The Windows and Linux zips
unpack into one folder with the game's program in it. The web zip has its
`index.html` at the top and uses only relative addresses, which is what itch.io
asks for.

In the editor, *File > Export game…* does the same, saving the open scene first.

Any system can package for any other. Nothing is compiled: the program is a
ready-made player, the same for every game.

## What comes out for the desktop

```text
My Game/
  My Game.exe          the player, renamed (no .exe on Linux)
  game/sindri.toml     what the player reads
  game/icon.png        the icon, when the project has one
  game/assets/         only what the game uses
```

What the game uses is worked out as it is for [the web](export.md#what-ships),
so an asset only a script names needs listing under `[assets] include` here too.

A second export replaces `game/`, and refuses to when a folder of that name is
there that no export made.

## The window and the icon

```toml
[desktop]
icon = "icon.png"     # a square PNG, relative to the project
width = 1280
height = 720
fullscreen = false
```

Every field is optional, and these are the defaults, without an icon. They also
apply to `sindri-player <project>` during development. On Windows the icon and
the project's name go into the program itself, so Explorer shows them.

## Where a packaged game writes

Its save and `log.txt` go to the player's own folder, because the game's may be
read-only:

| System | Folder |
| --- | --- |
| Windows | `%APPDATA%\<name>` |
| Linux | `$XDG_DATA_HOME/<name>`, or `~/.local/share/<name>` |

`log.txt` is started afresh each run and has warnings, errors and panics. When
the game cannot start, Windows shows the reason in a message as well.

## Where the players come from

`--player` names one: a `sindri-player` program for the desktop, or the folder
`wasm-pack` made for the web. Without it the command looks beside itself, in
`players/windows/sindri-player.exe`, `players/linux/sindri-player` and
`players/web/`. There is no Sindri download with those in it yet, so in a
checkout of the engine they are built once:

```bash
cargo build --release -p sindri-player
wasm-pack build crates/sindri-player --release --target web --out-dir pkg
```

A `THIRD-PARTY-NOTICES.txt` beside the player is copied into the game's folder.

## What this does not do yet

- macOS, Android and iOS.
- Installers, and signing. An unsigned program downloaded on Windows is met by
  a SmartScreen warning until enough people have run it.
- Write the third-party notices. Shipping a game means shipping them, so until
  a Sindri download carries the file, whoever hands out the game provides it.
- Give a script a way to close the game. A player closes the window.
