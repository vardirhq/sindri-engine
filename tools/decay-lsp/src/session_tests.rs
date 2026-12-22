//! A working session: files opened, edited and saved in a real project on
//! disk, which changes under the server while it runs.

use std::{
    cell::Cell,
    collections::VecDeque,
    fs,
    io::{self, BufReader, Read},
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::lifecycle_tests::{notification, reply, request};
use crate::protocol::{Incoming, read_message};
use crate::rpc::serve;

/// A project folder that is removed when the test ends.
struct Project(PathBuf);

impl Project {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let root = std::env::temp_dir().join(format!("decay lsp {name} {}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let project = Self(root);
        for (path, text) in files {
            project.write(path, text);
        }
        project
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn remove(&self, path: &str) {
        fs::remove_file(self.0.join(path)).unwrap();
    }

    fn uri(&self, path: &str) -> String {
        uri(&self.0.join(path))
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn uri(path: &Path) -> String {
    format!("file://{}", path.display()).replace(' ', "%20")
}

type Step<'a> = Box<dyn FnOnce() -> Vec<u8> + 'a>;

/// Hands the server one message at a time, doing whatever a step does to the
/// disk only once everything before it has been handled.
struct Steps<'a> {
    waiting: VecDeque<Step<'a>>,
    bytes: VecDeque<u8>,
}

impl Read for Steps<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        while self.bytes.is_empty() {
            let Some(step) = self.waiting.pop_front() else {
                return Ok(0);
            };
            self.bytes.extend(step());
        }
        self.bytes.read(buffer)
    }
}

/// One editor window on a project, and what it says to the server.
struct Session<'a> {
    project: &'a Project,
    steps: VecDeque<Step<'a>>,
    next: Cell<i64>,
}

impl<'a> Session<'a> {
    fn new(project: &'a Project) -> Self {
        let mut session = Self {
            project,
            steps: VecDeque::new(),
            next: Cell::new(1),
        };
        let root = uri(&project.0);
        session.ask("initialize", json!({"rootUri":root,"capabilities":{}}));
        session.tell("initialized", json!({}));
        session
    }

    fn tell(&mut self, method: &'static str, params: Value) {
        self.steps
            .push_back(Box::new(move || notification(method, &params)));
    }

    fn ask(&mut self, method: &'static str, params: Value) -> i64 {
        let id = self.next.replace(self.next.get() + 1);
        self.steps
            .push_back(Box::new(move || request(id, method, &params)));
        id
    }

    fn open(&mut self, path: &str, text: &str) {
        let document = json!({"uri":self.project.uri(path),"text":text,"version":1});
        self.tell("textDocument/didOpen", json!({"textDocument":document}));
    }

    fn change(&mut self, path: &str, version: i64, texts: &[&str]) {
        let changes: Vec<_> = texts.iter().map(|text| json!({"text":text})).collect();
        let document = json!({"uri":self.project.uri(path),"version":version});
        self.tell(
            "textDocument/didChange",
            json!({"textDocument":document,"contentChanges":changes}),
        );
    }

    /// Changes the project on disk, as another program or a save would, and
    /// tells the server that something did.
    fn on_disk(&mut self, change: impl FnOnce(&Project) + 'a) {
        let project = self.project;
        self.steps.push_back(Box::new(move || {
            change(project);
            notification("workspace/didChangeWatchedFiles", &json!({"changes":[]}))
        }));
    }

    /// Asks about the spot right after `marker` in `text`.
    fn ask_at(&mut self, method: &'static str, path: &str, text: &str, marker: &str) -> i64 {
        let before = &text[..text.find(marker).expect(marker) + marker.len()];
        let line = before.matches('\n').count();
        let character = before.rsplit('\n').next().unwrap().encode_utf16().count();
        self.ask(
            method,
            json!({
                "textDocument":{"uri":self.project.uri(path)},
                "position":{"line":line,"character":character}
            }),
        )
    }

    fn run(self) -> Vec<Value> {
        let mut output = Vec::new();
        let mut input = BufReader::new(Steps {
            waiting: self.steps,
            bytes: VecDeque::new(),
        });
        serve(&mut input, &mut output).expect("server runs");
        let mut written = output.as_slice();
        let mut messages = Vec::new();
        while let Some(Incoming::Message(message)) = read_message(&mut written).unwrap() {
            messages.push(message);
        }
        messages
    }
}

/// Each time a file's diagnostics were published, their codes.
fn published(messages: &[Value], uri: &str) -> Vec<Vec<String>> {
    messages
        .iter()
        .filter(|message| {
            message["method"] == "textDocument/publishDiagnostics"
                && message["params"]["uri"] == uri
        })
        .map(|message| {
            message["params"]["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .map(|diagnostic| diagnostic["code"].as_str().unwrap().to_owned())
                .collect()
        })
        .collect()
}

fn labels(messages: &[Value], id: i64) -> Vec<String> {
    reply(messages, id)["result"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|item| {
            let name = item.get("label").or_else(|| item.get("name"));
            name.unwrap().as_str().unwrap().to_owned()
        })
        .collect()
}

fn hover(messages: &[Value], id: i64) -> &str {
    reply(messages, id)["result"]["contents"]["value"]
        .as_str()
        .unwrap_or_else(|| panic!("no hover: {:?}", reply(messages, id)))
}

const FINE: &str = "script Lamp { fn update(dt: number) { let lit = true; } }";
const WRONG_TYPE: &str = "script Lamp { fn update(dt: number) { let lit: bool = 1.0; } }";
const NOT_DECAY: &str = "script Lamp { fn update( }";

#[test]
fn errors_come_and_go_as_a_file_is_edited() {
    let project = Project::new("edits", &[("sindri.toml", "")]);
    let file = "assets/lamp.decay";
    let mut session = Session::new(&project);
    session.open(file, FINE);
    session.change(file, 2, &[NOT_DECAY]);
    session.change(file, 3, &[WRONG_TYPE]);
    // A late message about an older version says nothing new.
    session.change(file, 2, &[FINE]);
    let document = json!({"textDocument":{"uri":project.uri(file)}});
    session.tell("textDocument/didSave", document.clone());
    session.change(file, 4, &[FINE]);
    session.tell("textDocument/didClose", document.clone());
    // Opened again, versions start over.
    session.open(file, WRONG_TYPE);
    let messages = session.run();

    let codes = published(&messages, &project.uri(file));
    assert_eq!(codes.len(), 7, "{codes:?}");
    assert!(codes[0].is_empty());
    assert!(codes[1][0].starts_with("decay-syntax/"), "{codes:?}");
    assert_eq!(codes[2], ["decay-semantic/type-mismatch"]);
    assert_eq!(codes[3], codes[2], "a save reports what is there");
    assert!(codes[4].is_empty() && codes[5].is_empty(), "{codes:?}");
    assert_eq!(codes[6], codes[2]);
}

#[test]
fn the_last_of_several_changes_is_the_document() {
    let project = Project::new("batch", &[]);
    let mut session = Session::new(&project);
    session.open("lamp.decay", FINE);
    session.change("lamp.decay", 2, &[NOT_DECAY, WRONG_TYPE, FINE]);
    let codes = published(&session.run(), &project.uri("lamp.decay"));
    assert_eq!(codes, [Vec::<String>::new(), Vec::new()]);
}

#[test]
fn an_open_file_is_checked_again_when_another_changes() {
    let project = Project::new("neighbors", &[("sindri.toml", "")]);
    let user = "script Door { var lamp: Lamp; fn update(dt: number) { lamp.glow = 2.0; } }";
    let mut session = Session::new(&project);
    session.open("assets/door.decay", user);
    session.on_disk(|project| {
        project.write(
            "assets/lamp.decay",
            "script Lamp { var glow: number = 1.0; }",
        );
    });
    session.on_disk(|project| {
        project.write(
            "assets/lamp.decay",
            "script Lamp { var shine: number = 1.0; }",
        );
    });
    session.on_disk(|project| {
        project.write(
            "assets/lamp.decay",
            "script Lamp { var glow: number = 1.0; }",
        );
    });
    session.on_disk(|project| project.remove("assets/lamp.decay"));
    let codes = published(&session.run(), &project.uri("assets/door.decay"));
    assert_eq!(codes.len(), 5, "{codes:?}");
    assert_eq!(codes[0], ["decay-semantic/unknown-type"], "no Lamp yet");
    assert_eq!(codes[4], codes[0], "it was deleted");
    assert!(codes[1].is_empty(), "{codes:?}");
    assert!(!codes[2].is_empty(), "its field was renamed");
    assert!(codes[3].is_empty(), "and named back");
}

#[test]
fn strings_complete_from_the_project_as_it_is_now() {
    let scene = r#"{"entities":[{"name":"Lantern"}]}"#;
    let project = Project::new(
        "strings",
        &[
            ("sindri.toml", ""),
            ("assets/main.scene", scene),
            ("assets/audio/bell.wav", ""),
        ],
    );
    let text = "script Bell { fn update(dt: number) {\n  Audio.play(\"\n  World.find(\"\n} }";
    let file = "assets/bell.decay";
    let mut session = Session::new(&project);
    session.open(file, text);
    let ask = |session: &mut Session<'_>| {
        ["Audio.play(\"", "World.find(\""]
            .map(|call| session.ask_at("textDocument/completion", file, text, call))
    };
    let at_first = ask(&mut session);
    session.on_disk(|project| {
        project.write("assets/audio/chime.ogg", "");
        project.write("assets/lamp.prefab", r#"{"entities":[{"name":"Wick"}]}"#);
    });
    let created = ask(&mut session);
    session.on_disk(|project| {
        project.remove("assets/audio/bell.wav");
        project.remove("assets/main.scene");
    });
    let deleted = ask(&mut session);
    let messages = session.run();

    let found = |ids: [i64; 2]| ids.map(|id| labels(&messages, id));
    // Named from the asset root, as a script must name them.
    assert_eq!(found(at_first), [vec!["audio/bell.wav"], vec!["Lantern"]]);
    assert_eq!(
        found(created),
        [
            vec!["audio/bell.wav", "audio/chime.ogg"],
            vec!["Lantern", "Wick"]
        ]
    );
    assert_eq!(found(deleted), [vec!["audio/chime.ogg"], vec!["Wick"]]);
}

#[test]
fn members_complete_after_this_a_host_chain_and_a_file_s_own() {
    let project = Project::new("members", &[]);
    let text = "script Lamp {
    @export var glow: number = 1.0;
    fn dim(by: number) { }
    fn update(dt: number) {
        this.
        this.transform.
        this.transform.position.
        Input.Pointer.delta.
        Wor
    }
}";
    let mut session = Session::new(&project);
    session.open("lamp.decay", text);
    let mut at = |marker| session.ask_at("textDocument/completion", "lamp.decay", text, marker);
    let own = at("        this.");
    let transform = at("this.transform.");
    let position = at("this.transform.position.");
    let delta = at("Input.Pointer.delta.");
    let root = at("Wor");
    let messages = session.run();
    for (id, expected) in [
        (own, &["transform", "glow", "dim"][..]),
        (transform, &["position", "look_at"][..]),
        (position, &["x", "z", "length"][..]),
        (delta, &["x", "y"][..]),
        (root, &["World", "glow", "dim", "script"][..]),
    ] {
        let found = labels(&messages, id);
        for name in expected {
            assert!(found.iter().any(|label| label == name), "{name}: {found:?}");
        }
    }
    assert!(!labels(&messages, position).contains(&"World".to_owned()));
}

/// Names, each offered once, are those that mean something at the cursor.
#[test]
fn a_name_completes_only_where_it_is_in_scope() {
    let project = Project::new("scope", &[]);
    let text = "script Lamp {
    var glow: number = 1.0;
    fn update(dt: number) {
        let place = this.transform.position;
        let sin = \"shadows the host\";
        for step in 0..3 {
            let inner = true;
            a
        }
        if dt > 1.0 { let place = 2.0; b }
        c
    }
}
script Door {
    var shut: bool = true;
    fn swing(by: number) { d }
}
fn shared(other: number) { e }";
    let mut session = Session::new(&project);
    session.open("lamp.decay", text);
    let [looped, nested, after, second, outside] =
        ["            a", "= 2.0; b", "        c", "{ d", "{ e"]
            .map(|at| session.ask_at("textDocument/completion", "lamp.decay", text, at));
    let messages = session.run();
    let detail = |id: i64, name: &str| -> Option<String> {
        let items = reply(&messages, id)["result"].as_array().unwrap();
        let found: Vec<_> = items.iter().filter(|item| item["label"] == name).collect();
        assert!(found.len() < 2, "{name} is offered twice: {found:?}");
        found
            .first()
            .map(|item| item["detail"].as_str().unwrap().to_owned())
    };
    for (id, here, elsewhere) in [
        (
            looped,
            &["place", "dt", "step", "inner", "glow"][..],
            &["shut", "other"][..],
        ),
        (nested, &["place", "dt", "glow"], &["step", "inner"]),
        (after, &["place", "dt", "glow"], &["step", "inner", "by"]),
        (
            second,
            &["by", "shut", "swing"],
            &["glow", "dt", "place", "update"],
        ),
        (outside, &["other", "shared"], &["glow", "shut", "by"]),
    ] {
        for name in here {
            assert!(detail(id, name).is_some(), "{name} is in scope");
        }
        for name in elsewhere {
            assert_eq!(detail(id, name), None, "{name} is not in scope");
        }
    }
    assert_eq!(detail(looped, "place").unwrap(), "Vec3");
    assert_eq!(detail(nested, "place").unwrap(), "number");
    assert_eq!(detail(after, "sin").unwrap(), "String");
    assert_ne!(detail(second, "sin").unwrap(), "String");
    // The nearest come first.
    assert_eq!(labels(&messages, second)[..3], ["by", "shut", "swing"]);
}

#[test]
fn text_completes_only_with_what_its_call_names() {
    let scene = r#"{"entities":[{"name":"Lantern","components":{
        "sindri.tags":{"tags":["lit"]},
        "sindri.input.actions":{"actions":[{"name":"jump","kind":"button","bindings":[]}]}
    }}]}"#;
    let project = Project::new(
        "text",
        &[
            ("sindri.toml", ""),
            ("assets/main.scene", scene),
            ("assets/valley/night.scene", "{}"),
            ("assets/audio/bell.wav", ""),
        ],
    );
    let text = "script Bell { fn update(dt: number) {
    Scene.go(\"
    World.with_tag(\"
    World.has_tag(this.entity, \"
    Action.pressed(\"
    Audio.play_on(\"music\", \"
    Audio.stop_all(\"
    let name = \"
    // wor
} }";
    let mut session = Session::new(&project);
    session.open("assets/bell.decay", text);
    let asked = [
        ("Scene.go(\"", &["main.scene", "valley/night.scene"][..]),
        ("with_tag(\"", &["lit"]),
        ("this.entity, \"", &["lit"]),
        ("pressed(\"", &["jump"]),
        ("play_on(\"", &[]),
        ("\"music\", \"", &["audio/bell.wav"]),
        ("stop_all(\"", &[]),
        ("name = \"", &[]),
        ("// wor", &[]),
    ]
    .map(|(at, expected)| {
        let method = "textDocument/completion";
        (
            session.ask_at(method, "assets/bell.decay", text, at),
            at,
            expected,
        )
    });
    let messages = session.run();
    for (id, at, expected) in asked {
        assert_eq!(labels(&messages, id), expected, "{at}");
    }
}

#[test]
fn hover_describes_locals_the_host_and_the_file_s_own() {
    let project = Project::new("hover", &[]);
    let text = "script Lamp {
    fn dim(by: number) -> bool { return by > 0.0; }
    fn update(dt: number) {
        let place = this.transform.position;
        let found = World.find(\"Lantern\");
        let dimmed = dim(2.0);
        unsaved(1.0);
    }
}
fn unsaved(by: number) { }";
    let mut session = Session::new(&project);
    session.open("lamp.decay", text);
    let mut at = |marker| session.ask_at("textDocument/hover", "lamp.decay", text, marker);
    let (local, host, own) = (at("let pla"), at("World.fi"), at("= di"));
    let unsaved = at("        unsa");
    let nothing = at("return by >");
    let messages = session.run();
    assert!(hover(&messages, local).contains("place: Vec3"));
    // The host's with the name of what it takes, and what it is for.
    assert!(hover(&messages, host).contains("fn find(name: String) -> Entity"));
    let words = sindri_decay::reference::member_entry("World", "find").unwrap();
    assert!(hover(&messages, host).ends_with(words.text));
    assert!(hover(&messages, own).contains("fn dim(by: number) -> bool"));
    assert!(hover(&messages, unsaved).contains("unsaved("));
    assert_eq!(reply(&messages, nothing)["result"], Value::Null);
}

#[test]
fn the_outline_lists_a_file_s_declarations_and_their_members() {
    let project = Project::new("outline", &[]);
    let text = "enum Mood { Calm, Wild }
struct Spark { heat: number }
event Lit(by: Entity);
const LIMIT: number = 4.0;
script Lamp { var glow: number = 1.0; fn update(dt: number) { } }";
    let mut session = Session::new(&project);
    session.open("lamp.decay", text);
    let document = json!({"textDocument":{"uri":project.uri("lamp.decay")}});
    let outline = session.ask("textDocument/documentSymbol", document);
    let unopened = session.ask(
        "textDocument/documentSymbol",
        json!({"textDocument":{"uri":"file:///elsewhere.decay"}}),
    );
    let messages = session.run();
    assert_eq!(
        labels(&messages, outline),
        ["Mood", "Spark", "Lit", "LIMIT", "Lamp"]
    );
    let children = |index: usize| -> Vec<&str> {
        reply(&messages, outline)["result"][index]["children"]
            .as_array()
            .unwrap()
            .iter()
            .map(|child| child["name"].as_str().unwrap())
            .collect()
    };
    assert_eq!(children(0), ["Calm", "Wild"]);
    assert_eq!(children(1), ["heat"]);
    assert_eq!(children(4), ["glow", "update"]);
    let lamp = &reply(&messages, outline)["result"][4]["range"]["start"];
    assert_eq!(*lamp, json!({"line":4,"character":0}));
    assert_eq!(reply(&messages, unopened)["result"], json!([]));
}
