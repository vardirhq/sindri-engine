//! Containers and functions: their members, fields, and bodies.

use crate::codes::Code;
use std::collections::{HashMap, HashSet};

use decay_syntax::{Expr, ExprKind, FieldDecl, FunctionDecl, Member, Span};

use crate::types::{FunctionType, Type};

use super::{Analyzer, Symbol};

impl Analyzer<'_, '_> {
    pub(super) fn analyze_container(&mut self, container: &decay_syntax::ContainerDecl) {
        let mut members = HashMap::new();
        self.binding_scope = container.span;

        for member in &container.members {
            match member {
                Member::Field(field) => {
                    let ty = match field.ty.as_ref() {
                        Some(ty) => self.resolve_type(ty),
                        None => self
                            .variant_initializer_type(field.initializer.as_ref())
                            .unwrap_or_else(|| built_value_type(field.initializer.as_ref())),
                    };
                    self.insert_member(
                        &mut members,
                        &field.name,
                        Symbol {
                            ty,
                            mutable: field.mutable,
                            function: None,
                        },
                        field.span,
                    );
                }
                Member::Function(function) => {
                    let written = function.params.iter().filter_map(|param| param.ty.as_ref());
                    for ty in written.chain(&function.return_type) {
                        self.resolve_type(ty);
                    }
                    let params = self.handler_params(function).unwrap_or_else(|| {
                        function
                            .params
                            .iter()
                            .map(|param| param.ty.as_ref().map_or(Type::Unknown, Type::from_ref))
                            .collect()
                    });
                    let signature = FunctionType {
                        params: params.clone(),
                        return_type: function
                            .return_type
                            .as_ref()
                            .map_or(Type::Unit, Type::from_ref),
                    };
                    self.insert_member(
                        &mut members,
                        &function.name,
                        Symbol {
                            ty: Type::Unknown,
                            mutable: false,
                            function: Some(signature),
                        },
                        function.span,
                    );
                }
            }
        }

        // Field initializers run in declaration order, so a field may read only
        // one declared above it. Reading one below used to compile and then
        // fail at runtime with `UnknownPath` — a mistake a statically typed
        // language should refuse before Play, and one whose runtime failure
        // named a path rather than the field that could not have a value yet.
        let mut declared = HashSet::new();
        for member in &container.members {
            if let Member::Field(field) = member {
                self.check_field_order(field, &members, &declared);
                self.check_field_initializer(field, &members);
                declared.insert(field.name.clone());
            }
        }

        for member in &container.members {
            if let Member::Function(function) = member {
                self.analyze_function(container, function, &members);
            }
        }
    }

    pub(super) fn insert_member(
        &mut self,
        members: &mut HashMap<String, Symbol>,
        name: &str,
        symbol: Symbol,
        span: Span,
    ) {
        if symbol.function.is_none() {
            self.record_binding(name, &symbol.ty, span);
        }
        if members.insert(name.to_owned(), symbol).is_some() {
            self.error(Code::Duplicate, span, format!("duplicate member `{name}`"));
        }
    }

    /// Reports every field this initializer reads that is not available yet.
    ///
    /// The type check that follows still sees the whole member map, so the
    /// initializer is analyzed as written and reports nothing about an unknown
    /// name on top of this. That keeps one mistake to one diagnostic, and lets
    /// this one say what is actually wrong rather than that the name does not
    /// exist — it does exist, a few lines further down, which is the point.
    fn check_field_order(
        &mut self,
        field: &FieldDecl,
        members: &HashMap<String, Symbol>,
        declared: &HashSet<String>,
    ) {
        let Some(initializer) = &field.initializer else {
            return;
        };

        let mut names = Vec::new();
        Self::collect_field_reads(initializer, &mut names);
        for (name, span) in names {
            if declared.contains(&name) {
                continue;
            }
            if name == field.name {
                self.error(
                    Code::FieldOrder,
                    span,
                    format!("field `{name}` cannot read itself in its own initializer"),
                );
            } else if members
                .get(&name)
                .is_some_and(|symbol| symbol.function.is_none())
            {
                self.error(Code::FieldOrder,
                    span,
                    format!(
                        "field `{}` reads field `{name}`, which is declared below it;                          initializers run in declaration order",
                        field.name
                    ),
                );
            }
        }
    }

    /// Every name an initializer reads that could be one of the container's own
    /// fields: a bare identifier, or `this.<name>`, which mean the same field.
    fn collect_field_reads(expr: &Expr, out: &mut Vec<(String, Span)>) {
        match &expr.kind {
            ExprKind::Identifier(name) => out.push((name.clone(), expr.span)),
            ExprKind::Member { object, field } => {
                if matches!(&object.kind, ExprKind::Identifier(name) if name == "this") {
                    out.push((field.clone(), expr.span));
                } else {
                    Self::collect_field_reads(object, out);
                }
            }
            ExprKind::Unary { expr: inner, .. } | ExprKind::Group(inner) => {
                Self::collect_field_reads(inner, out);
            }
            ExprKind::Binary { left, right, .. } => {
                Self::collect_field_reads(left, out);
                Self::collect_field_reads(right, out);
            }
            ExprKind::Assign { target, value, .. } => {
                Self::collect_field_reads(target, out);
                Self::collect_field_reads(value, out);
            }
            ExprKind::Index { object, index }
            | ExprKind::Range {
                start: object,
                end: index,
            } => {
                Self::collect_field_reads(object, out);
                Self::collect_field_reads(index, out);
            }
            ExprKind::List(elements) => {
                for element in elements {
                    Self::collect_field_reads(element, out);
                }
            }
            ExprKind::Map(entries) => {
                for (key, value) in entries {
                    Self::collect_field_reads(key, out);
                    Self::collect_field_reads(value, out);
                }
            }
            ExprKind::Construct { fields, .. } => {
                for (_, _, value) in fields {
                    Self::collect_field_reads(value, out);
                }
            }
            ExprKind::Match { subject, arms } => {
                Self::collect_field_reads(subject, out);
                for arm in arms {
                    Self::collect_field_reads(&arm.value, out);
                }
            }
            ExprKind::Call { callee, args } => {
                Self::collect_field_reads(callee, out);
                for argument in args {
                    Self::collect_field_reads(argument, out);
                }
            }
            ExprKind::Number(_) | ExprKind::String(_) | ExprKind::Bool(_) | ExprKind::Null => {}
        }
    }

    pub(super) fn check_field_initializer(
        &mut self,
        field: &FieldDecl,
        members: &HashMap<String, Symbol>,
    ) {
        let Some(initializer) = &field.initializer else {
            if field.ty.is_none() {
                self.error(
                    Code::MissingType,
                    field.span,
                    format!("field `{}` needs a type or initializer", field.name),
                );
            }
            return;
        };

        self.scopes = vec![members.clone()];
        let actual = self.expr_type(initializer);
        if let Some(expected) = field.ty.as_ref().map(Type::from_ref) {
            self.check_assignable(&expected, &actual, initializer.span);
        }
        self.scopes.clear();
    }

    pub(super) fn analyze_function(
        &mut self,
        container: &decay_syntax::ContainerDecl,
        function: &FunctionDecl,
        members: &HashMap<String, Symbol>,
    ) {
        let outer = self.binding_scope;
        self.binding_scope = function.span;
        self.analyze_function_body(container, function, members);
        self.binding_scope = outer;
    }

    fn analyze_function_body(
        &mut self,
        container: &decay_syntax::ContainerDecl,
        function: &FunctionDecl,
        members: &HashMap<String, Symbol>,
    ) {
        self.current_return = function
            .return_type
            .as_ref()
            .map_or(Type::Unit, Type::from_ref);
        self.scopes = vec![members.clone(), HashMap::new()];

        self.define_local(
            "this",
            Symbol {
                ty: Type::Named(container.name.clone()),
                mutable: false,
                function: None,
            },
            function.span,
        );

        // The declared signature, which for a handler is where an unwritten
        // parameter type was filled in from its event.
        let declared = members
            .get(&function.name)
            .and_then(|symbol| symbol.function.as_ref())
            .map(|signature| signature.params.clone())
            .unwrap_or_default();
        for (index, param) in function.params.iter().enumerate() {
            self.define_local(
                &param.name,
                Symbol {
                    ty: declared
                        .get(index)
                        .cloned()
                        .unwrap_or_else(|| param.ty.as_ref().map_or(Type::Unknown, Type::from_ref)),
                    mutable: false,
                    function: None,
                },
                param.span,
            );
        }

        self.analyze_block(&function.body, false);
        self.scopes.clear();
        self.current_return = Type::Unit;
    }

    pub(super) fn is_container(&self, name: &str) -> bool {
        self.containers.contains(name)
    }
}

/// The type of a field left unannotated whose initializer builds one of the
/// language's own values: `var fuse = Timer(2.0);`, `var at = Vec2(0.0, 0.0);`,
/// `var label = "";`.
///
/// Only those, and only when spelled as the construction: their members are
/// answered by the language rather than the host, so a field of unknown type
/// would read `fuse.left` as a host path and fail when it ran. Every other
/// unannotated field stays unknown, as it always was.
fn built_value_type(initializer: Option<&Expr>) -> Type {
    // Text too: `label.length` is answered by the language.
    if let Some(ExprKind::String(_)) = initializer.map(|expr| &expr.kind) {
        return Type::String;
    }
    // And a list: its element's type when the first one is a literal, so
    // `var ids = [1.0, 2.0];` is a `List<f32>`, and otherwise a list of
    // something not yet known, which still has a list's members.
    if let Some(ExprKind::List(elements)) = initializer.map(|expr| &expr.kind) {
        let element = match elements.first().map(|expr| &expr.kind) {
            Some(ExprKind::Number(_)) => Type::Number,
            Some(ExprKind::String(_)) => Type::String,
            Some(ExprKind::Bool(_)) => Type::Bool,
            _ => Type::Unknown,
        };
        return Type::array_of(element);
    }
    // And a struct: its name is its type.
    if let Some(ExprKind::Construct { name, .. }) = initializer.map(|expr| &expr.kind) {
        return Type::Named(name.clone());
    }
    let Some(ExprKind::Call { callee, .. }) = initializer.map(|expr| &expr.kind) else {
        return Type::Unknown;
    };
    match &callee.kind {
        ExprKind::Identifier(name) => match name.as_str() {
            crate::types::VEC2 => Type::Vec2,
            crate::types::VEC3 => Type::Vec3,
            crate::types::TIMER => Type::Timer,
            crate::types::COLOR => Type::Color,
            _ => Type::Unknown,
        },
        _ => Type::Unknown,
    }
}
