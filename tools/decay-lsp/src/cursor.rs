//! Where in the source the cursor is: in code, a comment, or text, and which
//! argument of which call it is writing.
//!
//! Read from the characters rather than the parse, because a file being typed
//! into is one that does not parse: `World.find("` has no end yet.

/// What the characters before the cursor leave it in the middle of.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Cursor {
    Code,
    Comment,
    /// Between quotes, in the given argument of a call, if it is in one.
    Text(Option<(String, usize)>),
}

/// An opened bracket, not yet closed.
struct Open {
    bracket: char,
    /// The name before a `(`: `World.find`.
    callee: String,
    /// Whether that name is being declared, as in `fn update(`, not called.
    declares: bool,
    /// How many commas have gone by directly inside it.
    commas: usize,
}

pub(crate) fn cursor(before: &str) -> Cursor {
    let (place, mut open) = scan(before);
    match place {
        Place::Code => Cursor::Code,
        Place::Comment => Cursor::Comment,
        Place::Text => Cursor::Text(
            open.pop()
                .filter(|open| open.bracket == '(' && !open.callee.is_empty())
                .map(|open| (open.callee, open.commas)),
        ),
    }
}

/// The nearest call the cursor is inside the parentheses of, and which of its
/// arguments it is at, whatever that argument is made of.
pub(crate) fn call_around(before: &str) -> Option<(String, usize)> {
    let (place, open) = scan(before);
    if place == Place::Comment {
        return None;
    }
    open.into_iter()
        .rev()
        // Past the start of a block, a call is one the block is not part of.
        .take_while(|open| open.bracket != '{')
        .find(|open| open.bracket == '(' && !open.callee.is_empty())
        .filter(|open| !open.declares)
        .map(|open| (open.callee, open.commas))
}

#[derive(PartialEq, Eq)]
enum Place {
    Code,
    Comment,
    Text,
}

/// What the end of `before` is in, and every bracket still open there.
fn scan(before: &str) -> (Place, Vec<Open>) {
    let mut open: Vec<Open> = Vec::new();
    let mut characters = before.char_indices().peekable();
    while let Some((at, character)) = characters.next() {
        match character {
            '/' if characters.peek().is_some_and(|(_, next)| *next == '/') => {
                let ends = characters.any(|(_, character)| character == '\n');
                if !ends {
                    return (Place::Comment, open);
                }
            }
            '"' => {
                // Text never runs past its line, so a quote left open on an
                // earlier one does not swallow the rest of the file.
                let mut closed = false;
                while let Some((_, character)) = characters.next() {
                    match character {
                        '\\' => drop(characters.next()),
                        '"' | '\n' => {
                            closed = true;
                            break;
                        }
                        _ => {}
                    }
                }
                if !closed {
                    return (Place::Text, open);
                }
            }
            '(' | '[' | '{' => {
                let (lead, callee) = callee(&before[..at]);
                open.push(Open {
                    bracket: character,
                    declares: matches!(lead.split_whitespace().last(), Some("fn" | "on" | "event")),
                    callee: callee.to_owned(),
                    commas: 0,
                });
            }
            ')' | ']' | '}' => {
                let opening = match character {
                    ')' => '(',
                    ']' => '[',
                    _ => '{',
                };
                // Closing a block closes whatever was left open inside it; a
                // stray bracket closes nothing.
                if let Some(at) = open.iter().rposition(|open| open.bracket == opening) {
                    open.truncate(at);
                }
            }
            ',' => {
                if let Some(open) = open.last_mut() {
                    open.commas += 1;
                }
            }
            _ => {}
        }
    }
    (Place::Code, open)
}

/// The dotted name `before` ends with, and what comes before that.
fn callee(before: &str) -> (&str, &str) {
    let before = before.trim_end();
    let start = before
        .rfind(|character: char| {
            !(character.is_ascii_alphanumeric() || character == '_' || character == '.')
        })
        .map_or(0, |at| {
            at + before[at..].chars().next().map_or(1, char::len_utf8)
        });
    before.split_at(start)
}

#[cfg(test)]
mod tests {
    use super::{Cursor, call_around, cursor};

    fn text(callee: &str, argument: usize) -> Cursor {
        Cursor::Text(Some((callee.to_owned(), argument)))
    }

    #[test]
    fn text_knows_its_call_and_argument() {
        assert_eq!(cursor("World.find(\"Pla"), text("World.find", 0));
        assert_eq!(cursor("World.has_tag(it, \""), text("World.has_tag", 1));
        assert_eq!(
            cursor("play(min(1.0, 2.0), [1.0, 2.0], \"a, (\", \""),
            text("play", 3)
        );
        assert_eq!(cursor("if World.find( \""), text("World.find", 0));
        assert_eq!(cursor("let name = \"a"), Cursor::Text(None));
        assert_eq!(cursor("find([\"a"), Cursor::Text(None));
        assert_eq!(cursor("(\"a"), Cursor::Text(None));
    }

    #[test]
    fn closed_text_and_comments_are_over() {
        assert_eq!(cursor("World.find(\"Player\")."), Cursor::Code);
        assert_eq!(cursor("print(\"say \\\"hi\\\"\"); a"), Cursor::Code);
        assert_eq!(cursor("print(\"say \\\"hi"), text("print", 0));
        assert_eq!(cursor("let a = 1.0; // it's \"so"), Cursor::Comment);
        assert_eq!(cursor("// a \"note\n"), Cursor::Code);
        assert_eq!(cursor("print(\"https://a\"); b"), Cursor::Code);
    }

    /// The line above may be half written too.
    #[test]
    fn unfinished_code_before_the_cursor_is_not_in_the_way() {
        assert_eq!(
            cursor("fn a() { print(\"oops\n }\n fn b() { Audio.play(\""),
            text("Audio.play", 0)
        );
        assert_eq!(cursor("fn a() { print(\"oops\n let"), Cursor::Code);
        assert_eq!(cursor(") } Scene.go(\"🚀"), text("Scene.go", 0));
        assert_eq!(cursor("\"🚀\"🚀(\""), Cursor::Text(None));
    }

    #[test]
    fn a_call_is_found_around_whatever_its_argument_is() {
        let call = |callee: &str, at| Some((callee.to_owned(), at));
        assert_eq!(call_around("clamp("), call("clamp", 0));
        assert_eq!(call_around("clamp(min(1.0, 2.0), 3"), call("clamp", 1));
        assert_eq!(call_around("clamp(min(1.0, "), call("min", 1));
        assert_eq!(call_around("clamp(1.0, (2.0 + "), call("clamp", 1));
        assert_eq!(call_around("show([1.0, 2.0"), call("show", 0));
        assert_eq!(call_around("World.find(\"a, b"), call("World.find", 0));
        assert_eq!(call_around("World.find(\"a\")"), None);
        assert_eq!(call_around("fn update(dt: number"), None);
        assert_eq!(call_around("fn a() { oops(1.0 }\n fn b() { "), None);
        assert_eq!(call_around("find( // a note"), None);
    }
}
