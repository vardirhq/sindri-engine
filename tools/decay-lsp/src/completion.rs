//! What to offer at the cursor.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use decay_semantic::{Binding, Type};
use serde_json::{Value, json};

use crate::cursor::{Cursor, cursor};
use crate::support::{
    self, completion_chain, completion_item, container_members, enums, events, states, structs,
    symbol_completion,
};
use crate::{Server, constants, project::ProjectIndex};

/// What the project calls the things this argument of a host call names, and
/// what one of them is. `None` for text that names nothing in the project.
fn named_things<'a>(
    project: &'a ProjectIndex,
    call: &str,
    argument: usize,
) -> Option<(&'a BTreeSet<String>, u8, &'static str)> {
    const VALUE: u8 = 12;
    const FILE: u8 = 17;
    Some(match (call, argument) {
        ("World.find", 0) => (&project.entity_names, VALUE, "Scene entity"),
        ("World.with_tag" | "World.within_radius", 0) | ("World.has_tag", 1) => {
            (&project.tags, VALUE, "Tag")
        }
        ("Audio.play" | "Audio.loop" | "Audio.prepare", 0)
        | ("Audio.play_on" | "Audio.loop_on" | "Audio.loop_from", 1) => {
            (&project.audio_assets, FILE, "Project audio asset")
        }
        ("Scene.go" | "Scene.restart" | "Scene.unload", 0) => (&project.scenes, FILE, "Scene"),
        (
            "Action.axis" | "Action.bindings" | "Action.held" | "Action.pressed" | "Action.rebind"
            | "Action.released" | "Action.vector",
            0,
        ) => (&project.actions, VALUE, "Input action"),
        _ => return None,
    })
}

/// Everything offered so far. A name is offered once, as whatever it means
/// here, so the nearest meaning is added first and listed first.
#[derive(Default)]
struct Offered {
    names: HashSet<String>,
    items: Vec<Value>,
}

impl Offered {
    fn add(&mut self, rank: u8, mut item: Value) {
        let Some(name) = item["label"].as_str() else {
            return;
        };
        if self.names.insert(name.to_owned()) {
            item["sortText"] = json!(format!("{rank}{name}"));
            self.items.push(item);
        }
    }
}

impl Server {
    pub(crate) fn completion(&self, params: &Value) -> Value {
        let Some((source, offset)) = self.source_and_offset(params) else {
            return json!([]);
        };
        let before = &source[..offset.min(source.len())];
        match cursor(before) {
            Cursor::Code => {}
            Cursor::Comment => return json!([]),
            Cursor::Text(argument) => {
                let named = argument
                    .and_then(|(call, argument)| named_things(&self.project, &call, argument));
                return named.map_or_else(
                    || json!([]),
                    |(names, kind, detail)| {
                        names
                            .iter()
                            .map(|name| completion_item(name, kind, Some(detail)))
                            .collect()
                    },
                );
            }
        }

        let (chain, prefix) = completion_chain(before);
        if let Some(chain) = chain {
            return self
                .members_for_chain(&source, offset, &chain)
                .into_iter()
                .filter(|(name, _)| name.starts_with(&prefix))
                .map(|(name, symbol)| symbol_completion(&name, &symbol))
                .collect();
        }
        self.names_in_scope(&source, offset)
    }

    /// Every name that means something at `offset`, nearest first.
    fn names_in_scope(&self, source: &str, offset: usize) -> Value {
        let mut offered = Offered::default();
        for (name, ty) in self.locals(source, offset) {
            let detail = ty.display_name();
            offered.add(0, completion_item(&name, 6, Some(&detail)));
        }
        for (name, symbol) in container_members(source, offset) {
            offered.add(1, symbol_completion(&name, &symbol));
        }
        for (name, symbol) in support::shared_functions(source) {
            offered.add(2, symbol_completion(&name, &symbol));
        }
        for (name, symbol) in self.environment.globals() {
            offered.add(2, symbol_completion(name, symbol));
        }
        for (name, _) in events(&self.environment, source) {
            offered.add(2, completion_item(&name, 24, Some("event")));
        }
        for (name, _) in enums(&self.environment, source) {
            offered.add(2, completion_item(&name, 13, Some("enum")));
        }
        for (name, _) in structs(&self.environment, source) {
            offered.add(2, completion_item(&name, 22, Some("struct")));
        }
        for (name, value) in constants::constants(&self.environment, source) {
            let detail = format!("const {}", value.ty().display_name());
            offered.add(2, completion_item(&name, 21, Some(&detail)));
        }
        for name in states(&self.environment, source) {
            offered.add(2, completion_item(&name, 23, Some("state")));
        }
        for keyword in support::keywords() {
            offered.add(3, completion_item(keyword, 14, Some("Decay keyword")));
        }
        Value::Array(offered.items)
    }

    /// The locals, parameters and loop bindings in scope at `offset`, each
    /// name as its nearest binding.
    fn locals(&self, source: &str, offset: usize) -> BTreeMap<String, Type> {
        let members: HashSet<_> = container_members(source, offset)
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        let analysis = decay_semantic::analyze_with_environment(source, &self.environment);
        let mut nearest: BTreeMap<&str, &Binding> = BTreeMap::new();
        let widest = |binding: &Binding| binding.scope.end - binding.scope.start;
        for binding in &analysis.bindings {
            let visible = binding.scope.start <= offset
                && offset <= binding.scope.end
                && binding.declared < offset
                && binding.name != "this";
            if visible
                && nearest
                    .get(binding.name.as_str())
                    .is_none_or(|held| widest(binding) <= widest(held))
            {
                nearest.insert(&binding.name, binding);
            }
        }
        // A field is a binding of its script, the widest there is.
        let script = support::container_span(source, offset);
        nearest
            .into_iter()
            .filter(|(name, binding)| !(members.contains(*name) && Some(binding.scope) == script))
            .map(|(name, binding)| (name.to_owned(), binding.ty.clone()))
            .collect()
    }
}
