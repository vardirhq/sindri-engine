//! One function per statement form.
//!
//! A new statement is a branch in `parse_statement` and a function
//! beside the others here.

use crate::{
    TokenKind,
    ast::{Block, Expr, ExprKind, Stmt},
};

use super::Parser;

impl Parser<'_> {
    pub(super) fn parse_block(&mut self) -> Option<Block> {
        let start = self.expect_simple(&TokenKind::LeftBrace, "expected `{`")?;
        let mut statements = Vec::new();
        while !self.at(&TokenKind::RightBrace) && !self.at(&TokenKind::Eof) {
            if let Some(statement) = self.parse_statement() {
                statements.push(statement);
            } else {
                self.synchronize_statement();
            }
        }
        let end = self.expect_simple(&TokenKind::RightBrace, "expected `}` after block")?;
        Some(Block {
            statements,
            span: start.join(end),
        })
    }

    pub(super) fn parse_statement(&mut self) -> Option<Stmt> {
        if self.at(&TokenKind::Let) || self.at(&TokenKind::Var) {
            return self.parse_binding_statement();
        }
        if self.at(&TokenKind::Return) {
            return self.parse_return_statement();
        }
        if self.at(&TokenKind::If) {
            return self.parse_if_statement();
        }
        if self.at(&TokenKind::While) {
            return self.parse_while_statement();
        }
        if self.at(&TokenKind::For) {
            return self.parse_for_statement();
        }
        if self.at(&TokenKind::Match) {
            return self.parse_match_statement();
        }
        if self.at(&TokenKind::Break) {
            return self.parse_break_statement();
        }
        if self.at(&TokenKind::Continue) {
            return self.parse_continue_statement();
        }
        if self.at(&TokenKind::LeftBrace) {
            return self.parse_block().map(Stmt::Block);
        }
        if self.at_word(crate::vocabulary::CONST) {
            let start = self.current().span;
            self.parse_misplaced_item("; `let` names a value inside a function")?;
            // Nothing is left of it here, so that what follows still parses.
            return Some(Stmt::Block(Block {
                statements: Vec::new(),
                span: start,
            }));
        }

        let expr = self.parse_expression()?;
        let end = self.expect_simple(&TokenKind::Semicolon, "expected `;` after expression")?;
        let span = expr.span.join(end);
        Some(Stmt::Expr { expr, span })
    }

    pub(super) fn parse_binding_statement(&mut self) -> Option<Stmt> {
        let start = self.current().span;
        let mutable = self.at(&TokenKind::Var);
        self.advance();
        let (name, _) = self.expect_identifier("expected variable name")?;
        let ty = self.parse_optional_type();
        let initializer = if self.consume_simple(&TokenKind::Equal).is_some() {
            Some(self.parse_expression()?)
        } else {
            None
        };
        let end = self.expect_simple(&TokenKind::Semicolon, "expected `;` after binding")?;
        Some(Stmt::Binding {
            mutable,
            name,
            ty,
            initializer,
            span: start.join(end),
        })
    }

    pub(super) fn parse_return_statement(&mut self) -> Option<Stmt> {
        let start = self.expect_simple(&TokenKind::Return, "expected `return`")?;
        let value = if self.at(&TokenKind::Semicolon) {
            None
        } else {
            Some(self.parse_expression()?)
        };
        let end = self.expect_simple(&TokenKind::Semicolon, "expected `;` after return")?;
        Some(Stmt::Return {
            value,
            span: start.join(end),
        })
    }

    pub(super) fn parse_if_statement(&mut self) -> Option<Stmt> {
        let start = self.expect_simple(&TokenKind::If, "expected `if`")?;
        let condition = self.parse_expression()?;
        let then_branch = self.parse_block()?;
        let mut end = then_branch.span;
        let else_branch = if self.consume_simple(&TokenKind::Else).is_some() {
            let block = if self.at(&TokenKind::If) {
                // `else if` is the same tree as `else { if ... }`, built here
                // rather than given a node of its own. A chain is then nested
                // blocks, and everything downstream — scoping, lowering, the
                // analyzer's branch handling — keeps working on one shape of
                // conditional instead of learning a second.
                let nested = self.parse_if_statement()?;
                let span = nested.span();
                Block {
                    statements: vec![nested],
                    span,
                }
            } else {
                self.parse_block()?
            };
            end = block.span;
            Some(block)
        } else {
            None
        };
        Some(Stmt::If {
            condition,
            then_branch,
            else_branch,
            span: start.join(end),
        })
    }

    /// `match subject { Phase.Lobby | Phase.Countdown => { ... } _ => { ... } }`.
    ///
    /// Each arm's body is a block, as an `if`'s is, and a comma after one is
    /// allowed and never required.
    pub(super) fn parse_match_statement(&mut self) -> Option<Stmt> {
        let start = self.expect_simple(&TokenKind::Match, "expected `match`")?;
        let subject = self.parse_expression()?;
        self.expect_simple(
            &TokenKind::LeftBrace,
            "expected `{` after the value to match",
        )?;
        let mut arms = Vec::new();
        while !self.at(&TokenKind::RightBrace) && !self.at(&TokenKind::Eof) {
            let arm_start = self.current().span;
            let mut patterns = vec![self.parse_pattern()?];
            while self.consume_simple(&TokenKind::Pipe).is_some() {
                patterns.push(self.parse_pattern()?);
            }
            self.expect_simple(&TokenKind::FatArrow, "expected `=>` after a match pattern")?;
            let body = self.parse_block()?;
            let span = arm_start.join(body.span);
            arms.push(crate::ast::MatchArm {
                patterns,
                body,
                span,
            });
            self.consume_simple(&TokenKind::Comma);
        }
        let end =
            self.expect_simple(&TokenKind::RightBrace, "expected `}` after the match arms")?;
        Some(Stmt::Match {
            subject,
            arms,
            span: start.join(end),
        })
    }

    /// `match subject { Phase.Lobby => "Waiting", _ => "Go" }`: arms that give
    /// a value, separated by commas.
    pub(super) fn parse_match_value(&mut self) -> Option<crate::ast::Expr> {
        let start = self.expect_simple(&TokenKind::Match, "expected `match`")?;
        let subject = self.parse_expression()?;
        self.expect_simple(
            &TokenKind::LeftBrace,
            "expected `{` after the value to match",
        )?;
        let mut arms = Vec::new();
        while !self.at(&TokenKind::RightBrace) && !self.at(&TokenKind::Eof) {
            let arm_start = self.current().span;
            let mut patterns = vec![self.parse_pattern()?];
            while self.consume_simple(&TokenKind::Pipe).is_some() {
                patterns.push(self.parse_pattern()?);
            }
            self.expect_simple(&TokenKind::FatArrow, "expected `=>` after a match pattern")?;
            let value = self.parse_expression()?;
            let span = arm_start.join(value.span);
            arms.push(crate::ast::MatchValueArm {
                patterns,
                value,
                span,
            });
            if self.consume_simple(&TokenKind::Comma).is_none() {
                break;
            }
        }
        let end = self.expect_simple(
            &TokenKind::RightBrace,
            "expected `}` after the match arms -- an arm that gives a value ends with `,`",
        )?;
        Some(crate::ast::Expr {
            kind: crate::ast::ExprKind::Match {
                subject: Box::new(subject),
                arms,
            },
            span: start.join(end),
        })
    }

    /// `Phase.Lobby`, or `_`.
    fn parse_pattern(&mut self) -> Option<crate::ast::Pattern> {
        let (first, first_span) =
            self.expect_identifier("expected a pattern: `Enum.Variant`, or `_`")?;
        if first == "_" {
            return Some(crate::ast::Pattern::Wildcard(first_span));
        }
        if self.consume_simple(&TokenKind::Dot).is_none() {
            self.error_span(
                crate::codes::SyntaxCode::VariantNeedsEnumName,
                first_span,
                "a variant is written with its enum's name: `Phase.Lobby`",
            );
            return None;
        }
        let (variant, variant_span) = self.expect_identifier("expected a variant name")?;
        Some(crate::ast::Pattern::Variant {
            enumeration: first,
            variant,
            span: first_span.join(variant_span),
        })
    }

    pub(super) fn parse_while_statement(&mut self) -> Option<Stmt> {
        let start = self.expect_simple(&TokenKind::While, "expected `while`")?;
        let condition = self.parse_expression()?;
        let body = self.parse_block()?;
        let span = start.join(body.span);
        Some(Stmt::While {
            condition,
            body,
            span,
        })
    }

    pub(super) fn parse_for_statement(&mut self) -> Option<Stmt> {
        let start = self.expect_simple(&TokenKind::For, "expected `for`")?;
        let (name, name_span) = self.expect_identifier("expected a name for each element")?;
        self.expect_simple(&TokenKind::In, "expected `in` after the loop variable")?;
        let mut iterable = self.parse_expression()?;
        // A range is written only here, as what a `for` walks, so it needs
        // no place in the precedence table.
        if self.consume_simple(&TokenKind::DotDot).is_some() {
            let end = self.parse_expression()?;
            iterable = Expr {
                span: iterable.span.join(end.span),
                kind: ExprKind::Range {
                    start: Box::new(iterable),
                    end: Box::new(end),
                },
            };
        }
        let body = self.parse_block()?;
        let span = start.join(body.span);
        Some(Stmt::For {
            name,
            name_span,
            iterable,
            body,
            span,
        })
    }

    pub(super) fn parse_break_statement(&mut self) -> Option<Stmt> {
        let start = self.expect_simple(&TokenKind::Break, "expected `break`")?;
        let end = self.expect_simple(&TokenKind::Semicolon, "expected `;` after `break`")?;
        Some(Stmt::Break {
            span: start.join(end),
        })
    }

    pub(super) fn parse_continue_statement(&mut self) -> Option<Stmt> {
        let start = self.expect_simple(&TokenKind::Continue, "expected `continue`")?;
        let end = self.expect_simple(&TokenKind::Semicolon, "expected `;` after `continue`")?;
        Some(Stmt::Continue {
            span: start.join(end),
        })
    }
}
