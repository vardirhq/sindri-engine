//! What a name under the cursor is, and what the call around it takes.

use decay_semantic::ExternalSymbol;
use serde_json::{Value, json};

use crate::cursor::call_around;
use crate::support::{
    self, completion_chain, container_members, enum_hover, enums, event_hover, events,
    struct_hover, structs, word_at,
};
use crate::{Server, constants, values};

impl Server {
    pub(crate) fn hover(&self, params: &Value) -> Value {
        let Some((source, offset)) = self.source_and_offset(params) else {
            return Value::Null;
        };
        let Some(word) = word_at(&source, offset) else {
            return Value::Null;
        };
        if let (Some(chain), _) = completion_chain(&source[..offset])
            && let Some((_, symbol)) = self
                .members_for_chain(&source, offset, &chain)
                .into_iter()
                .find(|(name, _)| name == word)
        {
            return self
                .described(&source, offset, &chain, word, symbol)
                .hover();
        }
        if let Some(ty) = values::local_type(
            &decay_semantic::analyze_with_environment(&source, &self.environment),
            word,
            offset,
        ) {
            return json!({"contents":{"kind":"markdown","value":format!(
                "```decay\n{word}: {}\n```",
                ty.display_name()
            )}});
        }
        if let Some((_, symbol)) = support::shared_functions(&source)
            .into_iter()
            .find(|(name, _)| name == word)
        {
            return self.described(&source, offset, &[], word, symbol).hover();
        }
        if let Some((_, symbol)) = self.environment.globals().find(|(name, _)| *name == word) {
            return self
                .described(&source, offset, &[], word, symbol.clone())
                .hover();
        }
        if let Some((name, variants)) = enums(&self.environment, &source)
            .into_iter()
            .find(|(name, _)| name == word)
        {
            return enum_hover(&name, &variants);
        }
        if let Some((name, fields)) = structs(&self.environment, &source)
            .into_iter()
            .find(|(name, _)| name == word)
        {
            return struct_hover(&name, &fields);
        }
        if let Some((name, params)) = events(&self.environment, &source)
            .into_iter()
            .find(|(name, _)| name == word)
        {
            return event_hover(&name, &params);
        }
        if let Some((name, value)) = constants::constants(&self.environment, &source)
            .into_iter()
            .find(|(name, _)| name == word)
        {
            return constants::constant_hover(&name, &value);
        }
        if let Some((_, symbol)) = container_members(&source, offset)
            .into_iter()
            .find(|(name, _)| name == word)
        {
            return self.described(&source, offset, &[], word, symbol).hover();
        }
        if support::keywords().any(|keyword| keyword == word) {
            return json!({
                "contents":{"kind":"markdown","value":format!("`{word}` · Decay keyword")}
            });
        }
        Value::Null
    }

    /// What the call around the cursor takes, and which argument is next.
    pub(crate) fn signature_help(&self, params: &Value) -> Value {
        let Some((source, offset)) = self.source_and_offset(params) else {
            return Value::Null;
        };
        let Some((callee, argument)) = call_around(&source[..offset]) else {
            return Value::Null;
        };
        let mut chain: Vec<String> = callee.split('.').map(str::to_owned).collect();
        let Some(name) = chain.pop() else {
            return Value::Null;
        };
        let symbol = if chain.is_empty() {
            self.callable(&source, offset, &name)
        } else {
            self.members_for_chain(&source, offset, &chain)
                .into_iter()
                .find(|(member, _)| *member == name)
                .map(|(_, symbol)| symbol)
        };
        symbol
            .and_then(|symbol| {
                self.described(&source, offset, &chain, &name, symbol)
                    .signature_help(argument)
            })
            .unwrap_or(Value::Null)
    }

    /// What `name(` calls: the script's own function, the file's, then the
    /// project's or the host's.
    fn callable(&self, source: &str, offset: usize, name: &str) -> Option<ExternalSymbol> {
        container_members(source, offset)
            .into_iter()
            .chain(support::shared_functions(source))
            .find(|(own, _)| own == name)
            .map(|(_, symbol)| symbol)
            .or_else(|| {
                self.environment
                    .globals()
                    .find(|(global, _)| *global == name)
                    .map(|(_, symbol)| symbol.clone())
            })
    }
}
