//! The page that loads the host.
//!
//! Generated rather than copied, because the two things that differ between one
//! deployment and the next — what the game is called and where it is served
//! from — are the two things a hand-copied page gets wrong.

use crate::loading::LoadingScreen;

/// The page, with `{{name}}`, `{{base}}` and `{{build}}` still in it.
pub const PAGE_TEMPLATE: &str = include_str!("page.html");

/// The loading screen's animations, inlined into the page where `{{loading}}`
/// stands: one function across six files, opened by the first and closed by
/// the last.
pub const LOADING_SCRIPT: &str = concat!(
    include_str!("loading/runtime.js"),
    include_str!("loading/variation.js"),
    include_str!("loading/concepts.js"),
    include_str!("loading/games.js"),
    include_str!("loading/brand.js"),
    include_str!("loading/play.js"),
);

/// The Sindri loading screen itself: its still markup with the script that
/// animates it, and its styles. Left out of a page whose project has its own.
const SINDRI_SCREEN: &str = include_str!("loading/screen.html");
const SINDRI_SCREEN_STYLE: &str = include_str!("loading/screen.css");
const WORDMARK: &str = include_str!("loading/wordmark.svg");

/// How a brand may come on screen after the Sindri mark hands over to it.
/// `random` picks one of the others each time the page opens, never the one
/// that browser showed last; `fade` is a plain rise.
pub const ENTRANCES: [&str; 7] = [
    "random",
    "fade",
    "forge",
    "blueprint",
    "pixel",
    "arcade",
    "achievement",
];

/// A brand's entrance as `sindri.toml` names it, checked: `random` when it
/// names none, and the reason when it names one that is not.
pub fn entrance(named: Option<&str>) -> Result<String, String> {
    let named = named.unwrap_or("random");
    if ENTRANCES.contains(&named) {
        Ok(named.to_owned())
    } else {
        Err(format!(
            "entrance {named:?} is not one of {}",
            ENTRANCES.join(", ")
        ))
    }
}

/// The typefaces the loading screen draws in, as the paths the page asks for
/// them by and their bytes. Both are OFL-1.1; their licences sit beside them in
/// `fonts/`.
pub const LOADING_FONTS: [(&str, &[u8]); 2] = [
    (
        "fonts/pixelify-sans.woff2",
        include_bytes!("../fonts/pixelify-sans.woff2"),
    ),
    (
        "fonts/jetbrains-mono.woff2",
        include_bytes!("../fonts/jetbrains-mono.woff2"),
    ),
];

/// A project's own brand, shown on the loading screen after the Sindri mark.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Splash {
    /// The image's extension and bytes, written beside the page.
    pub image: Option<(String, Vec<u8>)>,
    pub title: Option<String>,
    pub caption: Option<String>,
    /// `#rrggbb`, already checked.
    pub background: Option<String>,
    /// How long it shows at least.
    pub seconds: f64,
    /// How it comes on screen: one of [`ENTRANCES`].
    pub entrance: String,
}

impl Splash {
    /// The file the image is written as, named by what is in it so a new
    /// image is never answered from a cache holding the old one.
    #[must_use]
    pub fn image_file(&self) -> Option<String> {
        let (extension, bytes) = self.image.as_ref()?;
        let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        });
        Some(format!("splash-{hash:016x}.{extension}"))
    }
}

/// What a page shows while its game loads.
#[derive(Clone, Copy, Debug)]
pub enum Screen<'a> {
    /// The Sindri screen, and the project's brand after it if it has one.
    Sindri(Option<&'a Splash>),
    /// The project's own, from the first moment.
    Own(&'a LoadingScreen),
}

/// The `wasm-pack` module the site's one host is built as.
///
/// Named here rather than spelled at each call, because the page and the writer
/// have to agree on it and a second spelling is a page that imports a module
/// nobody built.
pub const HOST_MODULE: &str = "sindri_player";

/// Where the page looks for the player that draws with WebGL2, which only a
/// browser without WebGPU fetches: beside the usual one, as an address
/// relative to the page's base path.
pub const WEBGL_HOST: &str = "./pkg/webgl/";

/// The page for a project, served from `base_path`.
///
/// `base_path` is normalised to start and end with `/`, because
/// `<base href>` means something different without the trailing one: `/repo`
/// resolves `pkg/x.js` against the site root and 404s, while `/repo/` resolves
/// it inside the project. That is the entire GitHub Pages subpath problem, and
/// it is fixed here rather than in a deployment note nobody reads.
#[must_use]
pub fn page_for(name: &str, base_path: &str) -> String {
    page_for_host(name, base_path, HOST_MODULE, "")
}

/// The same page, naming the JavaScript `wasm-pack` produced.
///
/// The module is named after the host crate, which the export cannot know: it
/// reads a project, and a project does not say which binary will run it. So it
/// is a parameter with a default rather than a guess.
/// `build` identifies what was deployed, and is what makes the host cacheable.
///
/// Empty for a local export, which is served fresh anyway and where a changing
/// id in the output would make two exports of one project differ. In CI it is
/// the commit, which is the only thing that answers "is the thing I am looking
/// at the thing I just merged" -- the question that cost three rounds of
/// debugging a fault that was already fixed, because the assets were
/// content-addressed and fresh while the host beside them came from a cache.
#[must_use]
pub fn page_for_host(name: &str, base_path: &str, host_module: &str, build: &str) -> String {
    page_with_splash(name, base_path, host_module, WEBGL_HOST, build, None)
}

/// The same page, with a project's brand following the Sindri mark on its
/// loading screen, and its WebGL2 player at `webgl_host`.
#[must_use]
pub fn page_with_splash(
    name: &str,
    base_path: &str,
    host_module: &str,
    webgl_host: &str,
    build: &str,
    splash: Option<&Splash>,
) -> String {
    let screen = Screen::Sindri(splash);
    page_with_screen(name, base_path, host_module, webgl_host, build, screen)
}

/// The same page, showing `screen` while the game loads.
#[must_use]
pub fn page_with_screen(
    name: &str,
    base_path: &str,
    host_module: &str,
    webgl_host: &str,
    build: &str,
    screen: Screen<'_>,
) -> String {
    let mut base = base_path.trim().to_owned();
    if base.is_empty() {
        base.push('/');
    }
    // `./` is wherever the page turns out to be, for a host such as itch.io
    // that decides the address after the upload.
    if !base.starts_with(['/', '.']) {
        base.insert(0, '/');
    }
    if !base.ends_with('/') {
        base.push('/');
    }
    let build = escape(build.trim());
    // No id means no query at all, rather than a bare `?v=`: a URL that carries
    // an empty parameter is a second spelling of the same file, and a cache
    // that has one has not got the other.
    let cachebust = if build.is_empty() {
        String::new()
    } else {
        format!("?v={build}")
    };
    let (style, screen) = match screen {
        Screen::Sindri(splash) => (SINDRI_SCREEN_STYLE, sindri_screen(name, splash)),
        Screen::Own(screen) => ("", screen.on_the_page(name)),
    };
    let fill = |part: &str| {
        part.replace("{{screen_style}}", style)
            .replace("{{wordmark}}", WORDMARK.trim_end())
            .replace("{{name}}", &escape(name))
            .replace("{{base}}", &escape(&base))
            .replace("{{host}}", &escape(host_module))
            .replace(
                "{{webgl}}",
                &format!("{}/", escape(webgl_host.trim_end_matches('/'))),
            )
            .replace("{{cachebust}}", &cachebust)
            .replace("{{build}}", &build)
    };
    // Around the screen rather than through it, so nothing a project wrote
    // there can spell one of the page's own placeholders.
    let (before, after) = PAGE_TEMPLATE
        .split_once("{{screen}}")
        .unwrap_or((PAGE_TEMPLATE, ""));
    format!("{}{screen}{}", fill(before), fill(after))
}

/// The Sindri loading screen, with the project's brand to follow it.
fn sindri_screen(name: &str, splash: Option<&Splash>) -> String {
    let (brand, brand_attributes) = splash.map_or_else(
        || (String::new(), String::new()),
        |splash| brand_stage(name, splash),
    );
    // The script first, so nothing a project wrote -- a name, a title -- can
    // spell `{{loading}}` and be replaced by it.
    SINDRI_SCREEN
        .replace("{{loading}}", LOADING_SCRIPT)
        .replace("{{wordmark}}", WORDMARK.trim_end())
        .replace("{{brand}}", &brand)
        .replace("{{brand_attributes}}", &brand_attributes)
        .replace("{{name}}", &escape(name))
}

/// The brand's stage on the loading screen, and the attributes that tell the
/// page about it.
fn brand_stage(name: &str, splash: &Splash) -> (String, String) {
    let mut parts = Vec::new();
    if let Some(file) = splash.image_file() {
        let alt = escape(splash.title.as_deref().unwrap_or(name));
        parts.push(format!(r#"      <img src="{file}" alt="{alt}">"#));
    }
    if let Some(title) = &splash.title {
        parts.push(format!(
            r#"      <div class="brand-title">{}</div>"#,
            escape(title)
        ));
    }
    if let Some(caption) = &splash.caption {
        parts.push(format!(
            r#"      <div class="brand-caption">{}</div>"#,
            escape(caption)
        ));
    }
    let stage = format!(
        "    <div class=\"stage brand\">\n{}\n    </div>",
        parts.join("\n")
    );
    let mut attributes = format!(
        r#" data-brand-seconds="{}" data-brand-entrance="{}""#,
        splash.seconds,
        escape(&splash.entrance)
    );
    if let Some(background) = &splash.background {
        attributes.push_str(&format!(
            r#" style="--brand-background: {}""#,
            escape(background)
        ));
    }
    (stage, attributes)
}

/// Text that cannot close a tag or an attribute.
///
/// A project's name comes from a file someone edited, and a name with a quote
/// in it should be a name rather than a broken page.
pub(crate) fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::page_for;

    use super::page_for_host;

    #[test]
    fn the_host_module_is_named_rather_than_guessed() {
        let page = page_for_host("Game", "/", "my_game", "");
        assert!(page.contains("start(\"./pkg/\")"), "{page}");
        assert!(page.contains("${folder}my_game.js"), "{page}");
        assert!(!page.contains("{{host}}"));
    }

    #[test]
    fn the_name_reaches_the_page() {
        let page = page_for("Orbital Last Stand", "/");
        assert!(page.contains("<title>Orbital Last Stand</title>"), "{page}");
        assert!(!page.contains("{{name}}"));
    }

    /// `<base href="/repo">` resolves `pkg/x.js` against the site root and
    /// 404s. The trailing slash is the whole GitHub Pages subpath problem.
    #[test]
    fn a_subpath_always_ends_in_a_slash() {
        for given in ["/game", "game", "/game/", "game/"] {
            let page = page_for("Game", given);
            assert!(
                page.contains(r#"<base href="/game/">"#),
                "{given} became something else"
            );
        }
    }

    #[test]
    fn no_base_path_is_the_site_root() {
        assert!(page_for("Game", "").contains(r#"<base href="/">"#));
    }

    /// A name with a quote in it should be a name, not a broken page.
    #[test]
    fn a_name_cannot_break_out_of_the_page() {
        let page = page_for(r#"a" onload="steal()"#, "/");
        assert!(!page.contains(r#"onload="steal()"#), "{page}");
        assert!(page.contains("&quot;"));
    }

    /// One copy of the WebGL2 player can serve every game on a site.
    #[test]
    fn the_webgl_player_is_beside_the_usual_one_or_where_the_export_says() {
        let page = page_for("Game", "/");
        assert!(page.contains(r#"start("./pkg/webgl/", missing)"#), "{page}");
        let shared = super::page_with_splash("Game", "/", "sindri_player", "../webgl", "", None);
        assert!(
            shared.contains(r#"start("../webgl/", missing)"#),
            "{shared}"
        );
    }

    /// A player on a browser with nothing to draw with deserves a sentence, not
    /// a blank canvas.
    #[test]
    fn the_page_says_what_is_missing() {
        let page = page_for("Game", "/");
        assert!(
            page.contains("!navigator.gpu") && page.contains("hasWebGL2()"),
            "no missing-graphics capability guard"
        );
        assert!(page.contains("WebGPU"), "no WebGPU message");
        assert!(page.contains("sindri:failed"), "no failure channel");
    }

    /// What a failure says is a browser's or the engine's text, and it is
    /// shown as text: an error message is not the page's to run as markup.
    #[test]
    fn a_failure_is_shown_as_text_not_markup() {
        let page = page_for("Game", "/");
        assert!(page.contains(r#"id="sindri-error""#), "{page}");
        assert!(!page.contains("innerHTML"), "{page}");
    }
}

#[cfg(test)]
mod build_stamp_tests {
    use super::{page_for, page_for_host};

    #[test]
    fn a_build_id_versions_the_host_and_the_wasm_it_loads() {
        // Both, because the query on the module does not reach the file the
        // module fetches: versioning only the JavaScript leaves the actual code
        // cacheable, which is the whole fault this exists to close.
        let page = page_for_host("Orbital", "/sindri-engine/", "sindri_player", "a1b2c3d");
        assert!(
            page.contains("${folder}sindri_player.js?v=a1b2c3d"),
            "{page}"
        );
        assert!(
            page.contains("${folder}sindri_player_bg.wasm?v=a1b2c3d"),
            "{page}"
        );
    }

    #[test]
    fn the_build_is_on_the_page_where_somebody_can_read_it_off_a_phone() {
        let page = page_for_host("Orbital", "/", "sindri_player", "a1b2c3d");
        assert!(page.contains(r#"id="sindri-build">a1b2c3d<"#), "{page}");
    }

    #[test]
    fn no_build_id_leaves_no_query_at_all() {
        // Not a bare `?v=`: that is a second URL for the same file, so a cache
        // holding one has not got the other and the export would be its own
        // cache-miss on every deployment that forgot the flag.
        let page = page_for("Orbital", "/");
        assert!(page.contains("${folder}sindri_player.js`"), "{page}");
        assert!(!page.contains("?v="), "{page}");
    }

    #[test]
    fn the_trace_is_off_unless_the_url_asks_for_it() {
        // A diagnostic that showed itself to players would be a worse fault
        // than the one it was added to find.
        let page = page_for("Orbital", "/");
        assert!(page.contains(r#"has("input-debug")"#), "{page}");
        assert!(
            page.contains("#sindri-input {\n      display: none;"),
            "{page}"
        );
    }

    #[test]
    fn the_sindri_loading_screen_is_on_every_page_until_the_game_is_ready() {
        let page = page_for("Orbital", "/");
        assert!(page.contains(r#"id="sindri-loading""#), "{page}");
        assert!(page.contains(r#"aria-label="Sindri""#), "{page}");
        // It gives way when the host says so, and to a failure.
        assert!(
            page.contains(r#"addEventListener("sindri:ready""#),
            "{page}"
        );
        assert!(page.contains(r##"querySelector("#sindri-loading")?.remove()"##));
        // No brand, and no placeholder left behind for one.
        assert!(!page.contains("stage brand"), "{page}");
        assert!(!page.contains("{{"), "{page}");
    }

    #[test]
    fn a_brand_follows_the_sindri_mark_as_the_project_describes_it() {
        let splash = super::Splash {
            image: Some(("png".to_owned(), vec![1, 2, 3])),
            title: Some("Vardir <Games>".to_owned()),
            caption: Some("presents".to_owned()),
            background: Some("#101820".to_owned()),
            seconds: 2.5,
            entrance: "forge".to_owned(),
        };
        let file = splash.image_file().expect("an image names a file");
        assert!(
            file.starts_with("splash-") && file.ends_with(".png"),
            "{file}"
        );
        let page = super::page_with_splash(
            "Orbital",
            "/",
            "sindri_player",
            super::WEBGL_HOST,
            "",
            Some(&splash),
        );
        assert!(page.contains(r#"<div class="stage brand">"#), "{page}");
        assert!(page.contains(&format!(r#"<img src="{file}" alt="Vardir &lt;Games&gt;">"#)));
        assert!(page.contains("Vardir &lt;Games&gt;</div>"), "{page}");
        assert!(page.contains(r#"data-brand-seconds="2.5""#), "{page}");
        assert!(page.contains("--brand-background: #101820"), "{page}");
        assert!(page.contains(r#"data-brand-entrance="forge""#), "{page}");
        assert!(!page.contains("{{"), "{page}");
    }

    #[test]
    fn the_loading_screen_plays_one_of_every_concept_at_random() {
        let page = page_for("Orbital", "/");
        for concept in [
            "forge",
            "blueprint",
            "pixel",
            "cube",
            "arcade",
            "diorama",
            "boss",
            "loot",
            "puzzle",
            "achievement",
            "levelup",
            "fog",
            "speedrun",
            "torch",
            "d20",
            "rhythm",
            "snake",
            "fishing",
            "roguelike",
            "runner",
        ] {
            assert!(
                page.contains(&format!("  {concept}: ")),
                "{concept} is missing"
            );
        }
        assert!(page.contains("Math.random()"), "{page}");
        // The still mark stays for reduced motion, and for the error page,
        // which borrows its wordmark.
        assert!(page.contains("prefers-reduced-motion"), "{page}");
        assert!(page.contains(r#"class="wordmark""#), "{page}");
        for (path, bytes) in super::LOADING_FONTS {
            assert!(page.contains(&format!(r#"url("{path}")"#)), "{path}");
            assert!(bytes.starts_with(b"wOF2"), "{path} is not woff2");
        }
    }

    #[test]
    fn a_player_who_has_seen_the_screen_through_does_not_wait_for_it() {
        let page = page_for("Orbital", "/");
        // Remembered as the screen gives way, not when it opens, so a visit
        // that never got that far does not count as having seen it.
        let done = page.find(r#"loading.dataset.done = "true""#);
        let kept = page.find("localStorage.setItem(seenKey, seenValue)");
        assert!(done.is_some() && done < kept, "{page}");
        // And it is asked before any of the least times are.
        let skipped = page.find("if (returning) return void reveal();");
        let waited = page.find("if (hasBrand) {\n        if (brandSince === null)");
        assert!(skipped.is_some() && skipped < waited, "{page}");
    }

    #[test]
    fn an_entrance_is_one_the_page_knows() {
        assert_eq!(super::entrance(None).as_deref(), Ok("random"));
        assert_eq!(super::entrance(Some("pixel")).as_deref(), Ok("pixel"));
        let refused = super::entrance(Some("explode")).expect_err("not an entrance");
        assert!(
            refused.contains("\"explode\" is not one of random, fade"),
            "{refused}"
        );
        // Every one the script draws, and nothing it does not.
        for name in super::ENTRANCES.iter().filter(|name| **name != "random") {
            assert!(
                super::LOADING_SCRIPT.contains(&format!("{name}: ")),
                "{name} has no entrance in the script"
            );
        }
    }

    #[test]
    fn the_bar_measures_the_real_wait() {
        let page = page_for("Orbital", "/");
        // The host's code, counted as it downloads, then the project's
        // assets as the host announces them.
        assert!(page.contains("const program = await counted("), "{page}");
        assert!(
            page.contains(r#"addEventListener("sindri:download""#),
            "{page}"
        );
        assert!(
            page.contains(r#"addEventListener("sindri:progress""#),
            "{page}"
        );
    }

    #[test]
    fn a_different_image_is_a_different_file() {
        let image = |bytes: Vec<u8>| super::Splash {
            image: Some(("png".to_owned(), bytes)),
            ..super::Splash::default()
        };
        assert_ne!(image(vec![1]).image_file(), image(vec![2]).image_file());
    }
}
