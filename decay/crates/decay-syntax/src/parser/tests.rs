//! What the parser makes of a script, and what it says when it cannot.

use crate::ast::{AssignOp, ExprKind, Item, Member, Stmt};

use super::parse;

#[test]
fn parses_script_fields_functions_and_member_assignment() {
    let parsed = parse(
        r#"
        script PlayerController {
            @export
            let speed: f32 = 6.0;

            fn update(dt: f32) {
                let movement = Input.axis("move_left", "move_right");
                this.transform.position.x += movement * speed * dt;
            }
        }
    "#,
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let Item::Script(script) = &parsed.program.items[0] else {
        panic!("expected script");
    };
    assert_eq!(script.name, "PlayerController");
    let Member::Field(field) = &script.members[0] else {
        panic!("expected field");
    };
    assert_eq!(field.attributes[0].name, "export");
    assert_eq!(field.ty.as_ref().unwrap().name, "f32");
    let Member::Function(function) = &script.members[1] else {
        panic!("expected function");
    };
    assert_eq!(function.name, "update");
    assert_eq!(function.params[0].name, "dt");
    let Stmt::Expr { expr, .. } = &function.body.statements[1] else {
        panic!("expected expression statement");
    };
    let ExprKind::Assign { op, .. } = &expr.kind else {
        panic!("expected assignment");
    };
    assert_eq!(*op, AssignOp::Add);
}

#[test]
fn observes_operator_precedence() {
    let parsed = parse("script Test { fn update() { let value = 1.0 + 2.0 * 3.0; } }");
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let Item::Script(script) = &parsed.program.items[0] else {
        panic!()
    };
    let Member::Function(function) = &script.members[0] else {
        panic!()
    };
    let Stmt::Binding {
        initializer: Some(expr),
        ..
    } = &function.body.statements[0]
    else {
        panic!()
    };
    let ExprKind::Binary { right, .. } = &expr.kind else {
        panic!()
    };
    assert!(matches!(right.kind, ExprKind::Binary { .. }));
}

#[test]
fn parses_component_and_control_flow() {
    let parsed = parse(
        r"
        component Health {
            @export
            var current: f32 = 100.0;

            fn damage(amount: f32) {
                current -= amount;
                if current <= 0.0 {
                    return;
                }
            }
        }
    ",
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    assert!(matches!(parsed.program.items[0], Item::Component(_)));
}

#[test]
fn parser_reports_missing_semicolon() {
    let parsed = parse("script Test { let speed: f32 = 4.0 }");
    assert_eq!(parsed.diagnostics.len(), 1);
    assert!(parsed.diagnostics[0].message.contains("`;`"));
}

#[test]
fn parses_an_event_and_a_handler_for_it() {
    let parsed = parse(
        "event GoalScored(team: f32, own: bool);
         script Board {
             on GoalScored(team, own: bool) { }
             fn update(dt: f32) { let on = 1.0; Bolt.on(this.entity); }
         }",
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let Item::Event(event) = &parsed.program.items[0] else {
        panic!("expected an event");
    };
    assert_eq!(event.name, "GoalScored");
    assert_eq!(event.params.len(), 2);
    let Item::Script(script) = &parsed.program.items[1] else {
        panic!("expected a script");
    };
    let Member::Function(handler) = &script.members[0] else {
        panic!("expected a handler");
    };
    assert_eq!(handler.name, crate::handler_name("GoalScored"));
    assert_eq!(
        handler.handles.as_ref().map(|(event, _)| event.as_str()),
        Some("GoalScored")
    );
    assert!(handler.params[0].ty.is_none());
}

#[test]
fn a_handler_that_returns_something_is_refused() {
    let parsed = parse("script Board { on Hit(amount: f32) -> f32 { return amount; } }");
    assert!(
        parsed
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("a handler returns nothing")),
        "{:?}",
        parsed.diagnostics
    );
}

#[test]
fn parses_a_state_of_fields_and_refuses_anything_else_in_one() {
    let parsed = parse("state Game { var score: f32 = 0.0; let lives = 3.0; }");
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let Item::State(state) = &parsed.program.items[0] else {
        panic!("expected a state");
    };
    assert_eq!(state.name, "Game");
    assert_eq!(state.fields.len(), 2);
    assert!(state.fields[0].mutable && !state.fields[1].mutable);

    let parsed = parse("state Game { fn score() { } }");
    assert!(
        parsed
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("a state holds only fields")),
        "{:?}",
        parsed.diagnostics
    );
}

#[test]
fn parses_a_top_level_function_shared_or_not() {
    let parsed = parse(
        "fn third(size: f32) -> f32 { return size / 3.0; }
         shared fn half(size: f32) -> f32 { return size * 0.5; }",
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let shared: Vec<(&str, bool)> = parsed
        .program
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Function(function) => Some((function.name.as_str(), function.shared)),
            _ => None,
        })
        .collect();
    assert_eq!(shared, vec![("third", false), ("half", true)]);
}

/// A declaration written inside a script is one mistake, said as what it is,
/// and is read anyway so that nothing using it is reported too.
#[test]
fn a_declaration_inside_a_script_is_told_where_it_belongs() {
    for (word, source) in [
        ("const", "const WIDE: f32 = 2.0;"),
        ("shared const", "shared const WIDE: f32 = 2.0;"),
        ("enum", "enum Phase { Lobby, Play }"),
        ("struct", "struct Card { cost: f32 }"),
        ("event", "event Hit(amount: f32);"),
        ("state", "state Game { var score: f32 = 0.0; }"),
    ] {
        let parsed = parse(&format!(
            "script S {{ {source} var after: f32 = 1.0; fn f() {{ }} }}"
        ));
        let messages: Vec<&str> = parsed
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.message.as_str())
            .collect();
        assert_eq!(
            messages,
            [format!(
                "`{word}` is declared at the top of a file, outside any script"
            )]
        );
        assert_eq!(parsed.program.items.len(), 2, "{word}");
        let Some(Item::Script(script)) = parsed.program.items.first() else {
            panic!("the script comes first");
        };
        assert_eq!(script.members.len(), 2, "{word}: what follows still reads");
    }
}

#[test]
fn a_constant_inside_a_function_is_pointed_at_let() {
    let parsed = parse("script S { fn f() -> f32 { const WIDE: f32 = 2.0; return WIDE; } }");
    let [diagnostic] = parsed.diagnostics.as_slice() else {
        panic!("one mistake: {:?}", parsed.diagnostics);
    };
    assert!(diagnostic.message.contains("`let`"), "{diagnostic:?}");
}

#[test]
fn a_shared_function_inside_a_script_is_told_where_it_belongs() {
    let parsed = parse("script S { shared fn half(x: f32) -> f32 { return x; } fn f() { } }");
    let [diagnostic] = parsed.diagnostics.as_slice() else {
        panic!("one mistake: {:?}", parsed.diagnostics);
    };
    assert!(diagnostic.message.contains("no `this`"), "{diagnostic:?}");
    let Some(Item::Script(script)) = parsed.program.items.first() else {
        panic!("a script");
    };
    assert_eq!(script.members.len(), 2);
}
