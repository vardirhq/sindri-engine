mod check;
mod constants;
mod diagnostics;
mod project;
mod protocol;
mod rpc;
mod support;
mod symbols;
mod values;

#[cfg(test)]
mod lifecycle_tests;
#[cfg(test)]
mod runtime_agreement_tests;
#[cfg(test)]
mod session_tests;

use std::{
    collections::HashMap,
    io::{self, Write},
    path::PathBuf,
};

use decay_semantic::{Environment, ExternalSymbol};
use diagnostics::StructuredDiagnostic;
use project::ProjectIndex;
use protocol::write_message;
use serde_json::{Value, json};
use support::{
    completion_chain, completion_item, container_members, emit_symbol, enum_hover, enums,
    event_hover, events, hover_symbol, initialization_root, offset_at, state_fields, states,
    string_argument, struct_hover, structs, symbol_completion, type_members, word_at,
};

#[derive(Clone)]
struct Document {
    text: String,
    version: i64,
}

struct Server {
    documents: HashMap<String, Document>,
    environment: Environment,
    root: Option<PathBuf>,
    project: ProjectIndex,
    initialized: bool,
    shutdown: bool,
}

impl Server {
    fn new() -> Self {
        Self {
            documents: HashMap::new(),
            environment: sindri_decay::environment(),
            root: None,
            project: ProjectIndex::default(),
            initialized: false,
            shutdown: false,
        }
    }

    fn handle(&mut self, message: &Value, output: &mut impl Write) -> io::Result<bool> {
        let method = message
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let id = message.get("id").cloned();
        match rpc::gate(message, self.initialized, self.shutdown) {
            rpc::Gate::Handle => {}
            rpc::Gate::Reject(code, reason) => {
                rpc::error(output, &id.unwrap_or(Value::Null), code, reason)?;
                return Ok(true);
            }
            rpc::Gate::Drop => return Ok(true),
        }
        let params = message.get("params").cloned().unwrap_or(Value::Null);

        match method {
            "initialize" => self.initialize(id, &params, output)?,
            "initialized" => {}
            "shutdown" => {
                self.shutdown = true;
                if let Some(id) = id {
                    write_message(output, &json!({"jsonrpc":"2.0","id":id,"result":null}))?;
                }
            }
            "exit" => return Ok(false),
            "textDocument/didOpen" => self.did_open(&params, output)?,
            "textDocument/didChange" => self.did_change(&params, output)?,
            "textDocument/didSave" => self.did_save(&params, output)?,
            "textDocument/didClose" => self.did_close(&params, output)?,
            "workspace/didChangeWatchedFiles" => self.did_change_watched_files(output)?,
            "textDocument/completion" => {
                Self::respond(id, self.completion(&params), output)?;
            }
            "textDocument/hover" => {
                Self::respond(id, self.hover(&params), output)?;
            }
            "textDocument/documentSymbol" => {
                Self::respond(id, self.document_symbols(&params), output)?;
            }
            _ => {
                if let Some(id) = id {
                    let reason = format!("unsupported method {method:?}");
                    rpc::error(output, &id, rpc::METHOD_NOT_FOUND, &reason)?;
                }
            }
        }
        Ok(true)
    }

    fn initialize(
        &mut self,
        id: Option<Value>,
        params: &Value,
        output: &mut impl Write,
    ) -> io::Result<()> {
        self.initialized = true;
        self.root = initialization_root(params);
        self.project = ProjectIndex::scan(self.root.as_deref());
        self.environment = check::environment_for(self.root.as_deref());
        Self::respond(
            id,
            json!({
                "serverInfo": { "name": "decay-lsp", "version": env!("CARGO_PKG_VERSION") },
                "capabilities": {
                    "textDocumentSync": {
                        "openClose": true,
                        "change": 1,
                        "save": true
                    },
                    "completionProvider": { "triggerCharacters": [".", "\""] },
                    "hoverProvider": true,
                    "documentSymbolProvider": true
                }
            }),
            output,
        )
    }

    fn respond(id: Option<Value>, result: Value, output: &mut impl Write) -> io::Result<()> {
        if let Some(id) = id {
            let mut response = serde_json::Map::new();
            response.insert("jsonrpc".to_owned(), Value::String("2.0".to_owned()));
            response.insert("id".to_owned(), id);
            response.insert("result".to_owned(), result);
            write_message(output, &Value::Object(response))?;
        }
        Ok(())
    }

    fn did_open(&mut self, params: &Value, output: &mut impl Write) -> io::Result<()> {
        if let (Some(uri), Some(text)) = (
            params.pointer("/textDocument/uri").and_then(Value::as_str),
            params.pointer("/textDocument/text").and_then(Value::as_str),
        ) {
            let version = params
                .pointer("/textDocument/version")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            self.documents.insert(
                uri.to_owned(),
                Document {
                    text: text.to_owned(),
                    version,
                },
            );
            self.publish_diagnostics(uri, text, output)?;
        }
        Ok(())
    }

    fn did_change(&mut self, params: &Value, output: &mut impl Write) -> io::Result<()> {
        if let Some(uri) = params.pointer("/textDocument/uri").and_then(Value::as_str)
            // Each change is the whole document, and they apply in order.
            && let Some(text) = params
                .get("contentChanges")
                .and_then(Value::as_array)
                .and_then(|changes| changes.last()?.get("text")?.as_str())
        {
            let version = params
                .pointer("/textDocument/version")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let stale = self
                .documents
                .get(uri)
                .is_some_and(|document| version <= document.version);
            if !stale {
                self.documents.insert(
                    uri.to_owned(),
                    Document {
                        text: text.to_owned(),
                        version,
                    },
                );
                self.publish_diagnostics(uri, text, output)?;
            }
        }
        Ok(())
    }

    fn did_save(&mut self, params: &Value, output: &mut impl Write) -> io::Result<()> {
        if let Some(uri) = params.pointer("/textDocument/uri").and_then(Value::as_str)
            && let Some(document) = self.documents.get(uri)
        {
            self.publish_diagnostics(uri, &document.text, output)?;
        }
        Ok(())
    }

    fn did_close(&mut self, params: &Value, output: &mut impl Write) -> io::Result<()> {
        if let Some(uri) = params.pointer("/textDocument/uri").and_then(Value::as_str) {
            self.documents.remove(uri);
            write_message(
                output,
                &json!({
                    "jsonrpc":"2.0",
                    "method":"textDocument/publishDiagnostics",
                    "params":{"uri":uri,"diagnostics":[]}
                }),
            )?;
        }
        Ok(())
    }

    fn did_change_watched_files(&mut self, output: &mut impl Write) -> io::Result<()> {
        self.project = ProjectIndex::scan(self.root.as_deref());
        // A script added, renamed or given a new field changes what every
        // other script may say about it.
        self.environment = check::environment_for(self.root.as_deref());
        // That includes the ones already open, whose errors may now be fixed
        // or only just have begun.
        let mut open = self.documents.iter().collect::<Vec<_>>();
        open.sort_unstable_by_key(|(uri, _)| *uri);
        for (uri, document) in open {
            self.publish_diagnostics(uri, &document.text, output)?;
        }
        Ok(())
    }

    fn publish_diagnostics(
        &self,
        uri: &str,
        source: &str,
        output: &mut impl Write,
    ) -> io::Result<()> {
        let analysis = decay_semantic::analyze_with_environment(source, &self.environment);
        let diagnostics = analysis
            .diagnostics
            .into_iter()
            .map(StructuredDiagnostic::from_compiler)
            .map(|diagnostic| diagnostic.lsp_json(source))
            .collect::<Vec<_>>();
        write_message(
            output,
            &json!({
                "jsonrpc":"2.0",
                "method":"textDocument/publishDiagnostics",
                "params":{"uri":uri,"diagnostics":diagnostics}
            }),
        )
    }

    fn completion(&self, params: &Value) -> Value {
        let Some((source, offset)) = self.source_and_offset(params) else {
            return json!([]);
        };
        let before = &source[..offset.min(source.len())];

        if string_argument(before, "World.find").is_some() {
            return Value::Array(
                self.project
                    .entity_names
                    .iter()
                    .map(|id| completion_item(id, 12, Some("Scene entity")))
                    .collect(),
            );
        }
        if string_argument(before, "Audio.play").is_some()
            || string_argument(before, "Audio.loop").is_some()
        {
            return Value::Array(
                self.project
                    .audio_assets
                    .iter()
                    .map(|asset| completion_item(asset, 17, Some("Project audio asset")))
                    .collect(),
            );
        }

        let (chain, prefix) = completion_chain(before);
        if let Some(chain) = chain {
            return Value::Array(
                self.members_for_chain(&source, offset, &chain)
                    .into_iter()
                    .filter(|(name, _)| name.starts_with(&prefix))
                    .map(|(name, symbol)| symbol_completion(&name, &symbol))
                    .collect(),
            );
        }

        let mut items = support::keywords()
            .map(|keyword| completion_item(keyword, 14, Some("Decay keyword")))
            .collect::<Vec<_>>();
        items.extend(
            self.environment
                .globals()
                .map(|(name, symbol)| symbol_completion(name, symbol)),
        );
        items.extend(
            container_members(&source)
                .into_iter()
                .map(|(name, symbol)| symbol_completion(&name, &symbol)),
        );
        items.extend(
            events(&self.environment, &source)
                .into_iter()
                .map(|(name, _)| completion_item(&name, 24, Some("event"))),
        );
        items.extend(
            enums(&self.environment, &source)
                .into_iter()
                .map(|(name, _)| completion_item(&name, 13, Some("enum"))),
        );
        items.extend(
            structs(&self.environment, &source)
                .into_iter()
                .map(|(name, _)| completion_item(&name, 22, Some("struct"))),
        );
        items.extend(
            constants::constants(&self.environment, &source)
                .into_iter()
                .map(|(name, value)| {
                    let detail = format!("const {}", value.ty().display_name());
                    completion_item(&name, 21, Some(&detail))
                }),
        );
        items.extend(
            states(&self.environment, &source)
                .into_iter()
                .filter(|name| self.environment.globals().all(|(global, _)| global != name))
                .map(|name| completion_item(&name, 23, Some("state"))),
        );
        Value::Array(items)
    }

    fn hover(&self, params: &Value) -> Value {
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
            return hover_symbol(word, &symbol);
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
        if let Some((_, symbol)) = self.environment.globals().find(|(name, _)| *name == word) {
            return hover_symbol(word, symbol);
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
        if let Some((_, symbol)) = container_members(&source)
            .into_iter()
            .find(|(name, _)| name == word)
        {
            return hover_symbol(word, &symbol);
        }
        if support::keywords().any(|keyword| keyword == word) {
            return json!({
                "contents":{"kind":"markdown","value":format!("`{word}` · Decay keyword")}
            });
        }
        Value::Null
    }

    fn document_symbols(&self, params: &Value) -> Value {
        let Some(uri) = params.pointer("/textDocument/uri").and_then(Value::as_str) else {
            return json!([]);
        };
        self.documents
            .get(uri)
            .map_or_else(|| json!([]), |document| symbols::outline(&document.text))
    }

    fn source_and_offset(&self, params: &Value) -> Option<(String, usize)> {
        let uri = params.pointer("/textDocument/uri")?.as_str()?;
        let source = self.documents.get(uri)?.text.clone();
        let line = usize::try_from(params.pointer("/position/line")?.as_u64()?).ok()?;
        let character = usize::try_from(params.pointer("/position/character")?.as_u64()?).ok()?;
        let offset = offset_at(&source, line, character);
        Some((source, offset))
    }

    fn members_for_chain(
        &self,
        source: &str,
        offset: usize,
        chain: &[String],
    ) -> Vec<(String, ExternalSymbol)> {
        let Some(first) = chain.first() else {
            return Vec::new();
        };
        if let Some(members) = values::held_members(&self.environment, source, offset, chain) {
            return members;
        }
        if chain.len() == 1
            && let Some((_, params)) = events(&self.environment, source)
                .into_iter()
                .find(|(name, _)| name == first)
        {
            return vec![(decay_semantic::EMIT.to_owned(), emit_symbol(&params))];
        }
        if chain.len() == 1
            && let Some((name, variants)) = enums(&self.environment, source)
                .into_iter()
                .find(|(name, _)| name == first)
        {
            return variants
                .into_iter()
                .map(|variant| {
                    (
                        variant,
                        ExternalSymbol::Value(decay_semantic::Type::Named(name.clone())),
                    )
                })
                .collect();
        }
        if chain.len() == 1 && first != "this" {
            let mut members = state_fields(&self.environment, source, first);
            if let Some(host) = self
                .root_symbol_type(source, first)
                .and_then(|ty| type_members(&self.environment, &ty))
            {
                members.extend(
                    host.members()
                        .map(|(name, symbol)| (name.to_owned(), symbol.clone())),
                );
            }
            if !members.is_empty() {
                return members;
            }
        }
        let mut current = if first == "this" {
            None
        } else {
            self.root_symbol_type(source, first)
        };

        if chain.len() == 1 && first == "this" {
            let mut members = self
                .environment
                .this()
                .members()
                .map(|(name, symbol)| (name.to_owned(), symbol.clone()))
                .collect::<Vec<_>>();
            members.extend(container_members(source));
            return members;
        }

        // The root is already resolved; walk only its members, the language's
        // as well as the host's: a position is the host's, its `x` is not.
        let analysis = decay_semantic::analyze_with_environment(source, &self.environment);
        let declared = values::Declared::of(&analysis);
        for segment in &chain[1..] {
            current = if first == "this" && current.is_none() {
                self.environment
                    .this()
                    .member(segment)
                    .cloned()
                    .or_else(|| {
                        container_members(source)
                            .into_iter()
                            .find(|(name, _)| name == segment)
                            .map(|(_, symbol)| symbol)
                    })
                    .map(symbol_type)
            } else {
                current
                    .as_ref()
                    .and_then(|ty| values::member_type(&self.environment, ty, segment, &declared))
            };
            if current.is_none() {
                return Vec::new();
            }
        }

        current.map_or_else(Vec::new, |ty| {
            values::members(&self.environment, &ty, &declared)
        })
    }

    fn root_symbol_type(&self, source: &str, name: &str) -> Option<decay_semantic::Type> {
        self.environment
            .globals()
            .find(|(candidate, _)| *candidate == name)
            .map(|(_, symbol)| symbol_type(symbol.clone()))
            .or_else(|| {
                container_members(source)
                    .into_iter()
                    .find(|(candidate, _)| candidate == name)
                    .map(|(_, symbol)| symbol_type(symbol))
            })
    }
}

fn symbol_type(symbol: ExternalSymbol) -> decay_semantic::Type {
    match symbol {
        ExternalSymbol::Value(ty) | ExternalSymbol::ReadOnlyValue(ty) => ty,
        ExternalSymbol::Function(function) => function.return_type,
    }
}

fn main() -> io::Result<()> {
    let mut arguments = std::env::args().skip(1);
    match arguments.next().as_deref() {
        Some("--check") => {
            let mut json_output = false;
            let paths = arguments
                .filter_map(|argument| {
                    if argument == "--json" {
                        json_output = true;
                        None
                    } else {
                        Some(PathBuf::from(argument))
                    }
                })
                .collect::<Vec<_>>();
            let paths = if paths.is_empty() {
                vec![PathBuf::from(".")]
            } else {
                paths
            };
            if !check::run(&paths, json_output)? {
                std::process::exit(1);
            }
            Ok(())
        }
        Some(argument) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "unknown argument {argument:?}; usage: decay-lsp [--check [--json] <file-or-directory> ...]"
            ),
        )),
        None => run_server(),
    }
}

fn run_server() -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let code = rpc::serve(&mut stdin.lock(), &mut stdout.lock())?;
    if code != 0 {
        std::process::exit(code);
    }
    Ok(())
}

#[cfg(test)]
mod spatial_tests;
