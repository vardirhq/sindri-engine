//! The command itself, natively.

use crate::help::{HELP, VERSION};
use crate::{check, export, import, install, mcp, new, play, query};

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Human,
    Json,
}

pub fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("sindri: {message}\n\n{HELP}");
            ExitCode::from(2)
        }
    }
}

/// What the command line asked for: the command's words, and its flags.
struct Options {
    words: Vec<String>,
    format: Format,
    scene: Option<String>,
    steps: Vec<String>,
    track: Vec<String>,
    shots: PathBuf,
    out: Option<PathBuf>,
    size: [u32; 2],
    name: Option<String>,
    client: Option<String>,
    scope: Option<String>,
    dry_run: bool,
    component: Option<String>,
    script: Option<String>,
    prefab: Option<String>,
    id: Option<String>,
    asset: Option<String>,
    selector: Option<String>,
    file: Option<String>,
    target: Option<String>,
    player: Option<PathBuf>,
    key: Option<PathBuf>,
}

impl Options {
    fn parse(args: &[String]) -> Result<Self, String> {
        let mut options = Self {
            words: Vec::new(),
            format: Format::Human,
            scene: None,
            steps: Vec::new(),
            track: Vec::new(),
            shots: PathBuf::from("."),
            out: None,
            size: [1280, 720],
            name: None,
            client: None,
            scope: None,
            dry_run: false,
            component: None,
            script: None,
            prefab: None,
            id: None,
            asset: None,
            selector: None,
            file: None,
            target: None,
            player: None,
            key: None,
        };
        let mut rest = args.iter();
        while let Some(arg) = rest.next() {
            let mut value = |flag: &str| {
                rest.next()
                    .cloned()
                    .ok_or_else(|| format!("{flag} wants a value"))
            };
            match arg.as_str() {
                "--format" => {
                    options.format = match value("--format")?.as_str() {
                        "json" => Format::Json,
                        "human" => Format::Human,
                        other => return Err(format!("--format takes human or json, not {other}")),
                    };
                }
                "--scene" => options.scene = Some(value("--scene")?),
                "--steps" => options
                    .steps
                    .extend(value("--steps")?.split_whitespace().map(str::to_owned)),
                "--track" => options.track.push(value("--track")?),
                "--shots" => options.shots = PathBuf::from(value("--shots")?),
                "--out" => options.out = Some(PathBuf::from(value("--out")?)),
                "--size" => options.size = parse_size(&value("--size")?)?,
                "--name" => options.name = Some(value("--name")?),
                "--client" => options.client = Some(value("--client")?),
                "--scope" => options.scope = Some(value("--scope")?),
                "--dry-run" => options.dry_run = true,
                "--component" => options.component = Some(value("--component")?),
                "--script" => options.script = Some(value("--script")?),
                "--prefab" => options.prefab = Some(value("--prefab")?),
                "--id" => options.id = Some(value("--id")?),
                "--asset" => options.asset = Some(value("--asset")?),
                "--selector" => options.selector = Some(value("--selector")?),
                "--target" => options.target = Some(value("--target")?),
                "--player" => options.player = Some(PathBuf::from(value("--player")?)),
                "--key" => options.key = Some(PathBuf::from(value("--key")?)),
                "--file" => options.file = Some(value("--file")?),
                "-h" | "--help" => options.words.insert(0, "help".to_owned()),
                "-V" | "--version" => options.words.insert(0, "version".to_owned()),
                flag if flag.starts_with('-') => return Err(format!("unknown flag {flag}")),
                word => options.words.push(word.to_owned()),
            }
        }
        Ok(options)
    }

    /// Writes a report in the asked-for format, and answers its exit code.
    fn report(
        &self,
        json_form: &impl serde::Serialize,
        human: &str,
        ok: bool,
    ) -> Result<ExitCode, String> {
        match self.format {
            Format::Json => println!("{}", json(json_form)?),
            Format::Human => print!("{human}"),
        }
        Ok(if ok {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        })
    }

    /// `import html`: the page into `--out`, the current folder by default.
    fn import_html(&self, page: &str) -> Result<ExitCode, String> {
        let out = self.out.clone().unwrap_or_else(|| PathBuf::from("."));
        let report = import::import_html(Path::new(page), &out)?;
        self.report(&report, &report.human(), true)
    }

    /// `project export`: a game to hand out. What stops one is the project's
    /// or the player's, so it is said without the usage.
    fn export(&self, project: &Path) -> Result<ExitCode, String> {
        let target = self
            .target
            .as_deref()
            .ok_or("project export needs --target windows, linux, web or android")
            .map(sindri_export::PackageTarget::parse)??;
        let instead = sindri_export::Instead {
            player: self.player.as_deref(),
            key: self.key.as_deref(),
        };
        match export::export(project, target, self.out.as_deref(), instead) {
            Ok(report) => self.report(&report, &report.human(), true),
            Err(message) => {
                eprintln!("sindri: {message}");
                Ok(ExitCode::from(1))
            }
        }
    }

    /// A run of the project, as `play run` and `render capture` ask for it.
    fn play(&self, project: &Path, steps: &[String], shots: &Path) -> Result<ExitCode, String> {
        let report = play::play(&play::Play {
            project,
            scene: self.scene.as_deref(),
            steps,
            track: &self.track,
            shots,
            size: self.size,
        })?;
        self.report(&report, &report.human(), report.ok)
    }
}

/// The project folder a command's target names, which must hold `sindri.toml`.
fn project(target: &[&str]) -> Result<PathBuf, String> {
    let project = match target {
        [] => PathBuf::from("."),
        [path] => PathBuf::from(path),
        _ => return Err("give one project folder".to_owned()),
    };
    if project.join("sindri.toml").is_file() {
        Ok(project)
    } else {
        Err(format!(
            "{} holds no sindri.toml; give the project folder",
            project.display()
        ))
    }
}

/// The questions about a project: `None` when `words` asks something else.
fn query(words: &[&str], options: &Options) -> Option<Result<ExitCode, String>> {
    // The one question that needs no project: the host API.
    if let ["script", "api", name] = words {
        let report = query::script::api(name);
        let found = !report.found.is_empty();
        return Some(options.report(&report, &report.human(), found));
    }
    let (["project", "overview", target @ ..]
    | ["scene", "outline", target @ ..]
    | ["entity", "find" | "show", target @ ..]
    | ["asset", "uses", target @ ..]
    | ["style", "show" | "match" | "unused", target @ ..]
    | ["script", "check", target @ ..]) = words
    else {
        return None;
    };
    // A question that names something not there is answered, not refused:
    // it fails with what was not found, and the usage is not printed at it.
    Some(match answer(&words[..2], target, options) {
        Err(message) if !message.contains(" needs --") => {
            eprintln!("sindri: {message}");
            Ok(ExitCode::from(1))
        }
        answered => answered,
    })
}

/// A question about the project in `target`.
fn answer(question: &[&str], target: &[&str], options: &Options) -> Result<ExitCode, String> {
    let root = project(target)?;
    let read = query::Project::read(&root);
    #[allow(clippy::cast_precision_loss)]
    let viewport = weave::Viewport {
        width: options.size[0] as f32,
        height: options.size[1] as f32,
    };
    match question {
        ["project", "overview"] => {
            let report = query::overview(&read);
            options.report(&report, &report.human(), true)
        }
        ["scene", "outline"] => {
            let report = query::outline(&read, options.scene.as_deref())?;
            options.report(&report, &report.human(), true)
        }
        ["entity", "find"] => {
            let report = query::find(
                &read,
                &query::Filter {
                    component: options.component.as_deref(),
                    name: options.name.as_deref(),
                    script: options.script.as_deref(),
                    prefab: options.prefab.as_deref(),
                    scene: options.scene.as_deref(),
                },
            );
            options.report(&report, &report.human(), true)
        }
        ["entity", "show"] => {
            let id = options.id.as_deref().ok_or("entity show needs --id ID")?;
            let report = query::show(&read, id, options.scene.as_deref())?;
            // The entity is JSON whatever the format: it is what the file says.
            println!("{}", json(&report)?);
            Ok(ExitCode::SUCCESS)
        }
        ["asset", "uses"] => {
            let asset = options
                .asset
                .as_deref()
                .ok_or("asset uses needs --asset FILE")?;
            let report = query::uses(&read, asset);
            options.report(&report, &report.human(), true)
        }
        ["style", "show"] => {
            let id = options.id.as_deref().ok_or("style show needs --id ID")?;
            let sheets = query::style::stylesheets(&root)?;
            let report =
                query::style::show(&read, &sheets, id, options.scene.as_deref(), viewport)?;
            options.report(&report, &report.human(), true)
        }
        ["style", "match"] => {
            let selector = options
                .selector
                .as_deref()
                .ok_or("style match needs --selector SELECTOR")?;
            let report = query::style::matching(&read, selector, viewport)?;
            options.report(&report, &report.human(), true)
        }
        ["style", "unused"] => {
            let sheets = query::style::stylesheets(&root)?;
            let report = query::style::Unused::of(&read, &sheets, viewport);
            options.report(&report, &report.human(), true)
        }
        _ => {
            let file = options
                .file
                .as_deref()
                .ok_or("script check needs --file FILE.decay")?;
            let source = std::fs::read_to_string(file)
                .map_err(|error| format!("{file} does not read: {error}"))?;
            let report = query::script::check(&read, &script_id(&root, file), &source);
            options.report(&report, &report.human(), report.ok)
        }
    }
}

/// A script file's asset ID: its path under the project's assets, or its
/// own name for a draft kept elsewhere.
fn script_id(root: &Path, file: &str) -> String {
    let assets = sindri_runtime::project::assets_root(root);
    let full = std::fs::canonicalize(file).unwrap_or_else(|_| PathBuf::from(file));
    std::fs::canonicalize(&assets)
        .ok()
        .and_then(|assets| full.strip_prefix(assets).ok().map(Path::to_path_buf))
        .map_or_else(
            || {
                Path::new(file).file_name().map_or_else(
                    || file.to_owned(),
                    |name| name.to_string_lossy().into_owned(),
                )
            },
            |relative| relative.to_string_lossy().replace('\\', "/"),
        )
}

fn say(text: &str) -> ExitCode {
    println!("{text}");
    ExitCode::SUCCESS
}

fn run(args: &[String]) -> Result<ExitCode, String> {
    let options = Options::parse(args)?;
    let words: Vec<&str> = options.words.iter().map(String::as_str).collect();
    if let Some(answered) = query(&words, &options) {
        return answered;
    }
    match words.as_slice() {
        [] | ["help", ..] => Ok(say(HELP)),
        ["version", ..] => Ok(say(&format!("sindri {VERSION}"))),
        ["project", "new", rest @ ..] => {
            if rest.len() > 1 {
                return Err("project new takes one folder".to_owned());
            }
            let (root, name) = new::target(rest.first().copied(), options.name.as_deref())?;
            let report = new::new(&root, &name)?;
            options.report(&report, &report.human(), true)
        }
        ["project", "check", target @ ..] => {
            let report = check::check(&project(target)?);
            options.report(&report, &report.human(), report.ok)
        }
        ["project", "export", target @ ..] => options.export(&project(target)?),
        ["capabilities"] => {
            let names: Vec<_> = sindri_capabilities::REFERENCES
                .iter()
                .map(|(name, about)| serde_json::json!({ "name": name, "about": about }))
                .collect();
            let human = sindri_capabilities::REFERENCES.iter().fold(
                String::new(),
                |mut human, (name, about)| {
                    let _ = writeln!(human, "{name:<16}{about}");
                    human
                },
            );
            let listed = serde_json::json!({ "schema_version": 1, "capabilities": names });
            options.report(&listed, &human, true)
        }
        ["capabilities", name] => {
            let reference = sindri_capabilities::reference(name)
                .map_err(|error| error.to_string())?
                .ok_or_else(|| {
                    format!("no capability document {name}; `sindri capabilities` lists them")
                })?;
            // A reference is JSON whatever the format: a schema rendered for
            // a person is no longer a schema. A guide is read as written,
            // unless JSON is asked for.
            // Written rather than printed, so a reader that stops early,
            // such as `head`, ends the command instead of panicking it.
            let text = match reference
                .get("markdown")
                .and_then(serde_json::Value::as_str)
            {
                Some(markdown) if options.format == Format::Human => markdown.to_owned(),
                _ => json(&reference)? + "\n",
            };
            let _ = std::io::Write::write_all(&mut std::io::stdout(), text.as_bytes());
            Ok(ExitCode::SUCCESS)
        }
        ["mcp", "install", target @ ..] => {
            if target.len() > 1 {
                return Err("mcp install takes at most one folder".to_owned());
            }
            let client = options.client.as_deref().unwrap_or("claude");
            let scope = match &options.scope {
                Some(scope) => install::Scope::parse(scope)?,
                None => install::default_scope(client),
            };
            let exe = std::env::current_exe()
                .and_then(std::fs::canonicalize)
                .map_err(|error| format!("could not find this binary: {error}"))?;
            let project = std::fs::canonicalize(target.first().copied().unwrap_or("."))
                .map_err(|error| format!("could not find the folder: {error}"))?;
            let report = install::install(client, scope, &exe, &project, options.dry_run)?;
            options.report(&report, &report.human(), true)
        }
        ["import", "html", page] => options.import_html(page),
        ["mcp"] => {
            mcp::serve();
            Ok(ExitCode::SUCCESS)
        }
        ["play", "run", target @ ..] => {
            options.play(&project(target)?, &options.steps, &options.shots)
        }
        ["render", "capture", target @ ..] => {
            let project = project(target)?;
            let out = options
                .out
                .as_ref()
                .ok_or("render capture needs --out FILE.png")?;
            let name = out
                .file_stem()
                .and_then(|stem| stem.to_str())
                .ok_or("--out names a file")?;
            let mut steps = options.steps.clone();
            steps.push(format!("shot:{name}"));
            let folder = out
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .map_or_else(|| PathBuf::from("."), PathBuf::from);
            options.play(&project, &steps, &folder)
        }
        other => Err(format!("unknown command {}", other.join(" "))),
    }
}

/// `1280x720` as pixels.
fn parse_size(text: &str) -> Result<[u32; 2], String> {
    let (width, height) = text
        .split_once('x')
        .ok_or_else(|| format!("--size takes WIDTHxHEIGHT, not {text}"))?;
    let pixels = |side: &str| {
        side.parse::<u32>()
            .ok()
            .filter(|pixels| (16..=4096).contains(pixels))
            .ok_or_else(|| format!("--size: {side} is not 16 to 4096 pixels"))
    };
    Ok([pixels(width)?, pixels(height)?])
}

fn json(value: &impl serde::Serialize) -> Result<String, String> {
    serde_json::to_string_pretty(value).map_err(|error| error.to_string())
}
