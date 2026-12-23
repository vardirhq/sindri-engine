//! One file to upload: a packaged game as a zip.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;

use crate::write::ExportError;

/// Zips everything in `folder` into `archive`, under `inside` when it is
/// given: a desktop game unpacks into a folder of its own, while a page must
/// have its `index.html` at the top.
///
/// Files are added in name order with a fixed date, so the same build makes
/// the same archive.
///
/// # Errors
/// A file that will not read, or an archive that will not write.
pub fn zip_folder(folder: &Path, archive: &Path, inside: Option<&str>) -> Result<u64, ExportError> {
    let mut files = Vec::new();
    list(folder, &mut files)?;
    files.sort();
    let failed = |error: &dyn std::fmt::Display| ExportError::Unwritable {
        path: archive.display().to_string(),
        reason: error.to_string(),
    };
    let file = std::fs::File::create(archive).map_err(|error| failed(&error))?;
    let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(file));
    for path in files {
        let relative = path
            .strip_prefix(folder)
            .unwrap_or(&path)
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        let name = inside.map_or_else(|| relative.clone(), |top| format!("{top}/{relative}"));
        let bytes = std::fs::read(&path).map_err(|error| ExportError::unreadable(&path, &error))?;
        let mode = if runs(&path) { 0o755 } else { 0o644 };
        let options = SimpleFileOptions::default()
            .last_modified_time(zip::DateTime::default())
            .unix_permissions(mode);
        zip.start_file(name, options)
            .map_err(|error| failed(&error))?;
        zip.write_all(&bytes).map_err(|error| failed(&error))?;
    }
    zip.finish()
        .map_err(|error| failed(&error))?
        .into_inner()
        .map_err(|error| failed(&error))?
        .metadata()
        .map(|data| data.len())
        .map_err(|error| failed(&error))
}

fn list(folder: &Path, into: &mut Vec<PathBuf>) -> Result<(), ExportError> {
    let entries =
        std::fs::read_dir(folder).map_err(|error| ExportError::unreadable(folder, &error))?;
    for entry in entries {
        let path = entry
            .map_err(|error| ExportError::unreadable(folder, &error))?
            .path();
        if path.is_dir() {
            list(&path, into)?;
        } else {
            into.push(path);
        }
    }
    Ok(())
}

/// Whether a file is a program, by its contents: a Linux game packaged on
/// Windows has no permission bit to copy, and must still start once unpacked.
fn runs(path: &Path) -> bool {
    let mut start = [0; 4];
    std::fs::File::open(path)
        .and_then(|mut file| std::io::Read::read_exact(&mut file, &mut start))
        .is_ok_and(|()| start == *b"\x7fELF")
}
