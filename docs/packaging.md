# Packaging a game

```bash
sindri project export my-game --target windows
sindri project export my-game --target linux
sindri project export my-game --target web
sindri project export my-game --target android
```

Each makes a folder that plays and a zip of it to hand out, beside the project
in `my-game-export/`, or wherever `--out` says. The Windows and Linux zips
unpack into one folder with the game's program in it. The web zip has its
`index.html` at the top and uses only relative addresses, which is what itch.io
asks for. For [Android](#an-android-app) it is one `.apk` and no zip.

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

## An Android app

`My Game.apk` installs on a phone with Android 8 or newer: copied over and
opened, or with `adb install`. It holds the player for phones and for the
emulator, and only the files the game uses. Neither Android's tools nor Java
are needed to make one.

```toml
[android]
id = "com.example.my_game"
version = 1
orientation = "landscape"   # or "portrait", or "any"
```

Every field is optional. The ID is how a phone tells one app from another, so
set one before anybody has the game: change it later and the phone sees another
game, without the save. Without one it is made from the project's name. Raise
`version` with each update. The icon is `[desktop]`'s.

An app has to be signed, and a phone takes an update only from the key that
signed what it has. The first export makes a key, says where it is, and uses it
from then on for every game: `%LOCALAPPDATA%\sindri\android-key.pem` on Windows,
`~/.local/share/sindri/android-key.pem` elsewhere. **Keep a copy of it, and keep
it to yourself.** `--key FILE` uses another, a P-256 key as PKCS#8 PEM.

What to know about a game on a phone:

- A touch is a mouse as well as a touch, as in a browser, and the Back button is
  Escape.
- The game has the whole screen. A swipe from the edge brings the system's bars
  back for a moment. It draws beside a camera cut-out too, so keep buttons out
  of the corners and off the edges.
- Nothing opens the on-screen keyboard yet, so a game cannot ask for a name.
- The files are unpacked when the game first starts, so an installed game takes
  about twice the room of its files.
- `scripts/play-android-app.py` installs an `.apk` on Android's emulator and
  sees that it plays, as the Downloads workflow does.
- The Play Store wants an app bundle (`.aab`) rather than an `.apk`, and that is
  not made yet. itch.io and a plain download take the `.apk`.

## Where a packaged game writes

Its save and `log.txt` go to the player's own folder, because the game's may be
read-only:

| System | Folder |
| --- | --- |
| Windows | `%APPDATA%\<name>` |
| Linux | `$XDG_DATA_HOME/<name>`, or `~/.local/share/<name>` |
| Android | the app's own storage; the log goes to `adb logcat -s sindri` |

The save is written as the game changes it and once more when the window closes,
by hand or by a script's [`Game.quit()`](scripting.md#the-board-scripts-share).

`log.txt` is started afresh each run and has warnings, errors and panics. When
the game cannot start, Windows shows the reason in a message as well.

## Where the players come from

`--player` names one: a `sindri-player` program for the desktop, or the folder
`wasm-pack` made for the web. Without it the command looks beside itself, in
`players/windows/sindri-player.exe`, `players/linux/sindri-player` and
`players/web/`, and in `players/android/` a folder for each processor, which is how a [Sindri download](#the-sindri-download) has them.
In a checkout of the engine they are built once:

```bash
cargo build --release -p sindri-player
wasm-pack build crates/sindri-player --release --target web --out-dir pkg
wasm-pack build crates/sindri-player --release --target web --out-dir pkg/webgl -- --features webgl
python3 scripts/build-android-player.py --out players/android   # needs the NDK
```

A `THIRD-PARTY-NOTICES.txt` beside the player is copied into the game's folder.
Most of the libraries in the player ask that their licence travels with it, so
leave the file in what you hand out. `scripts/third-party-notices.py` writes one
for a player you built yourself:

```bash
python3 scripts/third-party-notices.py sindri-player \
  --target x86_64-pc-windows-msvc --out players/windows/THIRD-PARTY-NOTICES.txt
```

## The Sindri download

The *Downloads* workflow builds one folder for Windows and one for Linux: the
editor, `sindri`, `decay-lsp`, the VS Code extension, the examples, a player for
every target above, and the notices. It runs by hand, weekly, when its own files
change, and when a release is published on GitHub, which gets the archives
attached. Beside each it makes *Sindri command line*, the same without the
editor: `sindri` makes, checks, plays and exports a game on its own, so someone
working with an AI agent or their own code editor needs no other. It publishes nothing by itself. Before packing, it exports an example
for each target from the folder alone, so a missing player fails the build.
`scripts/stage-download.py` puts a folder together, here or there; `--command-line`
leaves the editor out. `sindri --version` says which release it came from.

The Linux programs are built on Ubuntu 22.04 and need that or anything newer.

## What this does not do yet

- macOS and iOS, and app bundles for the Play Store.
- Installers, and signing. An unsigned program downloaded on Windows is met by
  a SmartScreen warning until enough people have run it.
