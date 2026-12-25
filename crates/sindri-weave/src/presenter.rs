//! The live presentation a running game draws and hit-tests each frame.

use std::collections::{BTreeMap, BTreeSet};

use sindri_core::{EntityId, World};
use weave::{States, Stylesheet, Viewport};

use crate::base::Bases;
use crate::tree::component_states;
use crate::{ApplyError, Declared, MAX_HIERARCHY_DEPTH, Pass, Transitions, UiStates, Undo, apply};

/// The live presentation of a running game.
///
/// Two layers, as a browser has them. The stylesheet's rules are
/// [settled](Self::settle) into the world when the game starts and whenever
/// the screen changes shape: that is the world the scripts read, and a script
/// that then writes a value keeps it, as an inline style beats a stylesheet.
/// Entities spawned later are settled once when they first appear, and an
/// element whose own data changes what its rules match (a script disabling a
/// button, checking a toggle, giving it a class) is settled again with
/// everything inside it, so `:disabled`, `:checked` and classes follow the
/// game as `:hover` follows the pointer, and an animation a class starts
/// plays.
/// Each frame,
/// only what the pointer's states and running transitions change is
/// [laid over](Self::present_over) that, for the draw and the hit-test, and
/// taken off again. A frame with nothing hovered, nothing easing and no world
/// topology change does no stylesheet work.
#[derive(Clone, Debug, Default)]
pub struct Presenter {
    transitions: Transitions,
    /// What each stylesheet settled each element with.
    settled: Vec<Declared>,
    /// Entity handles present at the last settlement/topology check. A new
    /// handle means a runtime spawn that has never received its base style.
    known: BTreeSet<EntityId>,
    /// What each element's own data matched with at the last settlement: the
    /// states it put it in (disabled, checked, open) and its classes. Only
    /// elements with either are kept.
    data_states: BTreeMap<EntityId, (States, Vec<String>)>,
    /// What each element was before its rules were settled into it, for when
    /// one of them stops matching.
    bases: Bases,
    /// Whether the last frame had nothing to lay over, so this one, if it has
    /// nothing either, can be skipped.
    idle: bool,
}

impl Presenter {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Moves transitions on by `seconds`.
    pub fn advance(&mut self, seconds: f32) {
        self.transitions.advance(seconds);
    }

    /// Whether a transition is still running.
    #[must_use]
    pub fn animating(&self) -> bool {
        self.transitions.animating()
    }

    /// Presents `authored` through each stylesheet in order into a copy, for
    /// this viewport and these pointer states, with transitions.
    ///
    /// For a tool that shows a world it does not run. A running game settles
    /// its world and lays states over it instead.
    pub fn present(
        &mut self,
        authored: &World,
        stylesheets: &[Stylesheet],
        viewport: Viewport,
        states: &UiStates,
    ) -> Result<World, ApplyError> {
        let mut world = authored.clone();
        for (sheet, stylesheet) in stylesheets.iter().enumerate() {
            let pass = Pass {
                transitions: Some((&mut self.transitions, sheet)),
                ..Pass::default()
            };
            apply(&mut world, stylesheet, viewport, states, pass)?;
        }
        Ok(world)
    }

    /// Presents `world` through each stylesheet in order in place, for this
    /// viewport and these pointer states, and returns what takes it off
    /// again.
    ///
    /// For a tool showing a world it edits rather than runs: [`Self::present`]
    /// without the copy, which for a world holding a level of tiles is the
    /// level copied every frame. The caller draws, then undoes before anything
    /// else reads the world. On an error the world is put back first.
    pub fn present_in_place(
        &mut self,
        world: &mut World,
        stylesheets: &[Stylesheet],
        viewport: Viewport,
        states: &UiStates,
    ) -> Result<Undo, ApplyError> {
        let mut undo = Undo::default();
        for (sheet, stylesheet) in stylesheets.iter().enumerate() {
            let pass = Pass {
                transitions: Some((&mut self.transitions, sheet)),
                undo: Some(&mut undo),
                ..Pass::default()
            };
            if let Err(error) = apply(world, stylesheet, viewport, states, pass) {
                undo.undo(world);
                return Err(error);
            }
        }
        Ok(undo)
    }

    /// Styles `world` with the stylesheets' rules, no pointer states, for
    /// this viewport: the world the game runs on, until the screen changes.
    pub fn settle(
        &mut self,
        world: &mut World,
        stylesheets: &[Stylesheet],
        viewport: Viewport,
    ) -> Result<(), ApplyError> {
        let current = world.entities().map(|(entity, _)| entity).collect();
        self.bases.retain(&current);
        let own = self.bases.take_off(world, &current, None);
        self.settled = vec![Declared::new(); stylesheets.len()];
        for ((sheet, stylesheet), settled) in stylesheets.iter().enumerate().zip(&mut self.settled)
        {
            // Through the transitions, so the first hover eases from here.
            let pass = Pass {
                transitions: Some((&mut self.transitions, sheet)),
                record: Some(settled),
                ..Pass::default()
            };
            apply(world, stylesheet, viewport, &UiStates::new(), pass)?;
        }
        self.bases.settled(world, own);
        self.known = current;
        self.data_states = data_states(world);
        self.idle = true;
        Ok(())
    }

    /// Gives newly spawned entities their base stylesheet values without
    /// touching entities scripts may have changed since the initial settle,
    /// and settles again an element whose own state changed, with everything
    /// inside it: its rules may differ now, and so may its descendants'.
    ///
    /// The world is styled where it stands and every entity that was there
    /// before is put back, so only the new ones keep their styling: an
    /// existing entity keeps script-written values, as an inline style would.
    /// One settled again first loses what its rules had written, so a value
    /// only a class gave it goes when the class does.
    /// Styling a copy instead cost a copy of the world on every frame that
    /// spawned anything. An invalid declaration puts everything back.
    fn settle_spawned(
        &mut self,
        world: &mut World,
        stylesheets: &[Stylesheet],
        viewport: Viewport,
    ) -> Result<(), ApplyError> {
        let current: BTreeSet<_> = world.entities().map(|(entity, _)| entity).collect();
        let states = data_states(world);
        if current == self.known && states == self.data_states {
            return Ok(());
        }

        for settled in &mut self.settled {
            settled.retain(|entity, _| current.contains(entity));
        }
        self.bases.retain(&current);
        let mut spawned: BTreeSet<_> = current.difference(&self.known).copied().collect();
        let changed: BTreeSet<EntityId> = current
            .intersection(&self.known)
            .filter(|entity| self.data_states.get(entity) != states.get(entity))
            .copied()
            .collect();
        if !changed.is_empty() {
            spawned.extend(
                current
                    .iter()
                    .copied()
                    .filter(|entity| within(world, *entity, &changed)),
            );
        }
        self.data_states = states;
        if spawned.is_empty() {
            self.known = current;
            return Ok(());
        }
        // What it settles may start an animation or a transition, which the
        // next overlay plays even with nothing under the pointer.
        self.idle = false;

        let mut undo = Undo::default();
        let own = self.bases.take_off(world, &spawned, Some(&mut undo));
        let mut recorded = vec![Declared::new(); stylesheets.len()];
        for (stylesheet, declarations) in stylesheets.iter().zip(&mut recorded) {
            let pass = Pass {
                record: Some(declarations),
                undo: Some(&mut undo),
                ..Pass::default()
            };
            if let Err(error) = apply(world, stylesheet, viewport, &UiStates::new(), pass) {
                undo.undo(world);
                return Err(error);
            }
        }
        undo.undo_except(world, &spawned);
        self.bases.settled(world, own);

        for (settled, declarations) in self.settled.iter_mut().zip(recorded) {
            for entity in &spawned {
                if let Some(values) = declarations.get(entity) {
                    settled.insert(*entity, values.clone());
                }
            }
        }
        self.known = current;
        Ok(())
    }

    /// Lays what `states` and running transitions change over a
    /// [settled](Self::settle) `world`, in place, and returns what takes it
    /// off again. The caller draws or hit-tests, then undoes it before
    /// anything else reads the world. On an error the world is put back
    /// before the error is returned.
    pub fn present_over(
        &mut self,
        world: &mut World,
        stylesheets: &[Stylesheet],
        viewport: Viewport,
        states: &UiStates,
    ) -> Result<Undo, ApplyError> {
        self.settle_spawned(world, stylesheets, viewport)?;
        let mut undo = Undo::default();
        // An animation on an element that is switched off is not drawn, and
        // an endless one there would restyle the whole screen every frame.
        let easing = self
            .transitions
            .animating_on(|entity| world.is_active(entity));
        if states.is_empty() && self.idle && !easing {
            return Ok(undo);
        }
        for (sheet, stylesheet) in stylesheets.iter().enumerate() {
            let pass = Pass {
                transitions: Some((&mut self.transitions, sheet)),
                undo: Some(&mut undo),
                over: self.settled.get(sheet),
                ..Pass::default()
            };
            if let Err(error) = apply(world, stylesheet, viewport, states, pass) {
                undo.undo(world);
                return Err(error);
            }
        }
        // One pass with no states after the pointer leaves, so what it
        // changed starts easing back; then nothing until it returns.
        self.idle = states.is_empty();
        Ok(undo)
    }
}

/// Every element in a state its own data puts it in, or with classes, and
/// what they are.
fn data_states(world: &World) -> BTreeMap<EntityId, (States, Vec<String>)> {
    world
        .entities()
        .map(|(entity, data)| {
            let classes: Vec<String> = data
                .components
                .get("weave.style")
                .and_then(|style| style.get("classes"))
                .and_then(serde_json::Value::as_array)
                .map(|classes| {
                    classes
                        .iter()
                        .filter_map(|class| class.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            (entity, (component_states(data), classes))
        })
        .filter(|(_, (states, classes))| *states != States::NONE || !classes.is_empty())
        .collect()
}

/// Whether `entity` is one of `roots` or inside one.
fn within(world: &World, entity: EntityId, roots: &BTreeSet<EntityId>) -> bool {
    let mut at = Some(entity);
    for _ in 0..MAX_HIERARCHY_DEPTH {
        let Some(here) = at else {
            return false;
        };
        if roots.contains(&here) {
            return true;
        }
        at = world.get(here).and_then(|data| data.parent);
    }
    false
}

/// The states the pointer puts elements in: the element under it hovered,
/// the one held down active, and, as in CSS, every element containing either
/// in the same state, so `.card:hover` holds while the pointer is over the
/// card's button.
#[must_use]
pub fn pointer_states(
    world: &World,
    hovered: Option<EntityId>,
    active: Option<EntityId>,
) -> UiStates {
    let mut states = UiStates::new();
    for (start, state) in [(hovered, States::HOVER), (active, States::ACTIVE)] {
        let mut current = start;
        for _ in 0..MAX_HIERARCHY_DEPTH {
            let Some(entity) = current else {
                break;
            };
            let entry = states.entry(entity).or_insert(States::NONE);
            *entry = entry.with(state);
            current = world.get(entity).and_then(|data| data.parent);
        }
    }
    states
}

/// `states` with the element holding keyboard focus in `:focus`.
///
/// Only that element, as in CSS: focus is where keys go, and a container is
/// not where they go because something inside it is. The host owns focus, so
/// it comes from the host and not from a flag a script could leave behind.
#[must_use]
pub fn with_focus(mut states: UiStates, focused: Option<EntityId>) -> UiStates {
    if let Some(entity) = focused {
        let entry = states.entry(entity).or_insert(States::NONE);
        *entry = entry.with(States::FOCUS);
    }
    states
}
