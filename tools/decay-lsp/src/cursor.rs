//! Where in the source the cursor is: in code, a comment, or the text a call
//! is being given, and which of its arguments that is.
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
    /// How many commas have gone by directly inside it.
    commas: usize,
}

pub(crate) fn cursor(before: &str) -> Cursor {
    let mut open: Vec<Open> = Vec::new();
    let mut characters = before.char_indices().peekable();
    while let Some((at, character)) = characters.next() {
        match character {
            '/' if characters.peek().is_some_and(|(_, next)| *next == '/') => {
                let ends = characters.any(|(_, character)| character == '\n');
                if !ends {
                    return Cursor::Comment;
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
                    let argument = open
                        .pop()
                        .filter(|open| open.bracket == '(' && !open.callee.is_empty())
                        .map(|open| (open.callee, open.commas));
                    return Cursor::Text(argument);
                }
            }
            '(' | '[' | '{' => open.push(Open {
                bracket: character,
                callee: callee(&before[..at]),
                commas: 0,
            }),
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
    Cursor::Code
}

fn callee(before: &str) -> String {
    let before = before.trim_end();
    let start = before
        .rfind(|character: char| {
            !(character.is_ascii_alphanumeric() || character == '_' || character == '.')
        })
        .map_or(0, |at| {
            at + before[at..].chars().next().map_or(1, char::len_utf8)
        });
    before[start..].to_owned()
}

#[cfg(test)]
mod tests {
    use super::{Cursor, cursor};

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
}
