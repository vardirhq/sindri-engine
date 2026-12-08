//! A page written in HTML and CSS, imported as a Sindri scene and its Weave
//! stylesheet.
//!
//! The markup becomes the scene's structure (an entity per element, its
//! ID, classes and tag kept) and the page's CSS becomes its stylesheet as
//! written: Weave reads CSS as a browser does, so nothing in it is
//! translated. A small stylesheet of the browser's own defaults goes beside
//! it ([`DEFAULTS`]), which the page's `@use`s first.
//!
//! Nothing here guesses. Markup that does not read is an error with its
//! line and column, and what the import cannot represent yet is a
//! [`Problem`] naming the element, so a page can be fixed rather than
//! imported wrong without anyone knowing.

mod parse;
mod references;
mod scene;

pub use parse::{Element, Node, ParseError, parse};

/// The browser's own stylesheet for the elements an imported page uses.
pub const DEFAULTS: &str = include_str!("defaults.weave");

/// The file [`DEFAULTS`] is written to, beside the page's stylesheet.
pub const DEFAULTS_FILE: &str = "html.weave";

/// Something on the page the import left out or represents differently.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// The line in the page it is on.
    pub line: usize,
    pub message: String,
}

/// Where a part of the page's CSS is: written in it, or in a file it links.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Style {
    /// The text of a `<style>`.
    Inline(String),
    /// The `href` of a `<link rel="stylesheet">`, for the caller to read.
    Linked(String),
}

/// A page imported: its scene as JSON, its CSS in the order the page has
/// it, and what the import could not represent.
#[derive(Clone, Debug)]
pub struct Imported {
    pub scene: serde_json::Value,
    pub styles: Vec<Style>,
    pub problems: Vec<Problem>,
}

/// Imports a page, naming the scene `name`.
///
/// # Errors
/// Markup that does not read; see [`parse`].
pub fn import(page: &str, name: &str) -> Result<Imported, ParseError> {
    let html = parse(page)?;
    let mut builder = scene::Builder::new();
    let mut styles = Vec::new();
    collect_styles(&html, &mut styles);
    builder.element(&html, None);
    // A `style` attribute is a rule of its own for that element, last, so it
    // wins as an inline style does over the page's selectors (short of one
    // with more than one ID).
    if !builder.inline.is_empty() {
        let rules: Vec<String> = builder
            .inline
            .iter()
            .map(|(id, style)| format!("#{id} {{ {style} }}"))
            .collect();
        styles.push(Style::Inline(format!(
            "/* The page's style attributes. */\n{}",
            rules.join("\n")
        )));
    }
    let title = html
        .find("title")
        .and_then(|title| match title.children.first() {
            Some(Node::Text(text)) => Some(text.trim().to_owned()),
            _ => None,
        })
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| name.to_owned());
    let scene = serde_json::json!({
        "format_version": 10,
        "metadata": { "name": title },
        "entities": builder.entities
    });
    Ok(Imported {
        scene,
        styles,
        problems: builder.problems,
    })
}

fn collect_styles(element: &Element, styles: &mut Vec<Style>) {
    match element.tag.as_str() {
        "style" => {
            if let Some(Node::Text(text)) = element.children.first() {
                styles.push(Style::Inline(text.clone()));
            }
        }
        "link"
            if element
                .attribute("rel")
                .is_some_and(|rel| rel.split_whitespace().any(|word| word == "stylesheet")) =>
        {
            if let Some(href) = element.attribute("href") {
                styles.push(Style::Linked(href.to_owned()));
            }
        }
        _ => {
            for child in &element.children {
                if let Node::Element(child) = child {
                    collect_styles(child, styles);
                }
            }
        }
    }
}

/// The page's stylesheet: its CSS as written, in order, after a `@use` of
/// [`DEFAULTS_FILE`], with what it is missing that the page needs.
#[must_use]
pub fn stylesheet(parts: &[String]) -> (String, Vec<Problem>) {
    let mut sheet = format!("@use \"{DEFAULTS_FILE}\";\n");
    for part in parts {
        sheet.push('\n');
        sheet.push_str(part.trim_matches('\n'));
        sheet.push('\n');
    }
    let mut problems = Vec::new();
    if !sheet.contains("@font-face") {
        problems.push(Problem {
            line: 0,
            message: "the page declares no @font-face: text is drawn in a font the project \
                      ships, so declare one for each font-family the page uses"
                .to_owned(),
        });
    }
    (sheet, problems)
}

#[cfg(test)]
mod tests {
    use super::{Style, import, stylesheet};

    #[test]
    fn a_style_attribute_is_a_rule_for_its_element_after_the_page_css() {
        let imported = import(
            r#"<style>.fill { height: 6px; }</style><div class="fill" style="width: 80%"></div>"#,
            "bar",
        )
        .expect("imports");
        assert_eq!(
            imported.styles.last(),
            Some(&Style::Inline(
                "/* The page's style attributes. */\n#fill-1 { width: 80% }".to_owned()
            ))
        );
    }

    #[test]
    fn a_page_becomes_entities_and_its_css_is_kept() {
        let imported = import(
            r#"<html><head><title>Menu</title>
            <style>.panel { display: flex; }</style>
            <link rel="stylesheet" href="theme.css"></head>
            <body><div class="panel" id="menu">
              <h1>Hello <span>there</span></h1>
              <button class="primary">Play</button>
              <script>alert(1)</script>
            </div></body></html>"#,
            "menu",
        )
        .expect("imports");
        assert_eq!(imported.scene["metadata"]["name"], "Menu");
        let ids: Vec<&str> = imported.scene["entities"]
            .as_array()
            .expect("entities")
            .iter()
            .map(|entity| entity["id"].as_str().expect("an id"))
            .collect();
        assert_eq!(
            ids,
            [
                "html-1",
                "body-1",
                "menu",
                "h1-1",
                "h1-1-text",
                "span-1",
                "span-1-text",
                "primary-1",
                "primary-1-text"
            ]
        );
        let button = &imported.scene["entities"][7]["components"];
        assert!(button.get("sindri.ui.button").is_some());
        assert_eq!(button["weave.style"]["element"], "button");
        assert_eq!(
            imported.styles,
            [
                Style::Inline(".panel { display: flex; }".to_owned()),
                Style::Linked("theme.css".to_owned())
            ]
        );
        let messages: Vec<&str> = imported
            .problems
            .iter()
            .map(|p| p.message.as_str())
            .collect();
        assert!(
            messages
                .iter()
                .any(|m| m.contains("<span> inside a line of text"))
        );
        assert!(messages.iter().any(|m| m.contains("<script>")));
        let (sheet, problems) = stylesheet(&[".panel { display: flex; }".to_owned()]);
        assert!(sheet.starts_with("@use \"html.weave\";"));
        assert_eq!(problems.len(), 1);
    }

    #[test]
    fn the_defaults_are_weave() {
        weave::parse(super::DEFAULTS).expect("the defaults parse");
    }
}
