//! One function per statement form.
//!
//! A new statement is an arm in `analyze_stmt` and a function beside
//! the others here.

use crate::codes::Code;
use std::collections::HashMap;

use decay_syntax::{Block, Expr, ExprKind, Span, Stmt};

use crate::types::Type;

use super::{Analyzer, Symbol};

impl Analyzer<'_, '_> {
    pub(super) fn analyze_block(&mut self, block: &Block, create_scope: bool) {
        let outer = self.binding_scope;
        if create_scope {
            self.scopes.push(HashMap::new());
            self.binding_scope = block.span;
        }

        // Scopes that narrow an optional for the rest of the block, after an
        // `if x == null { return; }`.
        let mut narrowing = 0;
        for statement in &block.statements {
            self.analyze_stmt(statement);
            if self.narrow_after(statement) {
                narrowing += 1;
            }
        }
        for _ in 0..narrowing {
            self.scopes.pop();
        }

        if create_scope {
            self.scopes.pop();
        }
        self.binding_scope = outer;
    }

    /// `let name: T = value;` and `var`: the value checked against the written
    /// type, and the name bound to whichever of the two says more.
    fn analyze_binding(
        &mut self,
        mutable: bool,
        name: &str,
        ty: Option<&decay_syntax::TypeRef>,
        initializer: Option<&decay_syntax::Expr>,
        span: decay_syntax::Span,
    ) {
        let initializer_type = initializer.map_or(Type::Unknown, |expr| self.expr_type(expr));
        let declared_type = ty.map(|ty| self.resolve_type(ty));

        if declared_type.is_none() && initializer.is_none() {
            self.error(
                Code::MissingType,
                span,
                format!("binding `{name}` needs a type or initializer"),
            );
        }

        if let Some(expected) = &declared_type {
            self.check_assignable(expected, &initializer_type, span);
        }

        // An untyped binding of nothing would otherwise be accepted here and
        // fail at runtime wherever it is used. The common way in is another
        // script's function, which is a message and gives nothing back.
        let initializer_type = if declared_type.is_none() && initializer_type == Type::Unit {
            self.error(
                Code::TypeMismatch,
                span,
                format!(
                    "`{name}` would hold nothing: the right side gives `unit`. \
                     Another script's function (`Name.on(entity).f()`) is a message \
                     delivered later and returns nothing -- read one of its fields instead"
                ),
            );
            Type::Unknown
        } else {
            initializer_type
        };

        self.define_local(
            name,
            Symbol {
                ty: declared_type.unwrap_or(initializer_type),
                mutable,
                function: None,
            },
            span,
        );
    }

    pub(super) fn analyze_stmt(&mut self, statement: &Stmt) {
        match statement {
            Stmt::Match {
                subject,
                arms,
                span,
            } => self.analyze_match(subject, arms, *span),
            Stmt::Binding {
                mutable,
                name,
                ty,
                initializer,
                span,
            } => self.analyze_binding(*mutable, name, ty.as_ref(), initializer.as_ref(), *span),
            Stmt::Expr { expr, .. } => {
                self.expr_type(expr);
            }
            Stmt::Return { value, span } => {
                let actual = value
                    .as_ref()
                    .map_or(Type::Unit, |expr| self.expr_type(expr));
                let expected = self.current_return.clone();
                self.check_assignable(&expected, &actual, *span);
            }
            Stmt::If {
                condition,
                then_branch,
                else_branch,
                ..
            } => {
                let condition_type = self.expr_type(condition);
                if !matches!(condition_type, Type::Bool | Type::Unknown) {
                    self.error(
                        Code::ConditionNotBool,
                        condition.span,
                        format!(
                            "if condition must be `bool`, found `{}`",
                            condition_type.display_name()
                        ),
                    );
                }
                self.analyze_if_branches(condition, then_branch, else_branch.as_ref());
            }
            Stmt::While {
                condition, body, ..
            } => {
                let condition_type = self.expr_type(condition);
                if !matches!(condition_type, Type::Bool | Type::Unknown) {
                    self.error(
                        Code::ConditionNotBool,
                        condition.span,
                        format!(
                            "while condition must be `bool`, found `{}`",
                            condition_type.display_name()
                        ),
                    );
                }
                self.loop_depth += 1;
                self.analyze_block(body, true);
                self.loop_depth -= 1;
            }
            Stmt::For {
                name,
                name_span,
                iterable,
                body,
                ..
            } => self.analyze_for(name, *name_span, iterable, body),
            Stmt::Break { span } => {
                if self.loop_depth == 0 {
                    self.error(
                        Code::OutsideLoop,
                        *span,
                        "`break` outside of a loop".to_owned(),
                    );
                }
            }
            Stmt::Continue { span } => {
                if self.loop_depth == 0 {
                    self.error(
                        Code::OutsideLoop,
                        *span,
                        "`continue` outside of a loop".to_owned(),
                    );
                }
            }
            Stmt::Block(block) => self.analyze_block(block, true),
        }
    }

    /// `for name in items { ... }`.
    fn analyze_for(&mut self, name: &str, name_span: Span, iterable: &Expr, body: &Block) {
        let iterable_type = match &iterable.kind {
            ExprKind::Range { start, end } => Type::array_of(self.range_type(start, end)),
            _ => self.expr_type(iterable),
        };
        let element = match &iterable_type {
            Type::Array(element) => (**element).clone(),
            Type::Unknown => Type::Unknown,
            other => {
                self.error(
                    Code::NotWalkable,
                    iterable.span,
                    format!(
                        "`for` needs something to walk, and `{}` holds one value",
                        other.display_name()
                    ),
                );
                Type::Unknown
            }
        };
        // The binding lives in a scope of its own, so the body may
        // declare a local of the same name in a nested block without
        // colliding with it, and the name is gone after the loop.
        self.scopes.push(HashMap::new());
        let outer = std::mem::replace(
            &mut self.binding_scope,
            Span::new(name_span.start, body.span.end),
        );
        self.define_local(
            name,
            Symbol {
                ty: element,
                // Immutable: an element is what the collection holds at
                // that position, not a place to put something. There is
                // no way to write back through one, so a `var` here
                // would promise something the language cannot do.
                mutable: false,
                function: None,
            },
            name_span,
        );
        self.loop_depth += 1;
        self.analyze_block(body, true);
        self.loop_depth -= 1;
        self.scopes.pop();
        self.binding_scope = outer;
    }

    pub(super) fn define_local(&mut self, name: &str, symbol: Symbol, span: Span) {
        self.record_binding(name, &symbol.ty, span);
        let Some(scope) = self.scopes.last_mut() else {
            return;
        };
        if scope.insert(name.to_owned(), symbol).is_some() {
            self.error(Code::Duplicate, span, format!("duplicate local `{name}`"));
        }
    }
}
