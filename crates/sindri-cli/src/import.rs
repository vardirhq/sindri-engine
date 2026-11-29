//! `sindri import html`: a page written in HTML and CSS, as a scene and its
//! stylesheet in a project.
//!
//! The markup becomes `NAME.scene` and the page's CSS `NAME.weave`, as
//! written, after a `@use` of `html.weave`, the browser's own defaults
//! (`sindri_html::DEFAULTS`). A linked stylesheet is read beside the page,
//! and the fonts its `@font-face` rules name are copied to where the
//! stylesheet now is, so their `url()`s still find them. What the import
//! could not represent is reported line by line rather than left out
//! silently.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::report::SCHEMA_VERSION;

/// What `import html` wrote, and what it could not bring across.
#[derive(Serialize)]
pub struct ImportReport {
    pub schema_version: u32,
    pub page: String,
    /// Every file written, relative to the output folder.
    pub wrote: Vec<String>,
    /// The stylesheet and fonts a project includes for the scene to draw.
    pub include: Vec<String>,
    pub problems: Vec<ImportProblem>,
}

#[derive(Serialize)]
pub struct ImportProblem {
    /// The page's line, or zero for the page as a whole.
    pub line: usize,
    pub message: String,
}

impl ImportReport {
    #[must_use]
    pub fn human(&self) -> String {
        let mut text = format!("Imported {}\n", self.page);
        for file in &self.wrote {
            text.push_str("  wrote ");
            text.push_str(file);
            text.push('\n');
        }
        if !self.include.is_empty() {
            text.push_str("Add to [assets].include in sindri.toml:\n  ");
            text.push_str(&self.include.join(", "));
            text.push('\n');
        }
        for problem in &self.problems {
            if problem.line > 0 {
                let _ = writeln!(text, "  line {}: {}", problem.line, problem.message);
            } else {
                let _ = writeln!(text, "  {}", problem.message);
            }
        }
        text
    }
}

/// Imports `page` into the folder `out`.
///
/// # Errors
/// A page that will not read or parse, a linked stylesheet that is not
/// there, or a file that cannot be written.
pub fn import_html(page: &Path, out: &Path) -> Result<ImportReport, String> {
    let source = std::fs::read_to_string(page)
        .map_err(|error| format!("could not read {}: {error}", page.display()))?;
    let stem = page
        .file_stem()
        .and_then(|stem| stem.to_str())
        .ok_or("the page needs a file name")?;
    let imported = sindri_html::import(&source, stem)
        .map_err(|error| format!("{}: {error}", page.display()))?;
    let beside = page.parent().unwrap_or_else(|| Path::new("."));
    let mut parts = Vec::new();
    for style in &imported.styles {
        parts.push(match style {
            sindri_html::Style::Inline(text) => text.clone(),
            sindri_html::Style::Linked(href) => std::fs::read_to_string(beside.join(href))
                .map_err(|error| format!("could not read the linked stylesheet {href}: {error}"))?,
        });
    }
    let (sheet, sheet_problems) = sindri_html::stylesheet(&parts);

    std::fs::create_dir_all(out)
        .map_err(|error| format!("could not make {}: {error}", out.display()))?;
    let scene = serde_json::to_string_pretty(&imported.scene).map_err(|error| error.to_string())?;
    let files = [
        (format!("{stem}.scene"), scene + "\n"),
        (format!("{stem}.weave"), sheet.clone()),
        (
            sindri_html::DEFAULTS_FILE.to_owned(),
            sindri_html::DEFAULTS.to_owned(),
        ),
    ];
    let mut wrote = Vec::new();
    for (name, text) in &files {
        write(&out.join(name), text)?;
        wrote.push(name.clone());
    }
    let mut include = vec![format!("{stem}.weave")];
    for font in font_urls(&sheet) {
        let (from, to) = (beside.join(&font), out.join(&font));
        if from != to {
            if let Some(folder) = to.parent() {
                std::fs::create_dir_all(folder)
                    .map_err(|error| format!("could not make {}: {error}", folder.display()))?;
            }
            std::fs::copy(&from, &to)
                .map_err(|error| format!("could not copy the font {font}: {error}"))?;
            wrote.push(font.clone());
        }
        include.push(font);
    }
    let problems = imported
        .problems
        .into_iter()
        .chain(sheet_problems)
        .map(|problem| ImportProblem {
            line: problem.line,
            message: problem.message,
        })
        .collect();
    Ok(ImportReport {
        schema_version: SCHEMA_VERSION,
        page: page.display().to_string(),
        wrote,
        include,
        problems,
    })
}

fn write(path: &PathBuf, text: &str) -> Result<(), String> {
    std::fs::write(path, text)
        .map_err(|error| format!("could not write {}: {error}", path.display()))
}

/// The relative file each `@font-face` names in its `src`.
fn font_urls(sheet: &str) -> Vec<String> {
    let mut fonts = Vec::new();
    for block in sheet.split("@font-face").skip(1) {
        let block = block.split('}').next().unwrap_or_default();
        let Some(url) = block
            .split_once("url(")
            .and_then(|(_, rest)| rest.split_once(')'))
            .map(|(url, _)| url.trim().trim_matches(|c| c == '"' || c == '\''))
        else {
            continue;
        };
        if !url.contains("://") && !url.starts_with('/') && !fonts.iter().any(|f| f == url) {
            fonts.push(url.to_owned());
        }
    }
    fonts
}

#[cfg(test)]
mod tests {
    use super::font_urls;

    #[test]
    fn a_stylesheet_names_its_font_files() {
        let sheet = r#"@font-face { font-family: "A"; src: url(fonts/a.ttf); }
            @font-face { font-family: "B"; src: url('fonts/b.ttf') format("truetype"); }
            @font-face { font-family: "C"; src: url(https://example.com/c.ttf); }"#;
        assert_eq!(font_urls(sheet), ["fonts/a.ttf", "fonts/b.ttf"]);
    }
}
