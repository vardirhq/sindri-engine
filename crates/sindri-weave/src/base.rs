//! What an element was before its stylesheets were settled into it.
//!
//! Settling writes a rule's values into the world the scripts run on. When a
//! rule stops matching, because a class was taken away or the screen changed
//! shape, a value it alone declared has to go back to the element's own, and
//! nothing in the world remembers that. [`Bases`] does.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use sindri_core::{EntityId, Transform3D, World};

use crate::undo::{Undo, WRITTEN};

/// Everything about one element that styling may write.
#[derive(Clone, Debug, PartialEq)]
struct Look {
    transform: Option<Transform3D>,
    /// In [`WRITTEN`]'s order, `None` where the element has no such component.
    components: [Option<Value>; WRITTEN.len()],
}

impl Look {
    /// `None` for an entity with nothing on it that styling writes.
    fn of(world: &World, entity: EntityId) -> Option<Self> {
        let data = world.get(entity)?;
        let components = WRITTEN.map(|name| data.components.get(name).cloned());
        components.iter().any(Option::is_some).then_some(Self {
            transform: data.transform_3d,
            components,
        })
    }
}

/// An element as it was, and as the stylesheets left it.
#[derive(Clone, Debug)]
struct Base {
    own: Look,
    settled: Look,
}

/// The [`Base`] of every element styling changed.
#[derive(Clone, Debug, Default)]
pub(crate) struct Bases {
    changed: BTreeMap<EntityId, Base>,
}

/// Elements as they stand before a settlement, with nothing of an earlier one
/// left on them. Handed back to [`Bases::settled`] once it is done.
#[derive(Debug, Default)]
pub(crate) struct Own(Vec<(EntityId, Look)>);

impl Bases {
    /// Takes what earlier settlements wrote off `entities`, and returns them
    /// as they then are. A value a script has written since stays, as an
    /// inline style outlives the class that was there with it.
    ///
    /// What this changes is saved in `undo` first.
    pub(crate) fn take_off(
        &self,
        world: &mut World,
        entities: &BTreeSet<EntityId>,
        mut undo: Option<&mut Undo>,
    ) -> Own {
        let mut own = Vec::new();
        for &entity in entities {
            if let Some(base) = self.changed.get(&entity) {
                if let Some(undo) = undo.as_mut() {
                    undo.save(world, entity, true);
                }
                base.take_off(world, entity);
            }
            own.extend(Look::of(world, entity).map(|look| (entity, look)));
        }
        Own(own)
    }

    /// Remembers what settling made of the elements in `own`.
    pub(crate) fn settled(&mut self, world: &World, own: Own) {
        for (entity, own) in own.0 {
            match Look::of(world, entity) {
                Some(settled) if settled != own => {
                    self.changed.insert(entity, Base { own, settled });
                }
                _ => {
                    self.changed.remove(&entity);
                }
            }
        }
    }

    /// Forgets the elements that are gone.
    pub(crate) fn retain(&mut self, current: &BTreeSet<EntityId>) {
        self.changed.retain(|entity, _| current.contains(entity));
    }
}

impl Base {
    fn take_off(&self, world: &mut World, entity: EntityId) {
        let Some(data) = world.get_mut(entity) else {
            return;
        };
        data.transform_3d = transform(
            self.own.transform,
            self.settled.transform,
            data.transform_3d,
        );
        for (index, name) in WRITTEN.into_iter().enumerate() {
            let now = data.components.remove(name);
            let value = value(
                self.own.components[index].as_ref(),
                self.settled.components[index].as_ref(),
                now,
            );
            if let Some(value) = value {
                data.components.insert(name.to_owned(), value);
            }
        }
    }
}

/// `now` with what settling changed from `own` to `settled` changed back, and
/// everything written since left as it is.
fn value(own: Option<&Value>, settled: Option<&Value>, now: Option<Value>) -> Option<Value> {
    if now.as_ref() == settled {
        return own.cloned();
    }
    match (own, settled, now) {
        (Some(Value::Object(own)), Some(Value::Object(settled)), Some(Value::Object(mut now))) => {
            let names: BTreeSet<&String> = own.keys().chain(settled.keys()).collect();
            for name in names {
                let field = now.remove(name);
                if let Some(field) = value(own.get(name), settled.get(name), field) {
                    now.insert(name.clone(), field);
                }
            }
            Some(Value::Object(now))
        }
        // A color or a size a script wrote is one value: mixing its parts with
        // the element's own would make a third nobody asked for.
        (_, _, now) => now,
    }
}

fn transform(
    own: Option<Transform3D>,
    settled: Option<Transform3D>,
    now: Option<Transform3D>,
) -> Option<Transform3D> {
    if now == settled {
        return own;
    }
    let (Some(own), Some(settled), Some(mut now)) = (own, settled, now) else {
        return now;
    };
    fn back<const N: usize>(own: [f32; N], settled: [f32; N], now: &mut [f32; N]) {
        for axis in 0..N {
            if now[axis].to_bits() == settled[axis].to_bits() {
                now[axis] = own[axis];
            }
        }
    }
    back(own.position, settled.position, &mut now.position);
    back(own.scale, settled.scale, &mut now.scale);
    // A rotation is one value: parts of two of them are no rotation.
    if now.rotation == settled.rotation {
        now.rotation = own.rotation;
    }
    Some(now)
}
