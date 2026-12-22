//! A name with what is known about it beyond its type: what its parameters are
//! called, and what the engine's reference says it is for.

use decay_semantic::{ExternalSymbol, Type};
use decay_syntax::{FunctionDecl, Item, Member, parse};
use serde_json::{Value, json};
use sindri_decay::reference;

use crate::{Server, support, symbol_type, values};

pub(crate) struct Described {
    name: String,
    symbol: ExternalSymbol,
    /// Its parameters' names, or none when nothing says them.
    params: Vec<String>,
    text: Option<&'static str>,
}

impl Server {
    /// What is known of `symbol`, reached as `name` through `chain`.
    pub(crate) fn described(
        &self,
        source: &str,
        offset: usize,
        chain: &[String],
        name: &str,
        symbol: ExternalSymbol,
    ) -> Described {
        // Its own words first: a script's name is its own, whatever the host
        // calls something.
        let (own, entry) = match chain {
            [] => (
                declared_params(source, offset, name),
                reference::global_entry(name),
            ),
            [this] if this == "this" => (None, reference::this_entry(name)),
            [event] if name == decay_semantic::EMIT => (event_params(source, event), None),
            _ => match self.type_of_chain(source, offset, chain) {
                Some(Type::Named(owner)) => (
                    method_params(source, &owner, name),
                    reference::member_entry(&owner, name),
                ),
                _ => (None, None),
            },
        };
        let (params, text) = match (own, entry) {
            (Some(own), _) => (own, None),
            (None, Some(entry)) => (
                entry.params.iter().map(|&param| param.to_owned()).collect(),
                Some(entry.text),
            ),
            (None, None) => {
                let namespace = chain.is_empty().then(|| reference::type_entry(name));
                (Vec::new(), namespace.flatten().map(|entry| entry.text))
            }
        };
        Described {
            name: name.to_owned(),
            symbol,
            params,
            text,
        }
    }

    /// The type of the value at the end of `chain`.
    fn type_of_chain(&self, source: &str, offset: usize, chain: &[String]) -> Option<Type> {
        let (last, before) = chain.split_last()?;
        if before.is_empty() {
            let analysis = decay_semantic::analyze_with_environment(source, &self.environment);
            return values::local_type(&analysis, last, offset)
                .or_else(|| self.root_symbol_type(source, offset, last));
        }
        self.members_for_chain(source, offset, before)
            .into_iter()
            .find(|(name, _)| name == last)
            .map(|(_, symbol)| symbol_type(symbol))
    }
}

fn names(function: &FunctionDecl) -> Vec<String> {
    let params = function.params.iter();
    params.map(|param| param.name.clone()).collect()
}

/// The parameters of the function called `name` that the script around
/// `offset`, or the file, declares.
fn declared_params(source: &str, offset: usize, name: &str) -> Option<Vec<String>> {
    let member = support::container_at(source, offset)
        .into_iter()
        .flat_map(|container| container.members)
        .find_map(|member| match member {
            Member::Function(function) if function.name == name => Some(names(&function)),
            _ => None,
        });
    member.or_else(|| {
        let mut items = parse(source).program.items.into_iter();
        items.find_map(|item| match item {
            Item::Function(function) if function.name == name => Some(names(&function)),
            _ => None,
        })
    })
}

fn method_params(source: &str, owner: &str, name: &str) -> Option<Vec<String>> {
    let mut items = parse(source).program.items.into_iter();
    let declared = items.find_map(|item| match item {
        Item::Struct(declared) if declared.name == owner => Some(declared),
        _ => None,
    })?;
    let method = declared.methods.iter().find(|method| method.name == name)?;
    Some(names(method))
}

fn event_params(source: &str, name: &str) -> Option<Vec<String>> {
    let mut items = parse(source).program.items.into_iter();
    items.find_map(|item| match item {
        Item::Event(event) if event.name == name => {
            Some(event.params.into_iter().map(|param| param.name).collect())
        }
        _ => None,
    })
}

impl Described {
    /// The declaration as it would be written, and where in it each
    /// parameter is.
    fn declaration(&self) -> (String, Vec<[usize; 2]>) {
        let function = match &self.symbol {
            ExternalSymbol::Value(ty) | ExternalSymbol::ReadOnlyValue(ty) => {
                return (format!("{}: {}", self.name, ty.display_name()), Vec::new());
            }
            ExternalSymbol::Function(function) => function,
        };
        let mut text = format!("fn {}(", self.name);
        let mut places = Vec::new();
        for (index, ty) in function.params.iter().enumerate() {
            if index > 0 {
                text.push_str(", ");
            }
            let start = text.len();
            // Names that do not match the call are about something else.
            if self.params.len() == function.params.len() {
                text.push_str(&self.params[index]);
                text.push_str(": ");
            }
            text.push_str(&ty.display_name());
            places.push([start, text.len()]);
        }
        text.push(')');
        if function.return_type != Type::Unit {
            text.push_str(" -> ");
            text.push_str(&function.return_type.display_name());
        }
        (text, places)
    }

    pub(crate) fn hover(&self) -> Value {
        let mut value = format!("```decay\n{}\n```", self.declaration().0);
        if matches!(self.symbol, ExternalSymbol::ReadOnlyValue(_)) {
            value.push_str("\nRead-only.");
        }
        if let Some(text) = self.text {
            value.push_str("\n\n");
            value.push_str(text);
        }
        json!({"contents":{"kind":"markdown","value":value}})
    }

    /// `None` for a value, which takes nothing.
    pub(crate) fn signature_help(&self, argument: usize) -> Option<Value> {
        if !matches!(self.symbol, ExternalSymbol::Function(_)) {
            return None;
        }
        // Names and types are ASCII, so bytes are the UTF-16 units asked for.
        let (label, places) = self.declaration();
        let parameters: Vec<_> = places.iter().map(|place| json!({"label":place})).collect();
        let mut signature = json!({"label":label,"parameters":parameters});
        if let Some(text) = self.text {
            signature["documentation"] = json!({"kind":"markdown","value":text});
        }
        Some(json!({
            "signatures":[signature],
            "activeSignature":0,
            "activeParameter":argument
        }))
    }
}
