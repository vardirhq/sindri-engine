use std::path::PathBuf;

use decay_semantic::{Environment, ExternalSymbol, FunctionType, Type};
use decay_syntax::{ContainerDecl, FunctionDecl, Item, Member, Span, parse};
use serde_json::{Value, json};

/// Decay's reserved words, read from the parser's own table so completion and
/// hover cannot offer a word the compiler does not reserve, or miss one it does.
pub(crate) fn keywords() -> impl Iterator<Item = &'static str> {
    decay_syntax::vocabulary::KEYWORDS
        .iter()
        .map(|(word, _)| *word)
}

pub(crate) fn type_members<'a>(
    environment: &'a Environment,
    ty: &Type,
) -> Option<&'a decay_semantic::HostType> {
    match ty {
        Type::Named(name) => environment.get_type(name),
        _ => None,
    }
}

/// The script or component `offset` is in. Its end is not trusted: a file
/// being typed into may have lost it, so it is the last item begun by then.
pub(crate) fn container_at(source: &str, offset: usize) -> Option<ContainerDecl> {
    let last = parse(source)
        .program
        .items
        .into_iter()
        .rfind(|item| item.span().start <= offset)?;
    match last {
        Item::Script(container) | Item::Component(container) => Some(container),
        _ => None,
    }
}

pub(crate) fn container_span(source: &str, offset: usize) -> Option<Span> {
    container_at(source, offset).map(|container| container.span)
}

/// The fields and functions of the script around `offset`.
pub(crate) fn container_members(source: &str, offset: usize) -> Vec<(String, ExternalSymbol)> {
    let Some(container) = container_at(source, offset) else {
        return Vec::new();
    };
    container
        .members
        .iter()
        // A handler is run by the host when its event is emitted; it is not
        // a name the script can reach.
        .filter(
            |member| !matches!(member, Member::Function(function) if function.handles.is_some()),
        )
        .map(|member| match member {
            Member::Field(field) => (
                field.name.clone(),
                ExternalSymbol::Value(field.ty.as_ref().map_or(Type::Unknown, Type::from_ref)),
            ),
            Member::Function(function) => (function.name.clone(), function_symbol(function)),
        })
        .collect()
}

fn function_symbol(function: &FunctionDecl) -> ExternalSymbol {
    ExternalSymbol::Function(FunctionType {
        params: function
            .params
            .iter()
            .map(|param| param.ty.as_ref().map_or(Type::Unknown, Type::from_ref))
            .collect(),
        return_type: function
            .return_type
            .as_ref()
            .map_or(Type::Unit, Type::from_ref),
    })
}

/// The functions the file declares outside any script, which the project's
/// environment only knows once they are saved.
pub(crate) fn shared_functions(source: &str) -> Vec<(String, ExternalSymbol)> {
    parse(source)
        .program
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Function(function) => Some((function.name.clone(), function_symbol(function))),
            _ => None,
        })
        .collect()
}

pub(crate) fn completion_chain(before: &str) -> (Option<Vec<String>>, String) {
    let tail = before
        .chars()
        .rev()
        .take_while(|character| {
            character.is_ascii_alphanumeric() || *character == '_' || *character == '.'
        })
        .collect::<String>()
        .chars()
        .rev()
        .collect::<String>();
    if !tail.contains('.') {
        return (None, tail);
    }
    let mut parts = tail.split('.').map(str::to_owned).collect::<Vec<_>>();
    let prefix = parts.pop().unwrap_or_default();
    (Some(parts), prefix)
}

/// Every event the file may emit: the project's, and its own.
pub(crate) fn events(environment: &Environment, source: &str) -> Vec<(String, Vec<Type>)> {
    let mut events: Vec<(String, Vec<Type>)> = environment
        .events()
        .map(|(name, params)| (name.to_owned(), params.to_vec()))
        .collect();
    for item in parse(source).program.items {
        if let Item::Event(event) = item
            && !events.iter().any(|(name, _)| *name == event.name)
        {
            let params = event
                .params
                .iter()
                .map(|param| param.ty.as_ref().map_or(Type::Unknown, Type::from_ref))
                .collect();
            events.push((event.name, params));
        }
    }
    events
}

/// A state's fields, the project's and the file's own: what `Game.` offers
/// beyond the namespace itself.
pub(crate) fn state_fields(
    environment: &Environment,
    source: &str,
    state: &str,
) -> Vec<(String, ExternalSymbol)> {
    let mut fields: Vec<(String, ExternalSymbol)> = environment
        .state_fields(state)
        .map(|(name, field)| (name.to_owned(), ExternalSymbol::Value(field.ty.clone())))
        .collect();
    for item in parse(source).program.items {
        let Item::State(declared) = item else {
            continue;
        };
        if declared.name != state {
            continue;
        }
        for field in declared.fields {
            if !fields.iter().any(|(name, _)| *name == field.name) {
                let ty = field.ty.as_ref().map_or(Type::Unknown, Type::from_ref);
                fields.push((field.name, ExternalSymbol::Value(ty)));
            }
        }
    }
    fields
}

/// Every enum the file may name, with its variants: the project's, and its
/// own, which win where both declare one.
pub(crate) fn enums(environment: &Environment, source: &str) -> Vec<(String, Vec<String>)> {
    let mut found: Vec<(String, Vec<String>)> = parse(source)
        .program
        .items
        .into_iter()
        .filter_map(|item| match item {
            Item::Enum(declared) => Some((
                declared.name,
                declared
                    .variants
                    .into_iter()
                    .map(|(name, _)| name)
                    .collect(),
            )),
            _ => None,
        })
        .collect();
    for (name, variants) in environment.enums() {
        if !found.iter().any(|(known, _)| known == name) {
            found.push((name.to_owned(), variants.to_vec()));
        }
    }
    found.sort();
    found
}

/// How an enum reads on hover: its declaration.
pub(crate) fn enum_hover(name: &str, variants: &[String]) -> Value {
    json!({"contents":{"kind":"markdown","value":format!(
        "```decay\nenum {name} {{ {} }}\n```",
        variants.join(", ")
    )}})
}

/// Every struct the file may name, with its fields and their types: the
/// project's, and its own, which win where both declare one.
pub(crate) fn structs(
    environment: &Environment,
    source: &str,
) -> Vec<(String, Vec<(String, String)>)> {
    let mut found: Vec<(String, Vec<(String, String)>)> = parse(source)
        .program
        .items
        .into_iter()
        .filter_map(|item| match item {
            Item::Struct(declared) => Some((
                declared.name,
                declared
                    .fields
                    .iter()
                    .map(|field| {
                        let ty = decay_semantic::Type::from_ref(&field.ty);
                        let mut shown = ty.display_name().into_owned();
                        // A default as it was written, after the type.
                        if let Some(default) = &field.default
                            && let Some(text) = source.get(default.span.start..default.span.end)
                        {
                            shown = format!("{shown} = {text}");
                        }
                        (field.name.clone(), shown)
                    })
                    .collect(),
            )),
            _ => None,
        })
        .collect();
    for (name, fields) in environment.structs() {
        if !found.iter().any(|(known, _)| known == name) {
            let fields = fields
                .iter()
                .map(|(field, ty)| (field.clone(), ty.display_name().into_owned()))
                .collect();
            found.push((name.to_owned(), fields));
        }
    }
    found.sort();
    found
}

/// How a struct reads on hover: its declaration.
pub(crate) fn struct_hover(name: &str, fields: &[(String, String)]) -> Value {
    let fields = fields
        .iter()
        .map(|(field, ty)| format!("{field}: {ty}"))
        .collect::<Vec<_>>()
        .join(", ");
    json!({"contents":{"kind":"markdown","value":format!(
        "```decay\nstruct {name} {{ {fields} }}\n```"
    )}})
}

/// Every state name the file may reach.
pub(crate) fn states(environment: &Environment, source: &str) -> Vec<String> {
    let mut names: Vec<String> = environment.states().map(str::to_owned).collect();
    for item in parse(source).program.items {
        if let Item::State(declared) = item
            && !names.contains(&declared.name)
        {
            names.push(declared.name);
        }
    }
    names
}

/// `emit`, the one member an event has.
pub(crate) fn emit_symbol(params: &[Type]) -> ExternalSymbol {
    ExternalSymbol::Function(FunctionType {
        params: params.to_vec(),
        return_type: Type::Unit,
    })
}

/// How an event reads on hover: its declaration.
pub(crate) fn event_hover(name: &str, params: &[Type]) -> Value {
    let carried = params
        .iter()
        .map(Type::display_name)
        .collect::<Vec<_>>()
        .join(", ");
    json!({"contents":{"kind":"markdown","value":format!(
        "```decay\nevent {name}({carried})\n```\nSend one with `{name}.emit(...)`; handle it with `on {name}(...)`."
    )}})
}

pub(crate) fn completion_item(label: &str, kind: u8, detail: Option<&str>) -> Value {
    json!({"label":label,"kind":kind,"detail":detail})
}

pub(crate) fn symbol_completion(name: &str, symbol: &ExternalSymbol) -> Value {
    match symbol {
        ExternalSymbol::Value(ty) | ExternalSymbol::ReadOnlyValue(ty) => {
            json!({"label":name,"kind":6,"detail":format!("{}{}", ty.display_name(), if matches!(symbol, ExternalSymbol::ReadOnlyValue(_)) { " (read-only)" } else { "" })})
        }
        ExternalSymbol::Function(function) => json!({
            "label":name,
            "kind":3,
            "detail":signature(name, function),
            "insertText":function_snippet(name, function),
            "insertTextFormat":2
        }),
    }
}

fn function_snippet(name: &str, function: &FunctionType) -> String {
    if function.params.is_empty() {
        return format!("{name}()");
    }
    let params = (1..=function.params.len())
        .map(|placeholder| format!("${placeholder}"))
        .collect::<Vec<_>>()
        .join(", ");
    format!("{name}({params})")
}

fn signature(name: &str, function: &FunctionType) -> String {
    let params = function
        .params
        .iter()
        .map(Type::display_name)
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "fn {name}({params}) -> {}",
        function.return_type.display_name()
    )
}

pub(crate) fn initialization_root(params: &Value) -> Option<PathBuf> {
    params
        .get("rootPath")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .or_else(|| {
            params
                .get("rootUri")
                .and_then(Value::as_str)
                .and_then(file_uri_to_path)
        })
}

fn file_uri_to_path(uri: &str) -> Option<PathBuf> {
    let path = percent_decode(uri.strip_prefix("file://")?);
    // `file:///C:/games` is `C:/games`: the slash before a drive is the URI's.
    let drive = path.strip_prefix('/').filter(|rest| {
        let mut characters = rest.chars();
        characters
            .next()
            .is_some_and(|letter| letter.is_ascii_alphabetic())
            && characters.next() == Some(':')
    });
    Some(PathBuf::from(drive.unwrap_or(&path)))
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && let Some(digits) = value.get(index + 1..index + 3)
            && let Ok(hex) = u8::from_str_radix(digits, 16)
        {
            output.push(hex);
            index += 3;
        } else {
            output.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&output).into_owned()
}

pub(crate) fn span_range(source: &str, span: Span) -> Value {
    let (start_line, start_character) = position_at(source, span.start);
    let end = span.end.max(span.start.saturating_add(1)).min(source.len());
    let (end_line, end_character) = position_at(source, end);
    json!({
        "start":{"line":start_line,"character":start_character},
        "end":{"line":end_line,"character":end_character}
    })
}

fn position_at(source: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(source.len());
    let prefix = &source[..offset];
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count();
    let line_start = prefix.rfind('\n').map_or(0, |index| index + 1);
    let character = source[line_start..offset].encode_utf16().count();
    (line, character)
}

pub(crate) fn offset_at(source: &str, line: usize, character: usize) -> usize {
    let mut offset = 0;
    for (index, part) in source.split_inclusive('\n').enumerate() {
        if index == line {
            let without_newline = part.strip_suffix('\n').unwrap_or(part);
            let mut utf16 = 0;
            for (byte, ch) in without_newline.char_indices() {
                if utf16 >= character {
                    return offset + byte;
                }
                utf16 += ch.len_utf16();
            }
            return offset + without_newline.len();
        }
        offset += part.len();
    }
    source.len()
}

pub(crate) fn word_at(source: &str, offset: usize) -> Option<&str> {
    let offset = offset.min(source.len());
    let start = source[..offset]
        .rfind(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .map_or(0, |index| index + 1);
    let end = source[offset..]
        .find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .map_or(source.len(), |index| offset + index);
    (start < end).then(|| &source[start..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_struct_hovers_with_its_defaults_as_written() {
        let found = structs(
            &Environment::new(),
            "const HEAVY: f32 = 3.0; struct Card { name: String, weight: f32 = HEAVY * 2.0 }",
        );
        let (_, fields) = found
            .iter()
            .find(|(name, _)| name == "Card")
            .expect("Card is listed");
        let hover = struct_hover("Card", fields);
        assert_eq!(
            hover.pointer("/contents/value").and_then(Value::as_str),
            Some("```decay\nstruct Card { name: String, weight: number = HEAVY * 2.0 }\n```")
        );
    }

    #[test]
    fn keywords_are_the_ones_the_parser_reserves() {
        // A keyword the parser reserves cannot name a local; an ordinary
        // word can. Tooling that lists a word the parser accepts as a name,
        // or omits one it rejects, has drifted from the language.
        let listed = keywords().collect::<Vec<_>>();
        for word in ["for", "in", "match", "null"] {
            assert!(listed.contains(&word), "{word} is a keyword");
        }
        for word in &listed {
            let source = format!("fn probe() {{ let {word} = 1; }}");
            assert!(
                !parse(&source).diagnostics.is_empty(),
                "{word} is offered as a keyword but the parser accepts it as a name"
            );
        }
        assert!(
            parse("fn probe() { let speed = 1; }")
                .diagnostics
                .is_empty()
        );
    }

    #[test]
    fn function_snippets_follow_arity() {
        let zero = FunctionType {
            params: vec![],
            return_type: Type::Unit,
        };
        let three = FunctionType {
            params: vec![Type::Number, Type::Bool, Type::String],
            return_type: Type::Unit,
        };
        assert_eq!(function_snippet("tick", &zero), "tick()");
        assert_eq!(function_snippet("mix", &three), "mix($1, $2, $3)");
    }

    #[test]
    fn file_uris_are_paths_on_every_platform() {
        for (uri, path) in [
            ("file:///home/me/my%20games", "/home/me/my games"),
            ("file:///C:/games/drift", "C:/games/drift"),
            ("file:///c%3A/games", "c:/games"),
            ("file:///home/spr%C3%BCche", "/home/sprüche"),
            // Not an escape, and not a reason to stop.
            ("file:///half%", "/half%"),
            ("file:///100%ü", "/100%ü"),
        ] {
            assert_eq!(file_uri_to_path(uri), Some(path.into()), "{uri}");
        }
        assert_eq!(file_uri_to_path("untitled:lamp"), None);
    }

    #[test]
    fn utf16_positions_round_trip() {
        let source = "script Cafe {\n  fn tick() { let label = \"🚀\"; }\n}";
        let rocket = source.find('🚀').expect("rocket exists");
        let (line, character) = position_at(source, rocket);
        assert_eq!(offset_at(source, line, character), rocket);
    }
}
