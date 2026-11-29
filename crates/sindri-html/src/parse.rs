//! Markup read into a tree: the part of HTML an authored page uses.
//!
//! Not a browser's parser. A browser's spends most of its rules on repairing
//! markup that is broken, and a repaired tree is a guess at what was meant.
//! This reads markup that someone wrote on purpose (tags and attributes,
//! void elements, comments, the doctype, the text in `<style>` and
//! `<script>`, character references, and the end tags HTML lets an author
//! leave out) and stops at anything else with where it is and what is
//! wrong, so whoever wrote it, a person or an agent, can fix the page.

use crate::references::decode;

/// One node of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Element(Element),
    Text(String),
}

/// An element: its tag, attributes in the order written, children, and the
/// line it starts on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    pub tag: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Node>,
    pub line: usize,
}

impl Element {
    /// An attribute's value, by name.
    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(written, _)| written == name)
            .map(|(_, value)| value.as_str())
    }

    /// The first descendant (or this element) with `tag`.
    #[must_use]
    pub fn find(&self, tag: &str) -> Option<&Self> {
        if self.tag == tag {
            return Some(self);
        }
        self.children.iter().find_map(|child| match child {
            Node::Element(element) => element.find(tag),
            Node::Text(_) => None,
        })
    }
}

/// Markup that could not be read, and where.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("line {line}, column {column}: {message}")]
pub struct ParseError {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

/// Elements that never have content or an end tag.
const VOID: [&str; 14] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr", "param",
];

/// Elements whose content is text up to their own end tag, never markup.
const RAW: [&str; 4] = ["script", "style", "textarea", "title"];

/// Elements that end an open `<p>`, as HTML lets an author leave its end out.
const CLOSES_P: [&str; 26] = [
    "address",
    "article",
    "aside",
    "blockquote",
    "details",
    "div",
    "dl",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "main",
    "nav",
    "ol",
    "p",
    "section",
    "ul",
];

/// Reads a page into its root element, `<html>`, made if the page left it
/// out.
///
/// # Errors
/// Markup this does not read: an end tag that closes nothing open, an
/// element left open at the end, a tag that does not end.
pub fn parse(source: &str) -> Result<Element, ParseError> {
    let mut reader = Reader {
        source,
        at: 0,
        stack: vec![Element {
            tag: String::new(),
            attributes: Vec::new(),
            children: Vec::new(),
            line: 1,
        }],
    };
    reader.run()?;
    let mut document = reader.stack.pop().expect("the document is never popped");
    let html = document
        .children
        .iter()
        .position(|node| matches!(node, Node::Element(element) if element.tag == "html"));
    Ok(match html {
        Some(index) => match document.children.swap_remove(index) {
            Node::Element(html) => html,
            Node::Text(_) => unreachable!("found as an element"),
        },
        None => Element {
            tag: "html".to_owned(),
            attributes: Vec::new(),
            children: document.children,
            line: 1,
        },
    })
}

struct Reader<'a> {
    source: &'a str,
    at: usize,
    stack: Vec<Element>,
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        &self.source[self.at..]
    }

    fn error(&self, at: usize, message: impl Into<String>) -> ParseError {
        let before = &self.source[..at];
        let line = before.matches('\n').count() + 1;
        let column = before
            .rsplit('\n')
            .next()
            .map_or(0, |line| line.chars().count())
            + 1;
        ParseError {
            line,
            column,
            message: message.into(),
        }
    }

    fn line(&self) -> usize {
        self.source[..self.at].matches('\n').count() + 1
    }

    fn run(&mut self) -> Result<(), ParseError> {
        while self.at < self.source.len() {
            let rest = self.rest();
            if let Some(comment) = rest.strip_prefix("<!--") {
                let end = comment
                    .find("-->")
                    .ok_or_else(|| self.error(self.at, "a comment that does not end"))?;
                self.at += 4 + end + 3;
            } else if rest.starts_with("<!") || rest.starts_with("<?") {
                let end = rest
                    .find('>')
                    .ok_or_else(|| self.error(self.at, "a declaration that does not end"))?;
                self.at += end + 1;
            } else if rest.starts_with("</") {
                self.end_tag()?;
            } else if rest.starts_with('<')
                && rest[1..].starts_with(|c: char| c.is_ascii_alphabetic())
            {
                self.start_tag()?;
            } else {
                let end = rest[1..].find('<').map_or(rest.len(), |end| end + 1);
                let text = decode(&rest[..end]);
                self.at += end;
                self.push(Node::Text(text));
            }
        }
        if self.stack.len() > 1 {
            let open = self.stack.last().expect("more than one open");
            if !optional_end(&open.tag) {
                return Err(self.error(
                    self.source.len(),
                    format!(
                        "<{}> opened on line {} is never closed",
                        open.tag, open.line
                    ),
                ));
            }
            while self.stack.len() > 1 {
                self.close_top();
            }
        }
        Ok(())
    }

    fn push(&mut self, node: Node) {
        self.stack
            .last_mut()
            .expect("the document is always open")
            .children
            .push(node);
    }

    fn close_top(&mut self) {
        let closed = self.stack.pop().expect("an element is open");
        self.push(Node::Element(closed));
    }

    fn open_tags(&self) -> impl Iterator<Item = &str> {
        self.stack
            .iter()
            .skip(1)
            .map(|element| element.tag.as_str())
    }

    fn start_tag(&mut self) -> Result<(), ParseError> {
        let start = self.at;
        let line = self.line();
        self.at += 1;
        let tag = self.name().to_ascii_lowercase();
        let mut attributes = Vec::new();
        let self_closing = loop {
            self.skip_space();
            let rest = self.rest();
            if rest.starts_with("/>") {
                self.at += 2;
                break true;
            }
            if rest.starts_with('>') {
                self.at += 1;
                break false;
            }
            if rest.is_empty() {
                return Err(self.error(start, format!("<{tag}> does not end")));
            }
            let name = self.name().to_ascii_lowercase();
            if name.is_empty() {
                return Err(self.error(self.at, format!("an unreadable attribute in <{tag}>")));
            }
            self.skip_space();
            let value = if self.rest().starts_with('=') {
                self.at += 1;
                self.skip_space();
                self.value(&tag)?
            } else {
                String::new()
            };
            attributes.push((name, value));
        };
        self.implied_ends(&tag);
        let element = Element {
            tag: tag.clone(),
            attributes,
            children: Vec::new(),
            line,
        };
        if VOID.contains(&tag.as_str()) || self_closing {
            self.push(Node::Element(element));
            return Ok(());
        }
        if RAW.contains(&tag.as_str()) {
            let close = format!("</{tag}");
            let end = self
                .rest()
                .to_ascii_lowercase()
                .find(&close)
                .ok_or_else(|| self.error(start, format!("<{tag}> is never closed")))?;
            let content = self.rest()[..end].to_owned();
            self.at += end;
            let mut element = element;
            if !content.is_empty() {
                element
                    .children
                    .push(Node::Text(if tag == "textarea" || tag == "title" {
                        decode(&content)
                    } else {
                        content
                    }));
            }
            self.stack.push(element);
            return self.end_tag();
        }
        self.stack.push(element);
        Ok(())
    }

    /// The end tags HTML lets an author leave out, closed where the next
    /// start tag implies them.
    fn implied_ends(&mut self, tag: &str) {
        if CLOSES_P.contains(&tag) && self.open_tags().any(|open| open == "p") {
            while self.top() != Some("p") {
                self.close_top();
            }
            self.close_top();
        }
        let siblings: &[&str] = match tag {
            "li" => &["li"],
            "option" => &["option"],
            "dt" | "dd" => &["dt", "dd"],
            "tr" => &["tr", "td", "th"],
            "td" | "th" => &["td", "th"],
            _ => &[],
        };
        if self.top().is_some_and(|open| siblings.contains(&open)) {
            self.close_top();
            if tag == "tr" && self.top() == Some("tr") {
                self.close_top();
            }
        }
    }

    /// The innermost open element's tag.
    fn top(&self) -> Option<&str> {
        self.stack
            .last()
            .filter(|_| self.stack.len() > 1)
            .map(|element| element.tag.as_str())
    }

    fn end_tag(&mut self) -> Result<(), ParseError> {
        let start = self.at;
        self.at += 2;
        let tag = self.name().to_ascii_lowercase();
        self.skip_space();
        if !self.rest().starts_with('>') {
            return Err(self.error(start, format!("</{tag}> does not end")));
        }
        self.at += 1;
        let Some(depth) = self
            .stack
            .iter()
            .skip(1)
            .rposition(|element| element.tag == tag)
            .map(|index| index + 1)
        else {
            return Err(self.error(start, format!("</{tag}> closes nothing that is open")));
        };
        // Anything still open inside it must be an element whose end may be
        // left out; anything else is misnested, which this will not guess at.
        while self.stack.len() - 1 > depth {
            let open = self.stack.last().expect("deeper than the match");
            if !optional_end(&open.tag) {
                return Err(self.error(
                    start,
                    format!(
                        "</{tag}> closes <{tag}> while <{}> from line {} is still open",
                        open.tag, open.line
                    ),
                ));
            }
            self.close_top();
        }
        self.close_top();
        Ok(())
    }

    fn name(&mut self) -> &str {
        let rest = self.rest();
        let end = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '>' | '/' | '='))
            .unwrap_or(rest.len());
        let start = self.at;
        self.at += end;
        &self.source[start..self.at]
    }

    fn skip_space(&mut self) {
        let rest = self.rest();
        self.at += rest.len() - rest.trim_start().len();
    }

    fn value(&mut self, tag: &str) -> Result<String, ParseError> {
        let rest = self.rest();
        if let Some(quote) = rest.chars().next().filter(|c| matches!(c, '"' | '\'')) {
            let end = rest[1..].find(quote).ok_or_else(|| {
                self.error(
                    self.at,
                    format!("an attribute value in <{tag}> that does not end"),
                )
            })?;
            let value = decode(&rest[1..=end]);
            self.at += end + 2;
            return Ok(value);
        }
        let end = rest
            .find(|c: char| c.is_whitespace() || c == '>')
            .unwrap_or(rest.len());
        let value = decode(&rest[..end]);
        self.at += end;
        Ok(value)
    }
}

/// Elements whose end tag an author may leave out.
fn optional_end(tag: &str) -> bool {
    matches!(
        tag,
        "html" | "head" | "body" | "p" | "li" | "option" | "dt" | "dd" | "tr" | "td" | "th"
    )
}

#[cfg(test)]
mod tests {
    use super::{Node, parse};

    fn tags(node: &Node) -> String {
        match node {
            Node::Text(text) => format!("'{}'", text.trim()),
            Node::Element(element) => {
                let inner: Vec<String> = element
                    .children
                    .iter()
                    .filter(|child| !matches!(child, Node::Text(text) if text.trim().is_empty()))
                    .map(tags)
                    .collect();
                format!("{}[{}]", element.tag, inner.join(" "))
            }
        }
    }

    #[test]
    fn a_page_reads_into_its_tree() {
        let html = parse(
            r#"<!doctype html>
            <html><head><style>.a > b { color: red; }</style></head>
            <body><!-- note --><div id="x" class="a b" hidden>One &amp; two<br>three</div>
            <input type=range value='3'></body></html>"#,
        )
        .expect("parses");
        assert_eq!(
            tags(&Node::Element(html.clone())),
            "html[head[style['.a > b { color: red; }']] body[div['One & two' br[] 'three'] input[]]]"
        );
        let div = html.find("div").expect("the div");
        assert_eq!(div.attribute("class"), Some("a b"));
        assert_eq!(div.attribute("hidden"), Some(""));
        assert_eq!(div.line, 3);
        assert_eq!(
            html.find("input")
                .and_then(|input| input.attribute("value")),
            Some("3")
        );
    }

    #[test]
    fn end_tags_html_lets_an_author_leave_out_are_implied() {
        let html = parse("<ul><li>a<li>b</ul><p>one<p>two<div>x</div>").expect("parses");
        assert_eq!(
            tags(&Node::Element(html)),
            "html[ul[li['a'] li['b']] p['one'] p['two'] div['x']]"
        );
    }

    #[test]
    fn misnested_or_unclosed_markup_says_where() {
        let error = parse("<div>\n  <span>a</div>").expect_err("misnested");
        assert_eq!((error.line, error.column), (2, 10));
        assert!(error.message.contains("<span> from line 2"), "{error}");
        let error = parse("<section>\n<div>").expect_err("unclosed");
        assert!(error.message.contains("<div> opened on line 2"), "{error}");
        let error = parse("</div>").expect_err("closes nothing");
        assert_eq!((error.line, error.column), (1, 1));
    }
}
