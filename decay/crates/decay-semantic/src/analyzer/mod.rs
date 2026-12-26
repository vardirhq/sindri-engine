//! The walk over a parsed program, and the scope it keeps while walking.
//!
//! The traversal is here; each kind of thing it walks into has a file of
//! its own. A new statement form, expression form, or member rule is an
//! arm in the matching leaf, not a change to this file.

mod call;
mod color;
mod constant;
mod defaults;
mod enumeration;
mod event;
mod expr;
mod function;
mod item;
mod list;
mod map;
mod member;
mod method;
mod number;
mod optional;
mod state;
mod stmt;
mod structure;
mod text;
mod timer;
mod vector;

use crate::codes::Code;
use std::collections::{HashMap, HashSet};

use decay_syntax::{Item, Program, Span, TypeRef};

use crate::diagnostic::{Diagnostic, DiagnosticPhase, ValueMembers, line_column};
use crate::environment::{Environment, ExternalSymbol};
use crate::types::{FunctionType, Type};

/// What asking a type for a member found.
///
/// The distinction that matters is between a type the host described and one it
/// did not: only the former can say a member is missing.
pub(super) enum MemberLookup {
    Found(ExternalSymbol),
    Missing,
    /// A function the container itself declares, reached through `this`, which
    /// is never what the author meant -- see [`Analyzer::member_symbol`].
    ContainerFunction,
}

#[derive(Debug, Clone)]
pub(super) struct Symbol {
    ty: Type,
    mutable: bool,
    function: Option<FunctionType>,
}

pub(super) struct Analyzer<'a, 'd> {
    source: &'a str,
    environment: &'a Environment,
    diagnostics: &'d mut Vec<Diagnostic>,
    /// Where a member read resolved to something the language owns rather than
    /// to a path the host answers. Written here, read by the lowering.
    ///
    value_members: &'d mut ValueMembers,
    scopes: Vec<HashMap<String, Symbol>>,
    /// The container, function or block whatever is bound now is visible in.
    binding_scope: Span,
    /// Every name bound so far, for a tool; see [`crate::Binding`].
    pub(crate) bindings: Vec<crate::diagnostic::Binding>,
    current_return: Type,
    /// Every `script` and `component` in the program, so that `this` can be
    /// told apart from a host type of the same shape.
    containers: HashSet<String>,
    /// Every script, component, enum and struct in the program, so that a
    /// type may be written above the declaration it names.
    own_types: HashSet<String>,
    /// How many `while` bodies enclose the statement being analyzed, so that a
    /// `break` or `continue` with nothing to break out of is refused here
    /// rather than lowered into a jump with no target.
    loop_depth: usize,
    /// Every event this program may emit or handle: the host's, and its own.
    events: HashMap<String, Vec<Type>>,
    /// Every shared state this program may reach: the host's, and its own.
    states: HashMap<String, HashMap<String, crate::environment::StateField>>,
    /// Every enum this program may name, with its variants in order: the
    /// host's, and its own.
    enums: HashMap<String, Vec<String>>,
    /// Every struct this program may name, with its fields in order: the
    /// host's, and its own.
    structs: HashMap<String, Vec<(String, Type)>>,
    /// This file's own shared functions, by name.
    functions: HashMap<String, FunctionType>,
    /// Whether the function being analysed is a shared one, which has no
    /// `this` to reach for.
    in_shared_function: bool,
    /// Every constant this program may name, worked out: the host's shared
    /// ones, and its own, which win.
    constants: HashMap<String, crate::constant::ConstValue>,
    /// This file's own constants, for a tool.
    pub(crate) own_constants: std::collections::BTreeMap<String, crate::constant::ConstValue>,
    /// This file's constants that could not be worked out.
    broken_constants: HashSet<String>,
    /// Every struct's field defaults, worked out: the host's, and its own.
    defaults: HashMap<String, HashMap<String, crate::constant::ConstValue>>,
    /// This program's defaults that could not be worked out, as
    /// `(struct, field)`.
    broken_defaults: HashSet<(String, String)>,
    /// Every struct's methods this program may call: the host's, and its own.
    methods: HashMap<String, HashMap<String, FunctionType>>,
    /// Where a struct's method is called, for the lowering.
    pub(crate) method_calls: HashMap<Span, String>,
    /// Where a constant was named, for the lowering.
    pub(crate) constant_uses: crate::diagnostic::ConstantUses,
}

#[allow(clippy::zero_sized_map_values)]
impl<'a, 'd> Analyzer<'a, 'd> {
    pub(super) fn new(
        source: &'a str,
        environment: &'a Environment,
        diagnostics: &'d mut Vec<Diagnostic>,
        value_members: &'d mut ValueMembers,
    ) -> Self {
        Self {
            source,
            environment,
            diagnostics,
            value_members,
            scopes: Vec::new(),
            binding_scope: Span::new(0, 0),
            bindings: Vec::new(),
            current_return: Type::Unit,
            containers: HashSet::new(),
            own_types: HashSet::new(),
            loop_depth: 0,
            events: HashMap::new(),
            states: HashMap::new(),
            functions: HashMap::new(),
            enums: HashMap::new(),
            structs: HashMap::new(),
            in_shared_function: false,
            constants: HashMap::new(),
            own_constants: std::collections::BTreeMap::new(),
            constant_uses: HashMap::new(),
            broken_constants: HashSet::new(),
            methods: HashMap::new(),
            method_calls: HashMap::new(),
            defaults: HashMap::new(),
            broken_defaults: HashSet::new(),
        }
    }

    pub(super) fn analyze_program(&mut self, program: &Program) {
        let mut containers = HashMap::<String, Span>::new();

        // Collected up front: a function body may name `this`, and `this` can
        // only be resolved once it is known which names are containers.
        for item in &program.items {
            let name = match item {
                Item::Script(container) | Item::Component(container) => {
                    self.containers.insert(container.name.clone());
                    &container.name
                }
                Item::Enum(declared) => &declared.name,
                Item::Struct(declared) => &declared.name,
                Item::Event(_) | Item::State(_) | Item::Function(_) | Item::Const(_) => continue,
            };
            self.own_types.insert(name.clone());
        }
        // And enums and events too, since a field or a handler anywhere may
        // name one declared further down.
        self.collect_enums(program);
        self.collect_structs(program);
        self.collect_methods(program);
        self.collect_events(program);
        self.collect_states(program);
        self.collect_functions(program);
        self.collect_constants(program);
        self.collect_struct_defaults(program);

        for item in &program.items {
            let container = match item {
                Item::Script(container) | Item::Component(container) => container,
                Item::Struct(declared) => {
                    self.analyze_methods(declared);
                    continue;
                }
                Item::Event(_) | Item::State(_) | Item::Enum(_) | Item::Const(_) => continue,
                Item::Function(function) => {
                    self.analyze_shared_function(function);
                    continue;
                }
            };

            if containers
                .insert(container.name.clone(), container.span)
                .is_some()
            {
                self.error(
                    Code::Duplicate,
                    container.span,
                    format!("duplicate declaration `{}`", container.name),
                );
            }

            self.analyze_container(container);
        }
    }

    pub(super) fn resolve_identifier(&mut self, name: &str, span: Span) -> Type {
        if self.in_shared_function && name == "this" && self.lookup(name).is_none() {
            self.error(
                Code::NoThis,
                span,
                "a function outside any script has no `this` -- pass what it needs as a parameter"
                    .to_owned(),
            );
            return Type::Unknown;
        }
        if let Some(symbol) = self.lookup(name) {
            if symbol.function.is_some() {
                return Type::Unknown;
            }
            return symbol.ty.clone();
        }

        if let Some(constant) = self.constant_type(name, span) {
            return constant;
        }

        if let Some(event) = self.event_name_type(name, span) {
            return event;
        }

        if let Some(enumeration) = self.enum_name_type(name, span) {
            return enumeration;
        }

        if let Some(symbol) = self.environment.globals.get(name) {
            return match symbol {
                ExternalSymbol::Value(ty) | ExternalSymbol::ReadOnlyValue(ty) => ty.clone(),
                ExternalSymbol::Function(_) => Type::Unknown,
            };
        }

        if let Some(state) = self.state_name_type(name) {
            return state;
        }

        self.unknown_name(name, span);
        Type::Unknown
    }

    /// Reports a name that means nothing here, and where it is when another
    /// file keeps it to itself.
    fn unknown_name(&mut self, name: &str, span: Span) {
        let hint = self.environment.private_name_hint(name);
        self.error(
            Code::UnknownName,
            span,
            format!("unknown name `{name}`{hint}"),
        );
    }

    pub(super) fn lookup(&self, name: &str) -> Option<&Symbol> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    /// The type a written annotation means, reporting a malformed one.
    ///
    /// `Type::from_ref` answers for any `TypeRef` because the IR and the host
    /// both need it to; this is where a *script* writing one is told it wrote
    /// it wrong. A list takes one type argument and a map two, and nothing
    /// else takes any, so each is checked here rather than discovered as an
    /// `unknown` element type three errors later.
    pub(super) fn resolve_type(&mut self, reference: &TypeRef) -> Type {
        let wanted = if crate::types::is_list(&reference.name) {
            1
        } else if reference.name == crate::types::MAP {
            2
        } else {
            0
        };
        let given =
            usize::from(reference.argument.is_some()) + usize::from(reference.second.is_some());
        if given != wanted {
            let (code, message) = match wanted {
                1 if given == 0 => (
                    Code::MissingType,
                    format!(
                        "`{}` needs an element type, as in `{}<Entity>`",
                        reference.name,
                        crate::types::LIST
                    ),
                ),
                1 => (
                    Code::UnexpectedTypeArgument,
                    format!(
                        "`{}` takes one element type, as in `{}<Entity>`",
                        reference.name,
                        crate::types::LIST
                    ),
                ),
                2 => (
                    Code::MissingType,
                    format!(
                        "`{}` takes a key type and a value type, as in `{}<String, number>`",
                        reference.name,
                        crate::types::MAP
                    ),
                ),
                _ => (
                    Code::UnexpectedTypeArgument,
                    format!(
                        "`{}` takes no type argument; only `{}` and `{}` do",
                        reference.name,
                        crate::types::LIST,
                        crate::types::MAP
                    ),
                ),
            };
            self.error(code, reference.span, message);
        }
        if let Some(argument) = &reference.argument {
            self.resolve_type(argument);
        }
        if let Some(second) = &reference.second {
            self.resolve_type(second);
        }
        let resolved = Type::from_ref(reference);
        // Otherwise nothing done with the value would be checked: every
        // member of a type nobody described is taken on trust.
        if let Type::Named(name) = &resolved
            && !self.own_types.contains(name)
            && !self.environment.may_be_type(name)
        {
            self.error(
                Code::UnknownType,
                reference.span,
                format!("unknown type `{name}`"),
            );
        }
        if let Type::Map(key, _) = &resolved
            && !key.is_key()
        {
            self.error(
                Code::TypeMismatch,
                reference.span,
                format!(
                    "a map is keyed by text, numbers, flags, enum variants or entities, not `{}`",
                    key.display_name()
                ),
            );
        }
        resolved
    }

    pub(super) fn require_type(&mut self, actual: &Type, expected: &Type, span: Span) {
        if !self.compatible(expected, actual) {
            self.error(
                Code::TypeMismatch,
                span,
                format!(
                    "expected `{}`, found `{}`{}",
                    expected.display_name(),
                    actual.display_name(),
                    optional::null_hint(actual, expected)
                ),
            );
        }
    }

    pub(super) fn check_assignable(&mut self, expected: &Type, actual: &Type, span: Span) {
        if !self.compatible(expected, actual) {
            self.error(
                Code::TypeMismatch,
                span,
                format!(
                    "cannot assign `{}` to `{}`{}",
                    actual.display_name(),
                    expected.display_name(),
                    optional::null_hint(actual, expected)
                ),
            );
        }
    }

    pub(super) fn compatible(&self, expected: &Type, actual: &Type) -> bool {
        matches!(expected, Type::Unknown)
            || matches!(actual, Type::Unknown)
            || expected == actual
            // An empty list, `[]`, fits any list; a list of `Bolt`s fits a
            // list of `Entity`. A list is a value, copied where it goes, so
            // adding an `Entity` to the copy cannot reach the `Bolt`s.
            || matches!((expected, actual), (Type::Array(wanted), Type::Array(given))
                if self.compatible(wanted, given))
            // An optional takes `null`, a value of its type, or another
            // optional of its type.
            || matches!(expected, Type::Optional(wanted)
                if matches!(actual, Type::Null) || self.compatible(wanted, actual.without_null()))
            // An empty map, `[:]`, fits any map, as `[]` fits any list.
            || matches!((expected, actual), (Type::Map(wanted_key, wanted), Type::Map(key, given))
                if self.compatible(wanted_key, key) && self.compatible(wanted, given))
            || matches!((expected, actual), (Type::Named(_), Type::Null))
            || matches!((expected, actual), (Type::Named(wanted), Type::Named(given))
                if self.environment.is_a(given, wanted))
    }

    /// Notes a name bound here, with its type, for a tool.
    pub(super) fn record_binding(&mut self, name: &str, ty: &Type, span: Span) {
        self.bindings.push(crate::diagnostic::Binding {
            name: name.to_owned(),
            declared: span.start,
            scope: self.binding_scope,
            ty: ty.clone(),
        });
    }

    pub(super) fn error(&mut self, code: Code, span: Span, message: String) {
        let (line, column) = line_column(self.source, span.start);
        self.diagnostics.push(Diagnostic {
            phase: DiagnosticPhase::Semantic,
            code: code.id(),
            message,
            span,
            line,
            column,
        });
    }
}
