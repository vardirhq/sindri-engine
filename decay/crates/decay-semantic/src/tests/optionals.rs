//! Values that may be missing: an optional is never used as its type until a
//! fallback or a check says which it is.

use crate::{Environment, analyze_with_environment};

fn messages(source: &str) -> Vec<String> {
    analyze_with_environment(source, &Environment::new())
        .diagnostics
        .into_iter()
        .map(|diagnostic| diagnostic.message)
        .collect()
}

#[test]
fn an_optional_is_used_through_a_fallback_or_a_check() {
    let found = messages(
        r"script S {
             var best: f32? = null;
             var names: List<String>? = null;
             fn pick(a: f32?, b: f32?) -> f32 {
                 if a != null && b != null { return a + b; }
                 if a == null { return b ?? 0.0; }
                 return a * 2.0;
             }
             fn later(a: f32?) -> f32? {
                 let fallback: f32? = best ?? a;
                 best = 3.0;
                 best = null;
                 if a == null || fallback == null { return null; } else { return a + fallback; }
             }
             fn listed() -> f32 { return (names ?? []).length + (best ?? 1.0) * 2.0; }
             fn compared(a: f32?) -> bool { return a == 1.0 || a == null; }
         }",
    );
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn every_misuse_of_an_optional_is_refused() {
    let found = messages(
        r#"script S {
             var best: f32? = null;
             var names: List<String>? = null;
             fn f(n: f32, text: String?) {
                 let plain: f32 = best;
                 let sum = best + 1.0;
                 let size = text.length;
                 names.push("a");
                 let first = names[0];
                 let never = n ?? 2.0;
                 let wrong = best ?? "zero";
                 if best != null { let used: f32 = best; }
             }
         }"#,
    );
    let all = found.join("\n");
    for expected in [
        "cannot assign `number?` to `number` -- it may be `null`: give a fallback with `?? value`",
        "expected `number`, found `number?` -- it may be `null`",
        "this is `String?`, which may be `null`",
        "this is `List<String>?`, which may be `null`",
        "this is `number`, which is never `null`, so `??` never uses its fallback",
        "the fallback is `String`, but the value is `number`",
    ] {
        assert!(all.contains(expected), "missing {expected:?} in:\n{all}");
    }
    // A `var` field is not narrowed by a check: it could change in between.
    assert!(
        found
            .iter()
            .filter(|message| message.contains("cannot assign `number?` to `number`"))
            .count()
            >= 2,
        "{all}"
    );
}

#[test]
fn a_check_narrows_the_rest_of_its_own_condition() {
    let found = messages(
        r"script S {
             fn far(hit: f32?) -> bool { return hit == null || hit > 4.0; }
             fn near(hit: f32?) -> bool { return hit != null && hit < 4.0; }
             fn both(a: f32?, b: f32?) -> bool {
                 return (a != null && b != null) && a + b > 1.0;
             }
             fn guard(a: f32?, b: f32?) -> f32 {
                 if a == null || b == null || a > b { return 0.0; }
                 return b - a;
             }
         }",
    );
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_condition_narrows_only_where_its_check_holds() {
    let refused = |body: &str| {
        let found = messages(&format!(
            "script S {{ var kept: f32? = null; fn f(x: f32?, ready: bool) -> bool {{ {body} }} }}"
        ));
        assert!(
            found.iter().any(|message| message.contains("null")),
            "{body}: {found:?}"
        );
    };
    // The wrong operator: the right side runs exactly when `x` is `null`.
    refused("return x == null && x > 1.0;");
    refused("return x != null || x > 1.0;");
    // The check comes after the use, or did not settle it.
    refused("return x > 1.0 && x != null;");
    refused("return (ready || x != null) && x > 1.0;");
    // Nothing leaks out of the condition.
    refused("let a = x != null && x > 1.0; return x > 1.0;");
    // A field could be set back to `null`.
    refused("return kept != null && kept > 1.0;");
}
