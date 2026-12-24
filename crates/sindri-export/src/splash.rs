//! A project's own brand for the loading screen, read from `[web.splash]`.

use std::path::Path;

use serde::Deserialize;

use crate::write::ExportError;

/// The project's own brand, shown after the Sindri mark while the game loads.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SplashSection {
    /// An image, relative to the project: a logo or a title card.
    image: Option<String>,
    /// Text under the image, or in its place.
    title: Option<String>,
    /// A smaller line under the title.
    caption: Option<String>,
    /// The page behind it, as `#rrggbb`.
    background: Option<String>,
    /// How long it shows at least, even when the game is ready sooner.
    #[serde(default = "default_splash_seconds")]
    seconds: f64,
    /// How it comes on screen: one of `page::ENTRANCES`.
    entrance: Option<String>,
}

const fn default_splash_seconds() -> f64 {
    1.5
}

/// A splash as the page shows it, with its image read and its settings
/// checked: a color that is not one, or a time that is not a time, is a
/// mistake to report now rather than a page that quietly ignores it.
pub(crate) fn read_splash(
    project: &Path,
    splash: SplashSection,
) -> Result<crate::page::Splash, ExportError> {
    let bad = |what: String| ExportError::Project(format!("[web.splash] {what}"));
    if !(0.0..=10.0).contains(&splash.seconds) {
        return Err(bad(format!(
            "seconds is {}, and a splash shows for 0 to 10 seconds",
            splash.seconds
        )));
    }
    if let Some(background) = &splash.background {
        let digits = background.strip_prefix('#').unwrap_or_default();
        if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(bad(format!(
                "background {background:?} is not a `#rrggbb` color"
            )));
        }
    }
    let image = match &splash.image {
        Some(relative) => {
            let path = project.join(relative);
            let extension = path
                .extension()
                .and_then(|extension| extension.to_str())
                .map(str::to_ascii_lowercase)
                .filter(|extension| {
                    matches!(
                        extension.as_str(),
                        "png" | "jpg" | "jpeg" | "webp" | "svg" | "gif"
                    )
                })
                .ok_or_else(|| {
                    bad(format!(
                        "image {relative:?} is not a png, jpg, webp, svg or gif"
                    ))
                })?;
            let bytes =
                std::fs::read(&path).map_err(|error| ExportError::unreadable(&path, &error))?;
            Some((extension, bytes))
        }
        None => None,
    };
    if image.is_none() && splash.title.is_none() {
        return Err(bad("needs an image, a title, or both".to_owned()));
    }
    let entrance = crate::page::entrance(splash.entrance.as_deref()).map_err(bad)?;
    Ok(crate::page::Splash {
        image,
        title: splash.title,
        caption: splash.caption,
        background: splash.background,
        seconds: splash.seconds,
        entrance,
    })
}
