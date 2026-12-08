//! A page's tree as scene entities: the structure half of an import.
//!
//! Every element is an entity carrying its classes and its tag in
//! `weave.style`, so the page's own selectors reach it, and a box sized by
//! its content, as an HTML element with no size of its own is. Every
//! element can be painted, so each has a transparent shape for its
//! background and border to land in. Each run of text is an entity of its
//! own inside the element it is in: CSS's anonymous box, which inherits
//! the element's text style. Paint order is the page's: each entity draws
//! over the ones before it.
//!
//! What the page looks like is the stylesheet's to say, so nothing here
//! reads a style; the elements with a behaviour the engine has (a button)
//! get that behaviour.

use std::collections::BTreeSet;

use crate::Problem;
use crate::parse::{Element, Node};

/// Elements that are a page's furniture rather than its content.
const SKIPPED: [&str; 6] = ["head", "script", "style", "link", "meta", "title"];

/// Elements that sit inside a line of text in a browser. Sindri has no
/// inline layout, so one beside text is laid out as a block of its own.
const INLINE: [&str; 12] = [
    "a", "abbr", "b", "code", "em", "i", "kbd", "label", "small", "span", "strong", "u",
];

/// Form controls the engine has a widget for but this does not import yet.
const NOT_YET: [&str; 6] = ["input", "select", "textarea", "img", "svg", "canvas"];

pub(crate) struct Builder {
    pub entities: Vec<serde_json::Value>,
    pub problems: Vec<Problem>,
    /// Each element's `style` attribute, by the ID it was given, in page
    /// order.
    pub inline: Vec<(String, String)>,
    ids: BTreeSet<String>,
    layer: i64,
}

impl Builder {
    pub fn new() -> Self {
        Self {
            entities: Vec::new(),
            problems: Vec::new(),
            inline: Vec::new(),
            ids: BTreeSet::new(),
            layer: 0,
        }
    }

    /// An ID nothing has yet: the page's own where it gave one, or the
    /// element's first class or tag with a number.
    fn unique(&mut self, wanted: Option<&str>, stem: &str) -> String {
        if let Some(wanted) = wanted.map(str::trim).filter(|id| !id.is_empty())
            && self.ids.insert(wanted.to_owned())
        {
            return wanted.to_owned();
        }
        let mut count = 1;
        loop {
            let id = format!("{stem}-{count}");
            if self.ids.insert(id.clone()) {
                return id;
            }
            count += 1;
        }
    }

    fn next_layer(&mut self) -> i64 {
        self.layer += 1;
        self.layer
    }

    /// `element` and everything in it, under `parent`.
    pub fn element(&mut self, element: &Element, parent: Option<&str>) {
        if SKIPPED.contains(&element.tag.as_str()) {
            if element.tag == "script" {
                self.problem(
                    element,
                    "a <script> is not imported: behaviour belongs in a Decay script",
                );
            }
            return;
        }
        if NOT_YET.contains(&element.tag.as_str()) {
            self.problem(
                element,
                &format!("<{}> is not imported yet, and is left out", element.tag),
            );
            return;
        }
        if element.tag == "br" {
            return;
        }
        let classes: Vec<String> = element
            .attribute("class")
            .unwrap_or_default()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let stem = classes
            .first()
            .cloned()
            .unwrap_or_else(|| element.tag.clone());
        let id = self.unique(element.attribute("id"), &stem);
        if let Some(style) = element.attribute("style").map(str::trim)
            && !style.is_empty()
        {
            self.inline.push((id.clone(), style.to_owned()));
        }
        let mut components = serde_json::json!({
            "weave.style": { "classes": classes, "element": element.tag },
            // `auto` on both axes: an element is as big as what it holds
            // until its stylesheet says otherwise.
            "sindri.ui.box": { "fit_content": [true, true] },
            "sindri.ui.shape": {
                "fill": [0.0, 0.0, 0.0, 0.0],
                "stroke": [0.0, 0.0, 0.0, 0.0],
                "stroke_width": 0.0,
                "layer": self.next_layer()
            }
        });
        if element.tag == "button" {
            components["sindri.ui.button"] = serde_json::json!({
                "disabled": element.attribute("disabled").is_some()
            });
        }
        let mut entity = serde_json::json!({
            "id": id,
            "name": id,
            "transform_3d": { "scale": [0.0, 0.0, 1.0] },
            "components": components
        });
        if let Some(parent) = parent {
            entity["parent"] = parent.into();
        }
        self.entities.push(entity);
        self.children(element, &id);
    }

    fn children(&mut self, element: &Element, id: &str) {
        let has_text = element
            .children
            .iter()
            .any(|child| matches!(child, Node::Text(text) if !collapse(text).is_empty()));
        let mut run = String::new();
        let mut texts = 0;
        for child in &element.children {
            match child {
                Node::Text(text) => run.push_str(text),
                Node::Element(inner) if inner.tag == "br" => run.push('\n'),
                Node::Element(inner) => {
                    self.text(&run, id, &mut texts);
                    run.clear();
                    if has_text && INLINE.contains(&inner.tag.as_str()) {
                        self.problem(
                            inner,
                            &format!(
                                "<{}> inside a line of text is laid out as a block of its own: \
                                 text does not flow around elements yet",
                                inner.tag
                            ),
                        );
                    }
                    self.element(inner, Some(id));
                }
            }
        }
        self.text(&run, id, &mut texts);
    }

    /// A run of text as the anonymous box CSS gives it, if it has words.
    fn text(&mut self, run: &str, parent: &str, count: &mut usize) {
        let text = run.split('\n').map(collapse).collect::<Vec<_>>().join("\n");
        let text = text.trim_matches('\n');
        if text.is_empty() {
            return;
        }
        *count += 1;
        let wanted = if *count == 1 {
            format!("{parent}-text")
        } else {
            format!("{parent}-text-{count}")
        };
        let id = self.unique(Some(&wanted), &wanted);
        let layer = self.next_layer();
        self.entities.push(serde_json::json!({
            "id": id,
            "name": id,
            "parent": parent,
            "transform_3d": { "scale": [0.0, 0.0, 1.0] },
            "components": {
                "weave.style": { "classes": [] },
                "sindri.ui.box": { "fit_content": [true, true] },
                // Lines wrap and start at the left, as a page's do; the font
                // is the stylesheet's `font-family`.
                "sindri.ui.text": {
                    "text": text,
                    "font": "",
                    "wrap": "word",
                    "line_align": "left",
                    "anchor": "center",
                    "layer": layer
                }
            }
        }));
    }

    fn problem(&mut self, element: &Element, message: &str) {
        self.problems.push(Problem {
            line: element.line,
            message: message.to_owned(),
        });
    }
}

/// Text with its whitespace collapsed as CSS collapses it: every run of
/// spaces, tabs and line breaks one space, and none at either end.
fn collapse(text: &str) -> String {
    text.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
}
