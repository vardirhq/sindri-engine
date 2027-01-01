//! Who is called what, for `World.find`.
//!
//! Asking every entity its name is a scene's worth of comparisons for each
//! look, and a game's scripts look things up many times a step. So the names
//! are gone through once and kept in order, by a number each name comes to.

use std::cell::RefCell;

use sindri_core::{EntityId, World};

/// The names of one world's entities, gone through when they are first asked
/// for and again when the world has gained or lost one.
///
/// An entity given another name keeps its place in the world, which the list
/// cannot notice, so [`Self::forget`] is called before every pass. No script
/// can rename one in the middle of it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Names(RefCell<Listed>);

#[derive(Clone, Debug, Default)]
struct Listed {
    /// The world's roster when it was made; `None` when it has to be made.
    of: Option<u64>,
    /// What each name comes to and whose it is, sorted by the first and, under
    /// one name, in the world's own order.
    names: Vec<(u64, u32, EntityId)>,
}

impl Names {
    pub(crate) fn forget(&mut self) {
        self.0.get_mut().of = None;
    }

    /// The first entity with this name that takes part in the scene, or else
    /// the first that is switched off.
    pub(super) fn find(&self, world: &World, name: &str) -> Option<EntityId> {
        let mut listed = self.0.borrow_mut();
        if listed.of != Some(world.roster()) {
            listed.list(world);
        }
        let wanted = number(name);
        let from = listed
            .names
            .partition_point(|(number, ..)| *number < wanted);
        let mut fallback = None;
        for (number, _, entity) in &listed.names[from..] {
            if *number != wanted {
                break;
            }
            // Two names may come to the same number.
            if world.get(*entity).and_then(|data| data.name.as_deref()) != Some(name) {
                continue;
            }
            if world.is_active(*entity) {
                return Some(*entity);
            }
            fallback = fallback.or(Some(*entity));
        }
        fallback
    }
}

impl Listed {
    fn list(&mut self, world: &World) {
        self.of = Some(world.roster());
        self.names.clear();
        self.names
            .extend(world.entities().filter_map(|(entity, data)| {
                Some((number(data.name.as_deref()?), entity.index(), entity))
            }));
        self.names
            .sort_unstable_by_key(|(number, index, _)| (*number, *index));
    }
}

/// FNV-1a. It only has to tell most names apart: the names themselves are
/// compared after.
fn number(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |so_far, byte| {
        (so_far ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use sindri_core::EntityData;

    use super::*;

    fn named(name: &str) -> EntityData {
        EntityData {
            name: Some(name.to_owned()),
            ..EntityData::default()
        }
    }

    #[test]
    fn the_first_that_is_switched_on_is_found() {
        let mut world = World::default();
        let off = world.spawn(named("lamp"));
        world.spawn(named("post"));
        let on = world.spawn(named("lamp"));
        world.spawn(named("lamp"));
        world.get_mut(off).unwrap().disabled = true;
        let names = Names::default();
        assert_eq!(names.find(&world, "lamp"), Some(on));
        assert_eq!(names.find(&world, "bell"), None);
        // Switched off and on without anything coming or going.
        world.get_mut(off).unwrap().disabled = false;
        assert_eq!(names.find(&world, "lamp"), Some(off));
    }

    #[test]
    fn one_that_is_switched_off_is_found_when_there_is_no_other() {
        let mut world = World::default();
        let off = world.spawn(named("lamp"));
        world.get_mut(off).unwrap().disabled = true;
        assert_eq!(Names::default().find(&world, "lamp"), Some(off));
    }

    #[test]
    fn who_came_and_who_went_is_noticed_at_once() {
        let mut world = World::default();
        let names = Names::default();
        assert_eq!(names.find(&world, "lamp"), None);
        let first = world.spawn(named("lamp"));
        assert_eq!(names.find(&world, "lamp"), Some(first));
        world.despawn_recursive(first).unwrap();
        assert_eq!(names.find(&world, "lamp"), None);
        let second = world.spawn(named("lamp"));
        assert_eq!(names.find(&world, "lamp"), Some(second));
    }

    #[test]
    fn another_world_is_another_list() {
        let (mut one, mut two) = (World::default(), World::default());
        one.spawn(named("lamp"));
        two.spawn(named("post"));
        let names = Names::default();
        assert!(names.find(&one, "lamp").is_some());
        assert!(names.find(&two, "lamp").is_none());
    }

    #[test]
    fn a_new_name_is_known_once_the_list_is_forgotten() {
        let mut world = World::default();
        let entity = world.spawn(named("lamp"));
        let mut names = Names::default();
        assert!(names.find(&world, "bell").is_none());
        world.get_mut(entity).unwrap().name = Some("bell".to_owned());
        names.forget();
        assert_eq!(names.find(&world, "bell"), Some(entity));
    }
}
