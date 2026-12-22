//! What a call is shown to take while its arguments are being written.

use serde_json::{Value, json};

use crate::Server;

const FILE: &str = "file:///lamp.decay";

/// Signature help at the `|` in a line of a script's `update`.
fn help(line: &str) -> Value {
    let (before, after) = line.split_once('|').expect("a cursor");
    let source = format!(
        "event Lit(by: Entity, much: number);
struct Spark {{ heat: number, fn hotter(than: Spark) -> bool {{ return true; }} }}
fn mix(one: number, other: number) -> number {{ return one; }}
script Lamp {{
fn dim(by: number, slowly: bool) {{ }}
fn update(dt: number) {{ let spark = Spark(heat: 1.0);
{before}{after}
}} }}"
    );
    let mut server = Server::new();
    server.initialized = true;
    let open = json!({"method":"textDocument/didOpen","params":{
        "textDocument":{"uri":FILE,"text":source,"version":1}
    }});
    server.handle(&open, &mut Vec::new()).unwrap();
    server.signature_help(&json!({
        "textDocument":{"uri":FILE},
        "position":{"line":6,"character":before.encode_utf16().count()}
    }))
}

/// The signature shown, and the parameter being written.
fn shown(line: &str) -> (String, String) {
    let help = help(line);
    let signature = &help["signatures"][0];
    let label = signature["label"]
        .as_str()
        .unwrap_or_else(|| panic!("nothing shown for {line}"));
    let active = usize::try_from(help["activeParameter"].as_u64().unwrap()).unwrap();
    let parameter = signature["parameters"].get(active).map_or("", |parameter| {
        let at = |end: usize| usize::try_from(parameter["label"][end].as_u64().unwrap()).unwrap();
        &label[at(0)..at(1)]
    });
    (label.to_owned(), parameter.to_owned())
}

#[test]
fn a_script_s_own_calls_show_their_parameters_by_name() {
    let dim = "fn dim(by: number, slowly: bool)";
    for (line, label, parameter) in [
        ("dim(|", dim, "by: number"),
        ("dim(1.0, |)", dim, "slowly: bool"),
        ("dim(mix(1.0, 2.0), |)", dim, "slowly: bool"),
        (
            "dim(mix(1.0, |), true)",
            "fn mix(one: number, other: number) -> number",
            "other: number",
        ),
        (
            "spark.hotter(|)",
            "fn hotter(than: Spark) -> bool",
            "than: Spark",
        ),
        (
            "Lit.emit(this.entity, |)",
            "fn emit(by: Entity, much: number)",
            "much: number",
        ),
    ] {
        assert_eq!(
            shown(line),
            (label.to_owned(), parameter.to_owned()),
            "{line}"
        );
    }
}

#[test]
fn the_engine_s_calls_show_what_they_are_for() {
    let (label, parameter) = shown("World.within_radius(\"lamp, post\", |)");
    assert!(
        label.starts_with("fn within_radius(tag: String, position: Vec3, radius: number)"),
        "{label}"
    );
    assert_eq!(parameter, "position: Vec3");
    let words = sindri_decay::reference::member_entry("World", "within_radius").unwrap();
    let help = help("World.within_radius(|");
    assert_eq!(help["signatures"][0]["documentation"]["value"], words.text);
    assert_eq!(shown("clamp(1.0, 2.0, |").1.split(':').count(), 2);
    // Past its last parameter there is none to point at.
    assert_eq!(shown("World.find(\"a\", |)").1, "");
}

#[test]
fn nothing_is_shown_where_nothing_is_called() {
    for line in [
        "dim(1.0, true)|;",
        "let a = (1.0 + |);",
        "if (dt > |) { }",
        "nobody(|)",
        "dt(|)",
        "dim( // here|",
    ] {
        assert_eq!(help(line), Value::Null, "{line}");
    }
}
