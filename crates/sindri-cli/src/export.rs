//! `project export`: what `sindri-export` packages, reported.

use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;
use sindri_export::{Instead, PackageTarget, Packaged, package, package_beside};

/// What an export made.
#[derive(Debug, Serialize)]
pub struct Exported {
    schema_version: u32,
    #[serde(flatten)]
    made: Packaged,
}

impl Exported {
    pub fn human(&self) -> String {
        let made = &self.made;
        let mut text = String::new();
        let _ = writeln!(
            text,
            "{} for {}: {} files",
            made.name, made.target, made.assets
        );
        // An app is the file to hand out, so it is named once.
        if made.start != made.archive {
            let _ = writeln!(text, "  play it    {}", made.start.display());
        }
        #[allow(clippy::cast_precision_loss)]
        let size = made.archive_bytes as f64 / 1_000_000.0;
        let _ = writeln!(
            text,
            "  hand out   {} ({size:.1} MB)",
            made.archive.display()
        );
        if let Some(key) = &made.new_key {
            let _ = writeln!(
                text,
                "  keep       {}: the key made to sign your apps. A phone takes an update \
                 only if the same key signed it.",
                key.display()
            );
        }
        text
    }
}

/// Exports the project at `project` into `out`, or beside the project.
pub fn export(
    project: &Path,
    target: PackageTarget,
    out: Option<&Path>,
    instead: Instead<'_>,
) -> Result<Exported, String> {
    let out = match out {
        Some(out) => out.to_path_buf(),
        None => package_beside(project)?,
    };
    let made = package(project, target, &out, instead)?;
    Ok(Exported {
        schema_version: 1,
        made,
    })
}
