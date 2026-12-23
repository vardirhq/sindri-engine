//! The Export window: the open project as a game to hand out.
//!
//! What `sindri project export` does, with somewhere to choose and somewhere
//! to look. It works on another thread, because a big game takes a while to
//! zip, and it exports the files on disk, so unsaved work is saved first.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::egui::{self, Align, Layout, RichText};
use sindri_export::{
    DesktopTarget, Instead, PackageTarget, Packaged, find_player, package, package_beside,
};

use crate::ui::theme::{color, text};
use crate::ui::widgets::button::{self, Intent, Segmented};
use crate::ui::widgets::dialog;

use super::EditorApp;
use super::welcome::open_with_system;

pub(crate) struct ExportWindow {
    project: PathBuf,
    target: PackageTarget,
    out: PathBuf,
    /// The player for `target`, or why there is none.
    player: Result<PathBuf, String>,
    working: Option<Receiver<Result<Packaged, String>>>,
    finished: Option<Result<Packaged, String>>,
}

/// What was asked of the window this frame.
enum Asked {
    Close,
    Export,
    ChooseFolder,
    ChoosePlayer,
    Show(PathBuf),
}

impl ExportWindow {
    fn new(project: &Path) -> Result<Self, String> {
        // This computer's own kind first: the one that can be tried at once.
        let target = PackageTarget::Desktop(if cfg!(target_os = "windows") {
            DesktopTarget::Windows
        } else {
            DesktopTarget::Linux
        });
        Ok(Self {
            project: project.to_path_buf(),
            target,
            out: package_beside(project)?,
            player: find_player(target, None),
            working: None,
            finished: None,
        })
    }

    fn start(&mut self, context: &egui::Context) {
        let Ok(player) = self.player.clone() else {
            return;
        };
        let (sender, answer) = channel();
        let (project, target, out) = (self.project.clone(), self.target, self.out.clone());
        let context = context.clone();
        std::thread::spawn(move || {
            let _ = sender.send(package(
                &project,
                target,
                &out,
                Instead {
                    player: Some(&player),
                    key: None,
                },
            ));
            context.request_repaint();
        });
        self.finished = None;
        self.working = Some(answer);
    }

    /// The finished export, the one time it is heard of.
    fn take(&mut self) -> Option<&Result<Packaged, String>> {
        let done = match self.working.as_ref()?.try_recv() {
            Ok(done) => done,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("the export stopped part-way".to_owned()),
        };
        self.working = None;
        self.finished = Some(done);
        self.finished.as_ref()
    }

    fn contents(&mut self, ui: &mut egui::Ui, unsaved: bool) -> Option<Asked> {
        let mut asked = None;
        let working = self.working.is_some();
        ui.add_enabled_ui(!working, |ui| {
            let mut target = self.target;
            if Segmented::new(&mut target)
                .option(
                    PackageTarget::Desktop(DesktopTarget::Windows),
                    "Windows",
                    "A folder with an .exe",
                )
                .option(
                    PackageTarget::Desktop(DesktopTarget::Linux),
                    "Linux",
                    "A folder with a program",
                )
                .option(PackageTarget::Web, "Web", "A page, ready for itch.io")
                .option(PackageTarget::Android, "Android", "An .apk to install")
                .show(ui)
            {
                self.target = target;
                self.player = find_player(target, None);
                self.finished = None;
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if button::labelled(ui, "Folder…", Intent::Quiet, "Where the export goes").clicked()
                {
                    asked = Some(Asked::ChooseFolder);
                }
                said(ui, &self.out.display().to_string(), color::TEXT_MUTED);
            });
        });
        ui.add_space(6.0);
        match (&self.player, &self.finished) {
            (Err(missing), _) => {
                said(ui, missing, color::DANGER_TEXT);
                ui.add_space(6.0);
                if button::labelled(ui, "Choose player…", Intent::Quiet, "Use one built here")
                    .clicked()
                {
                    asked = Some(Asked::ChoosePlayer);
                }
            }
            (Ok(_), Some(Err(problem))) => said(ui, problem, color::DANGER_TEXT),
            (Ok(_), Some(Ok(made))) => say_made(ui, made),
            (Ok(_), None) => said(
                ui,
                if self.target == PackageTarget::Android {
                    "Its ID, version and which way up it is come from [android] in sindri.toml, \
                     the icon from [desktop]."
                } else {
                    "The icon and the window's size come from [desktop] in sindri.toml."
                },
                color::TEXT_FAINT,
            ),
        }
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if button::labelled(ui, "Close", Intent::Quiet, "Leave the export").clicked() {
                asked = Some(Asked::Close);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if working {
                    ui.spinner();
                    said(ui, "Exporting…", color::TEXT_MUTED);
                    return;
                }
                let label = if unsaved { "Save and export" } else { "Export" };
                ui.add_enabled_ui(self.player.is_ok(), |ui| {
                    if button::labelled(ui, label, Intent::Primary, "Make the file to hand out")
                        .clicked()
                    {
                        asked = Some(Asked::Export);
                    }
                });
                if let Some(Ok(made)) = &self.finished
                    && button::labelled(ui, "Show folder", Intent::Quiet, "Open it").clicked()
                {
                    let folder = made.archive.parent().unwrap_or(&made.folder);
                    asked = Some(Asked::Show(folder.to_path_buf()));
                }
            });
        });
        asked
    }
}

/// What an export made, and what of it to keep.
fn say_made(ui: &mut egui::Ui, made: &Packaged) {
    #[allow(clippy::cast_precision_loss)]
    let size = made.archive_bytes as f64 / 1_000_000.0;
    let file = made.archive.file_name().unwrap_or_default();
    said(
        ui,
        &format!("Made {} ({size:.1} MB)", file.to_string_lossy()),
        color::SUCCESS,
    );
    if let Some(key) = &made.new_key {
        said(
            ui,
            &format!(
                "Keep a copy of {}. It signs your apps, and a phone takes an \
                 update only if the same key signed it.",
                key.display()
            ),
            color::TEXT_MUTED,
        );
    }
}

fn said(ui: &mut egui::Ui, words: &str, tint: egui::Color32) {
    ui.add(egui::Label::new(RichText::new(words).size(text::BODY).color(tint)).wrap());
}

impl EditorApp {
    /// Whether there is a project to export, and nothing playing: a run's
    /// world cannot be saved, and the export would be of something else.
    pub(super) fn can_export(&self) -> bool {
        self.open_project_root.is_some() && self.authoring_enabled()
    }

    pub(super) fn open_export(&mut self) {
        if !self.can_export() {
            return;
        }
        let Some(root) = &self.open_project_root else {
            return;
        };
        match ExportWindow::new(root) {
            Ok(window) => self.exporting = Some(window),
            Err(error) => self.console.error(error),
        }
    }

    /// Draws the Export window, and reports whether it is open.
    pub(super) fn export_window(&mut self, context: &egui::Context) -> bool {
        let unsaved = self.unsaved() && self.file.path().is_some();
        let Some(window) = &mut self.exporting else {
            return false;
        };
        match window.take() {
            Some(Ok(made)) => self
                .console
                .info(format!("Exported {}", made.archive.display())),
            Some(Err(error)) => self.console.error(format!("Could not export: {error}")),
            None => {}
        }
        let asked = dialog::form(context, "sindri-export", "Export game", |ui| {
            window.contents(ui, unsaved)
        });
        match asked {
            None => {}
            Some(Asked::Close) => self.exporting = None,
            Some(Asked::Show(folder)) => {
                if let Err(error) = open_with_system(&folder.display().to_string()) {
                    self.console.error(error);
                }
            }
            Some(Asked::ChooseFolder) => {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    window.out = folder;
                }
            }
            Some(Asked::ChoosePlayer) => {
                let dialog = rfd::FileDialog::new();
                let chosen = match window.target {
                    PackageTarget::Web | PackageTarget::Android => dialog.pick_folder(),
                    PackageTarget::Desktop(_) => dialog.pick_file(),
                };
                if let Some(chosen) = chosen {
                    window.player = find_player(window.target, Some(&chosen));
                }
            }
            Some(Asked::Export) => {
                if unsaved {
                    self.save();
                }
                // A save that failed has said so, and the export would be of
                // the scene as it was.
                if !(unsaved && self.unsaved())
                    && let Some(window) = &mut self.exporting
                {
                    window.start(context);
                }
            }
        }
        self.exporting.is_some()
    }
}
