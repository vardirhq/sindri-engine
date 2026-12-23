//! Making the shared Windows player look like the game it plays.

use editpe::{Image, VersionInfo, VersionStringTable};

use crate::write::ExportError;

/// `IMAGE_SUBSYSTEM_WINDOWS_GUI`: a program Windows opens no console for.
const WINDOWED: u16 = 2;

/// `program` with the game's name and icon in its resources, and without the
/// console window the player opens when it is used as a tool.
pub(crate) fn dress(
    program: &[u8],
    name: &str,
    icon: Option<&[u8]>,
) -> Result<Vec<u8>, ExportError> {
    let failed = |what: &str, error: &dyn std::fmt::Display| {
        ExportError::Project(format!("the Windows player {what}: {error}"))
    };
    let mut image =
        Image::parse(program).map_err(|error| failed("is not a Windows program", &error))?;
    image.set_subsystem(WINDOWED);

    let mut resources = image.resource_directory().cloned().unwrap_or_default();
    if let Some(icon) = icon {
        let icon = image::load_from_memory(icon)
            .map_err(|error| ExportError::Project(format!("[desktop] icon: {error}")))?;
        resources
            .set_main_icon(&icon)
            .map_err(|error| failed("would not take the icon", &error))?;
    }
    let mut strings = VersionStringTable {
        // US English, Unicode: what Windows looks for first.
        key: "040904B0".to_owned(),
        ..VersionStringTable::default()
    };
    for field in ["ProductName", "FileDescription"] {
        strings.strings.insert(field.to_owned(), name.to_owned());
    }
    resources
        .set_version_info(&VersionInfo {
            strings: vec![strings],
            ..VersionInfo::default()
        })
        .map_err(|error| failed("would not take the name", &error))?;
    image
        .set_resource_directory(resources)
        .map_err(|error| failed("could not be rewritten", &error))?;
    Ok(image.data().to_vec())
}
