//! The scene hierarchy panel.

pub(super) mod row;
pub(super) mod rows;

use std::collections::BTreeSet;

use eframe::egui;
use sindri_core::EntityId;

use self::row::{RowLook, entity_name, entity_row, hierarchy_drop_target};
use self::rows::{hierarchy_group, hierarchy_preference_key, visible_hierarchy_rows};
use crate::ordering;
use crate::selection::Pick;
use crate::space::EntitySpace;
use crate::ui::icons;
use crate::ui::theme::color;
use crate::ui::theme::metric::ROW_HEIGHT;
use crate::ui::widgets::{
    button::{self, Intent},
    menu, panel,
};

use super::EditorApp;
use super::editing::CreateGameObject;
use super::runtime::PLAYING_TIP;

impl EditorApp {
    /// The hierarchy's contents, with the dock drawing everything around them.
    pub(super) fn hierarchy_body(&mut self, ui: &mut egui::Ui) {
        panel::body(ui, |ui| {
            panel::search(ui, &mut self.search, "Filter entities");
        });
        self.hierarchy_contents(ui);
    }

    /// The two things the hierarchy can do to a scene, drawn in its tab strip.
    pub(super) fn hierarchy_actions(&mut self, ui: &mut egui::Ui) {
        let (create, deleted) = self.hierarchy_header(ui);
        if let Some(create) = create {
            self.create_game_object(create);
        }
        if deleted {
            self.delete_selection();
        }
    }

    /// The two things the hierarchy can do to a scene.
    ///
    /// Drawn into the far end of the tab strip that names the panel, rather
    /// than onto a header of its own: a create menu and a delete button are one
    /// row's worth of controls, and a second strip under the title spent eight
    /// vertical pixels saying what the tab beside it had already said.
    fn hierarchy_header(&self, ui: &mut egui::Ui) -> (Option<CreateGameObject>, bool) {
        let mut create = None;
        let mut deleted = false;
        // Spawning and despawning while a scene plays land in the run, and
        // Stop offers them back to keep or discard.
        let authoring = self.world_editable();
        let has_camera = self.has_camera();
        ui.add_enabled_ui(authoring, |ui| {
            // Offered only with something selected, because "delete" with
            // nothing chosen has no answer and a disabled button is a
            // question nobody asked.
            if !self.selection.is_empty()
                && button::row_icon(
                    ui,
                    icons::REMOVE,
                    Intent::Danger,
                    if self.selection.len() == 1 {
                        "Delete the selected entity"
                    } else {
                        "Delete the selected entities"
                    },
                )
                .clicked()
            {
                deleted = true;
            }
            ui.menu_button(
                icons::ADD
                    .outlined()
                    .rich_text()
                    .size(15.0)
                    .color(color::TEXT_MUTED),
                |ui| {
                    ui.set_min_width(200.0);
                    // Which space a new object is in is a choice made here
                    // rather than a component hunted for afterwards,
                    // because it is the first thing an author knows about
                    // the thing they are making.
                    if ui.button("Create Empty").clicked() {
                        create = Some(CreateGameObject::Empty { parent: None });
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            !self.selection.is_empty(),
                            egui::Button::new("Create Child").shortcut_text("under selection"),
                        )
                        .clicked()
                    {
                        create = self
                            .selection
                            .primary()
                            .map(|parent| CreateGameObject::Empty {
                                parent: Some(parent),
                            });
                        ui.close();
                    }
                    ui.separator();
                    create = create.or(create_choices(ui, has_camera));
                },
            )
            .response
            .on_hover_text(if authoring {
                "Create GameObject"
            } else {
                PLAYING_TIP
            });
        });
        (create, deleted)
    }

    /// Which entities the hierarchy is currently folded closed.
    fn collapsed_entities(&self) -> BTreeSet<EntityId> {
        self.world
            .entities()
            .filter_map(|(entity, _)| {
                hierarchy_preference_key(self.file.path(), &self.world, entity)
                    .filter(|key| self.preferences.collapsed_hierarchy.contains(key))
                    .map(|_| entity)
            })
            .collect()
    }

    /// Everything one row needs to know about itself that is not in the world.
    ///
    /// Gathered here rather than inline, because the listing is a loop and a
    /// dozen lines of look inside it hides the loop.
    fn row_look(
        &self,
        entity: EntityId,
        depth: usize,
        collapsed: bool,
        authoring: bool,
    ) -> RowLook {
        RowLook {
            depth,
            selected: self.selection.contains(entity),
            switched_off: !self.world.is_active(entity),
            selected_count: self.selection.len(),
            can_move: {
                let beside = self.listed_beside(entity);
                (
                    ordering::can_move(&self.world, entity, -1, &beside),
                    ordering::can_move(&self.world, entity, 1, &beside),
                )
            },
            collapsed,
            authoring,
            can_paste: self.can_paste(),
            nested: self
                .world
                .get(entity)
                .is_some_and(|data| data.parent.is_some()),
        }
    }

    fn hierarchy_contents(&mut self, ui: &mut egui::Ui) {
        let mut reparenting = None;
        let mut asked: Option<RowAction> = None;
        let authoring = self.world_editable();
        let has_camera = self.has_camera();
        egui::ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show_viewport(ui, |ui, shown| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let mut sight = InSight::new(ui, shown);
                ui.add_space(2.0);
                let needle = self.search.trim().to_lowercase();
                let collapsed = self.collapsed_entities();
                let mut clicked: Option<(Option<EntityId>, Pick)> = None;
                let mut toggled = None;
                // The rows in the order they are drawn, which is the order a
                // Shift-click's range runs along.
                let mut listed: Vec<EntityId> = Vec::new();
                // Two groups, because a scene holds two kinds of thing: what is
                // in the world and what is drawn on top of it. Which group an
                // entity is listed under is read from what it carries, so a
                // drop on either header means the same thing — move to the top
                // level — and the entity lands where its components say.
                for (space, label, icon) in [
                    (EntitySpace::World, "World", icons::WORLD),
                    (EntitySpace::Ui, "UI", icons::UI_ELEMENT),
                ] {
                    sight.catch_up(ui);
                    ui.add_space(if space == EntitySpace::Ui { 8.0 } else { 0.0 });
                    let root = hierarchy_group(ui, label, icon);
                    if let Some(entity) = hierarchy_drop_target(ui, &root, &self.world, None) {
                        reparenting = Some((entity, None));
                    }
                    for (entity, depth) in
                        visible_hierarchy_rows(&self.world, &collapsed, &needle, space)
                    {
                        if self.world.get(entity).is_none() {
                            continue;
                        }
                        listed.push(entity);
                        let renaming = self.renaming == Some(entity);
                        if !sight.row(ui, renaming) {
                            continue;
                        }
                        let folded = collapsed.contains(&entity) && needle.is_empty();
                        let look = self.row_look(entity, depth, folded, authoring);
                        let report = entity_row(
                            ui,
                            &self.world,
                            entity,
                            &look,
                            renaming.then_some(&mut self.rename_draft),
                        );
                        asked = report.asked.or(asked);
                        reparenting = report.reparent.or(reparenting);
                        if report.toggled {
                            toggled = Some(entity);
                        }
                        if let Some(how) = report.clicked {
                            clicked = Some((Some(entity), how));
                        }
                    }
                }
                sight.catch_up(ui);
                if listed.is_empty() {
                    ui.add_space(6.0);
                    panel::note(
                        ui,
                        if needle.is_empty() {
                            "This scene has no entities yet. Use + to create one."
                        } else {
                            "No entity here matches that filter."
                        },
                    );
                }
                if let Some(entity) = toggled
                    && let Some(key) =
                        hierarchy_preference_key(self.file.path(), &self.world, entity)
                    && !self.preferences.collapsed_hierarchy.remove(&key)
                {
                    self.preferences.collapsed_hierarchy.insert(key);
                }
                // Clicking past the last row clears the selection. Without
                // somewhere to click that means "nothing", a selection made by
                // accident can only be replaced.
                let space = end_space(ui);
                if space.clicked() {
                    clicked = Some((None, Pick::Only));
                }
                // And right-clicking there is where something new is made:
                // the + in the tab strip, offered where the pointer already is.
                if let Some(chosen) = space_menu(&space, authoring, self.can_paste(), has_camera) {
                    asked = Some(chosen);
                }
                if let Some((entity, how)) = clicked {
                    self.pick(entity, how, &listed);
                }
            });
        if let Some(action) = asked {
            self.act_on_row(action);
        }
        if let Some((entity, parent)) = reparenting {
            self.reparent_dragged(entity, parent);
            if !self.selection.contains(entity) {
                self.select(Some(entity));
            }
            if let Some(parent) = parent
                && let Some(key) = hierarchy_preference_key(self.file.path(), &self.world, parent)
            {
                self.preferences.collapsed_hierarchy.remove(&key);
            }
        }
    }
}

/// What a row's menu, its keys, or a double click asked for.
///
/// Gathered as a value and acted on after the listing has finished drawing,
/// because every one of them borrows the world the rows are being read from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum RowAction {
    BeginRename(EntityId),
    CommitRename,
    CancelRename,
    Duplicate(EntityId),
    DuplicateSelection,
    /// Write this entity and what is under it as a prefab, and place that.
    MakePrefab(EntityId),
    /// The same for everything selected, a prefab each.
    MakePrefabsOfSelection,
    CreateChild(EntityId),
    Delete(EntityId),
    DeleteSelection,
    Focus(EntityId),
    FocusSelection,
    /// Switch this entity on or off.
    Switch(EntityId, bool),
    /// Switch everything selected on or off.
    SwitchSelection(bool),
    /// Move this entity that many places among its siblings.
    MoveBy(EntityId, isize),
    Copy(EntityId),
    CopySelection,
    /// Paste what was copied under this entity.
    PasteInto(EntityId),
    /// Paste what was copied at the top level.
    Paste,
    /// Move this entity out from under its parent.
    ToTopLevel(EntityId),
    /// Make something new at the top level.
    Create(CreateGameObject),
}

impl EditorApp {
    /// Carries out what a row asked for.
    pub(super) fn act_on_row(&mut self, action: RowAction) {
        match action {
            RowAction::BeginRename(entity) => self.begin_rename(entity),
            RowAction::CommitRename => {
                if let Some(entity) = self.renaming.take() {
                    let draft = std::mem::take(&mut self.rename_draft);
                    self.rename_entity(entity, &draft);
                }
            }
            RowAction::CancelRename => {
                self.renaming = None;
                self.rename_draft.clear();
            }
            RowAction::Duplicate(entity) => self.duplicate_entity(entity),
            RowAction::DuplicateSelection => self.duplicate_selection(),
            RowAction::MakePrefab(entity) => self.make_prefabs(&[entity]),
            RowAction::MakePrefabsOfSelection => {
                let selected = self.selection.clone();
                self.make_prefabs(selected.all());
            }
            RowAction::CreateChild(entity) => self.create_game_object(CreateGameObject::Empty {
                parent: Some(entity),
            }),
            RowAction::Delete(entity) => self.delete_entity(entity),
            RowAction::DeleteSelection => self.delete_selection(),
            RowAction::Focus(entity) => {
                self.select(Some(entity));
                self.focus_selection();
            }
            RowAction::FocusSelection => self.focus_selection(),
            RowAction::Switch(entity, on) => self.switch_entities(&[entity], on),
            RowAction::SwitchSelection(on) => {
                let selected = self.selection.clone();
                self.switch_entities(selected.all(), on);
            }
            RowAction::MoveBy(entity, offset) => self.move_among_siblings(entity, offset),
            RowAction::Copy(entity) => self.copy_entities(&[entity]),
            RowAction::CopySelection => self.copy_selection(),
            RowAction::PasteInto(entity) => self.paste(Some(entity), None),
            RowAction::Paste => self.paste(None, None),
            RowAction::ToTopLevel(entity) => self.reparent(entity, None),
            RowAction::Create(create) => self.create_game_object(create),
        }
    }

    /// Starts renaming one entity, with its current name as the draft.
    pub(super) fn begin_rename(&mut self, entity: EntityId) {
        self.select(Some(entity));
        self.rename_draft = self.world.get(entity).map(entity_name).unwrap_or_default();
        self.renaming = Some(entity);
    }
}

/// Which hierarchy rows are in sight, and the space standing in for those
/// that are not. Only rows in sight are laid out, so the scroll bar still
/// measures them all while a scene of thousands lays out the few shown:
/// laying out every row each frame was most of the panel's cost.
struct InSight {
    /// Where the list's content begins.
    top: f32,
    /// The part of the content in sight.
    shown: egui::Rect,
    /// Space for rows passed over and not yet added.
    unseen: f32,
}

impl InSight {
    fn new(ui: &egui::Ui, shown: egui::Rect) -> Self {
        Self {
            top: ui.min_rect().top(),
            shown,
            unseen: 0.0,
        }
    }

    /// Whether the next row is to be laid out: it is in sight, or `always`.
    /// A row that is not is counted as space instead.
    fn row(&mut self, ui: &mut egui::Ui, always: bool) -> bool {
        let at = ui.cursor().top() - self.top + self.unseen;
        let in_sight = at + ROW_HEIGHT >= self.shown.top() - ROW_HEIGHT
            && at <= self.shown.bottom() + ROW_HEIGHT;
        if !in_sight && !always {
            self.unseen += ROW_HEIGHT;
            return false;
        }
        self.catch_up(ui);
        true
    }

    /// Adds the space for the rows passed over.
    fn catch_up(&mut self, ui: &mut egui::Ui) {
        if self.unseen > 0.0 {
            ui.add_space(self.unseen);
            self.unseen = 0.0;
        }
    }
}

/// The space past the last row: at least two rows of it, so a list longer
/// than the panel still has somewhere past its end to click.
fn end_space(ui: &mut egui::Ui) -> egui::Response {
    let room = ui
        .available_size()
        .max(egui::vec2(ui.available_width(), ROW_HEIGHT * 2.0));
    ui.allocate_response(room, egui::Sense::click())
}

/// The things with something on them that either menu can make.
fn create_choices(ui: &mut egui::Ui, has_camera: bool) -> Option<CreateGameObject> {
    let groups: [&[(&str, CreateGameObject)]; 3] = [
        &[
            ("Create Cube", CreateGameObject::Cube),
            ("Create Sphere", CreateGameObject::Sphere),
            ("Create Plane", CreateGameObject::Plane),
            ("Create Camera", CreateGameObject::Camera),
        ],
        &[
            (
                "Create Directional Light",
                CreateGameObject::DirectionalLight,
            ),
            ("Create Point Light", CreateGameObject::PointLight),
            ("Create Spot Light", CreateGameObject::SpotLight),
            ("Create Light 2D", CreateGameObject::Light2d),
        ],
        &[("Create UI Image", CreateGameObject::UiImage)],
    ];
    let mut chosen = None;
    for group in groups {
        ui.separator();
        for (label, create) in group {
            let taken = has_camera && *create == CreateGameObject::Camera;
            let item = ui
                .add_enabled(!taken, menu::entry(label, ""))
                .on_disabled_hover_text("This scene already has a camera");
            if item.clicked() {
                chosen = Some(*create);
                ui.close();
            }
        }
    }
    chosen
}

/// The menu a right-click opens past the last row: what can be made at the
/// top level, and what was copied.
fn space_menu(
    space: &egui::Response,
    authoring: bool,
    can_paste: bool,
    has_camera: bool,
) -> Option<RowAction> {
    let mut asked = None;
    menu::on_right_click(space, |ui| {
        menu::subject(ui, "This scene");
        ui.add_enabled_ui(authoring, |ui| {
            if menu::item(ui, "Create Empty").clicked() {
                asked = Some(RowAction::Create(CreateGameObject::Empty { parent: None }));
                ui.close();
            }
            asked = asked
                .take()
                .or_else(|| create_choices(ui, has_camera).map(RowAction::Create));
            ui.separator();
            if ui
                .add_enabled(can_paste, menu::entry("Paste", "Ctrl+V"))
                .clicked()
            {
                asked = Some(RowAction::Paste);
                ui.close();
            }
        });
    });
    asked
}
