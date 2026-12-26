//! What `sindri help` says, and what a mistake in the arguments is answered with.

/// The release a download was built for, or the workspace's version.
pub const VERSION: &str = match option_env!("SINDRI_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

pub const HELP: &str = r#"sindri: check, play and photograph a Sindri project from a shell.

USAGE
  sindri project new PATH [--name NAME] [--format human|json]
  sindri project check [PATH] [--format human|json]
  sindri project overview [PATH]
  sindri project export [PATH] --target windows|linux|web|android
                  [--out DIR] [--player PATH] [--key FILE] [--format human|json]
  sindri scene outline [PATH] [--scene NAME]
  sindri entity find [PATH] [--component TYPE] [--name TEXT] [--script NAME]
                  [--prefab FILE] [--scene NAME]
  sindri entity show [PATH] --id ID [--scene NAME]
  sindri asset uses [PATH] --asset FILE
  sindri style show [PATH] --id ID [--scene NAME] [--size WxH]
  sindri style match [PATH] --selector SELECTOR [--size WxH]
  sindri style unused [PATH] [--size WxH]
  sindri script check [PATH] --file FILE.decay
  sindri script api NAME
  sindri play run [PATH] [--scene NAME] [--steps "STEP ..."] [--track ID]...
                  [--shots DIR] [--size WxH] [--format human|json]
  sindri render capture [PATH] --out FILE.png [--scene NAME] [--steps "..."]
                  [--size WxH] [--format human|json]
  sindri import html PAGE.html [--out DIR] [--format human|json]
  sindri capabilities [NAME]
  sindri mcp
  sindri mcp install [PATH] [--client NAME] [--scope user|project] [--dry-run]

  PATH is the project folder, the one holding sindri.toml (default: here).

COMMANDS
  project new     Make a project in PATH, as the editor makes one, with a
                  guide for coding agents beside it (AGENTS.md, CLAUDE.md and
                  a skill), the scene and prefab schemas in .sindri/, and VS
                  Code settings that validate scenes against them.

  project check   Read every scene, prefab, Decay script and Weave stylesheet,
                  and sindri.toml, the way a run reads them, and report every
                  problem with a stable code. Exits 1 when there are errors;
                  warnings do not fail it.

  project export  Make a game to hand out: a folder and a zip of it, in --out
                  (default: beside the project, as NAME-export). It holds a ready-made
                  player and only the files the game uses; nothing is
                  compiled. The web zip is ready for itch.io. --player names
                  the player to use when none came with this command.
                  For android it is one .apk, signed with the key in --key
                  (default: one of your own, made the first time).

  project overview  What the project holds: its scenes and prefabs with
                  their sizes, its scripts and what each declares, its
                  stylesheets, how often each component is used, its files.

  scene outline   A scene or prefab (the main scene unless --scene) as a
                  tree, one line an entity: its ID, name and components.

  entity find     Entities in every scene and prefab that match all the
                  filters given: a component type, part of a name or ID, a
                  script by name or file, a prefab they are instances of.

  entity show     One entity as the file has it, with its children.

  asset uses      Everything that names a file: component fields and
                  prefab instances, before the file is renamed or removed.

  style show      How a UI element is styled and why: each Weave rule that
                  reaches it, strongest first, with file, line, selector,
                  specificity and which declarations apply; then the result.

  style match     Which elements, in every scene and prefab, a selector
                  reaches, matched by the engine's own cascade.

  style unused    Rules nothing reaches at rest. A class a script adds while
                  the game runs shows here too: a list to look at.

  script check    Compile a Decay file, a draft or a change, against this
                  project's API and every other script in it, before it is
                  saved there. Exits 1 when it does not compile.

  script api      One name in the Decay host API: a global with its members,
                  a type, or a member (Physics.mask, this.entity), with
                  the nearest names when there is no such name.

  play run        Play the project headless at 60 steps a second, from its
                  main scene or --scene, styled and laid out as it is drawn,
                  doing --steps in order. Report the shared board, where each
                  --track entity ended up (and a UI element's laid-out box
                  in pixels), the pictures taken, and what
                  scripts printed and failed. Exits 1 when a script failed or
                  a step could not be done.

  render capture  The same run, then one picture written to --out.

  import html     A page written in HTML and CSS, as a scene and its Weave
                  stylesheet in --out (the current folder by default):
                  NAME.scene, NAME.weave (the page's CSS as written) and
                  html.weave (the browser's defaults), with the page's fonts
                  copied beside them. Reports what it could not bring across,
                  line by line.

  capabilities    What this build can be told, as JSON: with no NAME, the
                  list; scene and prefab are JSON Schemas for those files
                  (point an editor's json.schemas at them), components every
                  component's fields and meanings, decay the script API,
                  decay-language the language, weave every style property;
                  decay-guide and weave-guide how to write each, as markdown.

  mcp             Serve project_check, play_run, capture and capabilities
                  as MCP tools on standard input and output, for an agent
                  with no shell.
                  Read-only: the tools answer with the commands' own JSON,
                  and capture with the pictures themselves.

  mcp install     Register `sindri mcp` with an agent, by this binary's own
                  path, so it runs from anywhere. --client is claude (the
                  default; Claude Code), claude-desktop, cursor, vscode or
                  codex. --scope user (the default) serves every project;
                  --scope project writes the project's own config (.mcp.json,
                  .cursor/mcp.json, .vscode/mcp.json) in PATH or here.
                  --dry-run says what it would do. Run it again after the
                  binary moves.

  version         Which Sindri this is (also --version).

  help            This text.

STEPS
  wait:<seconds>        play on
  key:<Key>             tap a key (key:Space, key:F, key:ArrowLeft)
  hold:<Key>            press a key until its release
  release:<Key>
  set:<name>=<number>   write a shared board value (set:wood=4)
  save:<name>=<value>   progress already made, in the game's save: true or
                        false, a number, or text (save:found_dash=true).
                        Plays nothing, so put it first and it is there
                        before any script starts
  click:<entity>        press and release over a laid-out element, by ID
  type:<text>           type characters into whatever has focus
  place:<entity>=<x>,<y>  move an entity, by ID, to a place in the world
  near:<entity>=<name>  move an entity just in front of the first thing of
                        that name, once something has made it
  shot                  a picture, to --shots (default .), as shot-N.png
  shot:<name>           the same, as <name>.png
  film:<seconds>x<count>  <count> frames across <seconds>, as one picture
                        (film-N.png, or film:<name>=1x6 as <name>.png)
  debug:<layers>        later pictures carry overlays: colliders (green, a
                        sensor yellow), ui (laid-out elements magenta, ones
                        that take presses cyan), all, or off
  probe:<x>,<y>         report what is at a pixel: the element, the one a
                        press reaches, the world point, colliders holding it
  expect:<what><op><value>  checked where it stands; a failed one fails the
                        run and is reported with what was there. <what> is a
                        board value, <entity>.x or .y, scene or printed; <op>
                        is = != < <= > >= (scene and printed: = and != only)
  for example: --steps "wait:0.5 hold:D wait:1 release:D expect:hero.x>3 shot:walked"

--format json writes one JSON document with schema_version; it is the
contract. --format human, the default, is rendered from it."#;
