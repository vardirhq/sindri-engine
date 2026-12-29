//! A project's own loading screen, read from `[web.loading]`.

use std::path::Path;

use serde::Deserialize;

use crate::page::escape;
use crate::write::ExportError;

/// What a project's own loading screen calls to stay up or to go.
const OWN_SCREEN_SCRIPT: &str = include_str!("loading/own.js");

/// A project's own loading screen, in place of the Sindri one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadingScreen {
    /// The piece of page it is: markup, with its styles and its script.
    pub html: String,
    /// What stands beside it in its folder, by the path it is asked for.
    pub files: Vec<(String, Vec<u8>)>,
}

/// Where the files of a project's own loading screen are written, under a
/// folder named by what is in them.
pub const LOADING_DIRECTORY: &str = "loading";

impl LoadingScreen {
    /// The folder its files are written to, which is what `{{files}}` stands
    /// for in it: named by their contents, so a changed picture is never
    /// answered from a cache holding the old one.
    #[must_use]
    pub fn directory(&self) -> String {
        let hash = self
            .files
            .iter()
            .flat_map(|(path, bytes)| path.bytes().chain([0]).chain(bytes.iter().copied()))
            .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
            });
        format!("{LOADING_DIRECTORY}/{hash:016x}")
    }

    /// A project's own loading screen, inside the element the host and the page
    /// know the wait by.
    pub(crate) fn on_the_page(&self, name: &str) -> String {
        let html = self
            .html
            .replace("{{files}}", &self.directory())
            .replace("{{name}}", &escape(name));
        format!(
            "  <script>\n{OWN_SCREEN_SCRIPT}  </script>\n  \
         <div id=\"sindri-loading\" role=\"status\" aria-label=\"Loading {}\" data-own>\n\
         {html}\n  </div>\n",
            escape(name)
        )
    }
}

/// The file in the folder that is the screen itself.
const SCREEN: &str = "screen.html";

/// A loading screen a project draws for itself, in place of the Sindri one.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoadingSection {
    /// A folder, relative to the project, with `screen.html` in it and
    /// whatever that shows: pictures, a font, a sound.
    folder: String,
}

/// The screen and everything beside it, in an order that does not change from
/// one machine to the next, because the folder it is served from is named by
/// what is in it.
pub(crate) fn read_loading(
    project: &Path,
    section: &LoadingSection,
) -> Result<LoadingScreen, ExportError> {
    let bad = |what: String| ExportError::Project(format!("[web.loading] {what}"));
    let folder = project.join(&section.folder);
    let screen = folder.join(SCREEN);
    if section.folder.trim().is_empty() || !screen.is_file() {
        return Err(bad(format!(
            "folder {:?} has no {SCREEN} in it",
            section.folder
        )));
    }
    let html = std::fs::read_to_string(&screen)
        .map_err(|error| ExportError::unreadable(&screen, &error))?;
    let lower = html.to_ascii_lowercase();
    if lower.contains("<!doctype") || lower.contains("<html") || lower.contains("<body") {
        return Err(bad(format!(
            "{SCREEN} is a whole page, and it is put inside the game's: leave out \
             the doctype, <html>, <head> and <body>"
        )));
    }
    let mut files = Vec::new();
    gather(&folder, "", &mut files)?;
    files.sort();
    Ok(LoadingScreen { html, files })
}

/// Every file under `folder` but the screen itself and hidden ones, by its
/// path from there.
fn gather(
    folder: &Path,
    under: &str,
    files: &mut Vec<(String, Vec<u8>)>,
) -> Result<(), ExportError> {
    let unreadable = |error: std::io::Error| ExportError::unreadable(folder, &error);
    for entry in std::fs::read_dir(folder).map_err(unreadable)? {
        let entry = entry.map_err(unreadable)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if name.starts_with('.') || (under.is_empty() && name == SCREEN) {
            continue;
        }
        if path.is_dir() {
            gather(&path, &format!("{under}{name}/"), files)?;
        } else {
            let bytes =
                std::fs::read(&path).map_err(|error| ExportError::unreadable(&path, &error))?;
            files.push((format!("{under}{name}"), bytes));
        }
    }
    Ok(())
}
