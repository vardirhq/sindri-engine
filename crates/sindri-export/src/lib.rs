//! Turning a project into a directory a static host can serve.
//!
//! The browser host proved the runtime path; this is what a project needs to
//! get there without anyone hand-writing a list of its assets. Everything the
//! export produces is derived from the scene: what it references is what ships,
//! and what it does not reference is not carried.
//!
//! The layout is what makes caching safe:
//!
//! ```text
//! index.html                 the page, rewritten for the host's base path
//! fonts/                     the loading screen's two typefaces
//! pkg/                       the WebAssembly host, as wasm-pack built it
//! assets/sindri.manifest     small, and never cached
//! assets/<content hash>/     every asset, and cacheable for ever
//! ```
//!
//! The manifest is the one file a browser must re-fetch, and it names the
//! directory the rest live in. Change any asset and that directory's name
//! changes, so a returning player gets the new build without a stale byte and
//! without anyone remembering to bump a version.

#[cfg(not(target_arch = "wasm32"))]
mod android;
#[cfg(not(target_arch = "wasm32"))]
mod archive;
#[cfg(not(target_arch = "wasm32"))]
mod desktop;
mod gather;
mod loading;
mod models;
#[cfg(not(target_arch = "wasm32"))]
mod package;
mod page;
mod prefabs;
mod profiles;
mod shaders;
mod splash;
#[cfg(not(target_arch = "wasm32"))]
mod windows;
mod write;

#[cfg(not(target_arch = "wasm32"))]
pub use android::WrittenAndroid;
#[cfg(not(target_arch = "wasm32"))]
pub use archive::zip_folder;
#[cfg(not(target_arch = "wasm32"))]
pub use desktop::{DesktopTarget, GAME_DIRECTORY, WrittenDesktop};
pub use gather::{GatheredAsset, ProjectExport};
pub use loading::LoadingScreen;
#[cfg(not(target_arch = "wasm32"))]
pub use package::{
    Instead, PackageTarget, Packaged, android_key_file, find_player, package, package_beside,
};
pub use page::{
    HOST_MODULE, LOADING_FONTS, LOADING_SCRIPT, PAGE_TEMPLATE, Screen, Splash, WEBGL_HOST,
    page_for, page_for_host, page_with_screen, page_with_splash,
};
pub use write::{ExportError, WrittenExport};

/// Where the page and the host go, relative to the export root.
pub const HOST_DIRECTORY: &str = "pkg";
