//! The runtime host boundary: loading, storing and calling script paths.
//!
//! Entity addressing and vector access share the same leaf lookup as scalar
//! access. Keeping them with the `Host` implementation makes that boundary
//! independent of the services and context the parent module owns.

use decay_ir::Path;
use decay_runtime::{Host, RuntimeError, Value};
use sindri_core::{EntityId, Transform3D};

use super::convert::{describe, number};
use super::{WorldHost, print};
use crate::surface::{
    AIM, AIM_VALUES, CAMERA, CAMERA_VALUES, FUNCTIONS, GESTURE, GESTURE_VALUES, Handle,
    HostFunction, Leaf, POINTER, POINTER_VALUES, PRINT, STICK, STICK_VALUES, Seg, TOUCH,
    TOUCH_COUNT, VIEWPORT, VIEWPORT_VALUES, ViewportValue, follow_mut, handle, leaf,
    leaf_through_reference, ungrouped, vector_components,
};

impl Host for WorldHost<'_> {
    fn load(&mut self, subject: Option<u64>, path: &Path) -> Result<Option<Value>, RuntimeError> {
        if let Some(result) = self.as_part(subject, path, Self::load) {
            return result;
        }
        if let Some(entity) = self.script_part_entity(subject) {
            if let Some(value) = self.peer_load(subject, path)? {
                return Ok(Some(value));
            }
            return self.load(Some(entity), path);
        }
        let parts: Vec<&str> = path.0.iter().map(String::as_str).collect();

        // `Game.score`: a declared state, before any namespace the engine
        // offers, since a state may add to one.
        if subject.is_none()
            && let Some(value) = self.shared_load(path)
        {
            return Ok(Some(value));
        }

        if subject.is_none()
            && let Some(value) = self.time_or_constant(&parts)
        {
            return Ok(Some(value));
        }

        if subject.is_none()
            && let [POINTER, "delta", axis @ ("x" | "y")] = ungrouped(&parts)
        {
            let index = usize::from(*axis == "y");
            return Ok(Some(Value::Number(f64::from(
                self.context.input.pointer_delta()[index],
            ))));
        }

        if subject.is_none()
            && let Some(value) = self.frame_value(&parts)
        {
            return Ok(Some(value));
        }

        // `Stick.anchor.x`: a component of a frame fact that is a vector, read
        // in place as the checker allows, rather than only through a local.
        if subject.is_none()
            && let [prefix @ .., axis @ ("x" | "y" | "z")] = parts.as_slice()
            && let Some(value) = self.frame_value(prefix)
        {
            let index = match *axis {
                "x" => 0,
                "y" => 1,
                _ => 2,
            };
            let component = match value {
                Value::Vec2(vector) => vector.get(index).copied(),
                Value::Vec3(vector) => vector.get(index).copied(),
                _ => None,
            };
            if let Some(component) = component {
                return Ok(Some(Value::Number(component)));
            }
        }

        let Some(under) = Self::addressed(subject, path) else {
            return Ok(None);
        };

        // A reference is fetched rather than read into, so it is answered
        // before any leaf lookup: `this.entity` is not a number.
        if subject.is_none()
            && let Some(handle) = handle(&under)
        {
            return Ok(Some(match handle {
                Handle::Own => Value::Reference(self.entity.to_bits()),
            }));
        }

        if let Some(value) = self.load_copied_value(subject, path, &under)? {
            return Ok(Some(value));
        }

        let found = if subject.is_some() {
            leaf_through_reference(&under)
        } else {
            leaf(&under)
        };
        let Some(leaf) = found else {
            if let Some(vector) = self.load_vector(subject, path, &under)? {
                return Ok(Some(vector));
            }
            return self.peer_load(subject, path);
        };
        let entity = self.subject(subject, path)?;
        if let Some(value) = self.load_checked_leaf(entity, leaf, path)? {
            return Ok(Some(value));
        }
        let transform = self.transform_of(entity);
        // Read in place. Every load used to serialize all of the entity's
        // components into a fresh JSON object to look one number up, which was
        // most of what Orbital's scripts spent their time on.
        let components = self.world.get(entity).map(|data| &data.components);

        // A named part reads its own payload by its own key.
        if let Leaf::Component { component, pointer } = leaf {
            let key = self.component_key(entity, component);
            return Ok(components
                .and_then(|components| components.get(&key))
                .and_then(|payload| crate::surface::follow(payload, pointer))
                .and_then(serde_json::Value::as_f64)
                .map(Value::Number));
        }

        // `None` is how the runtime says "unknown path" with the name attached,
        // and it is the right answer for an entity that has no sprite: the
        // surface says a script *may* reach one, not that every entity has one.
        Ok(leaf
            .read(
                transform.as_ref(),
                || self.world.world_transform(entity),
                components,
            )
            .map(Value::Number))
    }

    fn store(
        &mut self,
        subject: Option<u64>,
        path: &Path,
        value: Value,
    ) -> Result<bool, RuntimeError> {
        if let Some((entity, reached, part)) = self.through_part(subject, path) {
            return self.serving(part, |host| host.store(Some(entity), &reached, value));
        }
        if let Some(entity) = self.script_part_entity(subject) {
            if self.peer_store(subject, path, value.clone())? {
                return Ok(true);
            }
            return self.store(Some(entity), path, value);
        }
        if subject.is_none() && self.shared_store(path, &value)? {
            return Ok(true);
        }
        if subject.is_none() && Self::is_read_only_pointer(path) {
            return Err(RuntimeError::Host(format!(
                "{} is read-only",
                path.dotted()
            )));
        }
        let Some(under) = Self::addressed(subject, path) else {
            return Ok(false);
        };
        if self.store_environment_color(subject, path, &under, &value)? {
            return Ok(true);
        }
        if self.store_light_color(subject, path, &under, &value)? {
            return Ok(true);
        }
        if self.store_rotation(subject, path, &under, &value)? {
            return Ok(true);
        }
        let found = if subject.is_some() {
            leaf_through_reference(&under)
        } else {
            leaf(&under)
        };
        let Some(leaf) = found else {
            if self.store_vector(subject, path, &under, &value)? {
                return Ok(true);
            }
            return self.peer_store(subject, path, value);
        };
        if leaf.is_read_only() {
            return Err(RuntimeError::Host(format!(
                "{} is read-only",
                path.dotted()
            )));
        }
        let entity = self.subject(subject, path)?;
        if let Leaf::Light(field) = leaf {
            return self.store_light(entity, field, path, &value);
        }
        if let Leaf::Environment(field) = leaf {
            return self.store_environment(entity, field, path, &value);
        }
        let number = number(path, &value)?;

        match leaf {
            Leaf::TransformAxis(..) | Leaf::TransformScalar(_) => {
                self.store_transform_leaf(entity, leaf, number, path)
            }
            Leaf::Environment(_) => unreachable!("handled by store_environment"),
            Leaf::Light(_) => unreachable!("handled by store_light"),
            Leaf::TransformRotation(_) => unreachable!("handled by store_rotation"),
            Leaf::Component { component, pointer } => {
                let key = self.component_key(entity, component);
                let Some(data) = self.world.get_mut(entity) else {
                    return Ok(false);
                };
                let Some(payload) = data.components.get_mut(&key) else {
                    return Err(RuntimeError::Host(format!(
                        "{} needs a {component} on this entity, and it has none",
                        path.dotted()
                    )));
                };
                let Some(slot) = follow_mut(payload, pointer) else {
                    return Err(RuntimeError::Host(format!(
                        "{}'s {component} has nothing at {}",
                        path.dotted(),
                        describe(pointer)
                    )));
                };
                // Written as the number the payload already held it as, so a
                // layer stays an integer and a tint channel stays a float --
                // the scene round-trips byte for byte either way. A channel
                // of a color or of shader parameters is reached by index and
                // is a float whatever the scene wrote: a tint authored as
                // `[1, 1, 1, 0]` took every fade as 0 or 1.
                let channel = matches!(pointer.last(), Some(Seg::Index(_)));
                *slot = if !channel && (slot.is_i64() || slot.is_u64()) {
                    // Rounded and narrowed on purpose: the payload held an
                    // integer, and a layer that came back as `7.0` would change
                    // a scene byte for byte because a script touched it. A
                    // number too large for an i64 saturates, which is a wrong
                    // layer rather than a wrong file.
                    #[allow(clippy::cast_possible_truncation)]
                    serde_json::Value::from(number.round() as i64)
                } else {
                    serde_json::Value::from(number)
                };
                Ok(true)
            }
        }
    }

    fn call(
        &mut self,
        subject: Option<u64>,
        path: &Path,
        args: &[Value],
    ) -> Result<Option<Value>, RuntimeError> {
        if let Some(found) = self.part_lookup(subject, path, args) {
            return found.map(Some);
        }
        if let Some(result) =
            self.as_part(subject, path, |host, at, path| host.call(at, path, args))
        {
            return result;
        }
        if let Some(entity) = self.script_part_entity(subject) {
            if let Some(value) = self.peer_call(subject, path, args) {
                return Ok(Some(value));
            }
            return self.call(Some(entity), path, args);
        }
        if let Some(value) = self.particles_method(subject, path, args)? {
            return Ok(Some(value));
        }
        if let Some(value) = self.transform_call(subject, path, args)? {
            return Ok(Some(value));
        }
        // Transform methods above are the entity methods. Other reference calls
        // address script messages; refusing namespace calls here keeps
        // `target.axis("a", "b")` from reaching `Input`.
        if subject.is_some() {
            return Ok(self.peer_call(subject, path, args));
        }
        let parts: Vec<&str> = path.0.iter().map(String::as_str).collect();

        if let Some(value) = self.bare_call(&parts, path, args)? {
            return Ok(Some(value));
        }

        if let [namespace, name] = ungrouped(&parts)
            && let Some(result) = self.namespaced_call(namespace, name, path, args)
        {
            return result.map(Some);
        }

        // `Bolt.on(entity)`: a script found by its type.
        if let [script, name] = parts.as_slice()
            && *name == crate::scripts::ON
        {
            return self.script_on(script, path, args);
        }

        if let [event, name] = parts.as_slice()
            && *name == decay_semantic::EMIT
            && let Some(value) = self.emit(event, args)
        {
            return Ok(Some(value));
        }

        Ok(None)
    }
}

impl WorldHost<'_> {
    /// Where the person is pointing, how many fingers are down, what the
    /// camera and the viewport are: facts about the frame like `Time.delta`,
    /// and never about a subject, since a reference cannot be asked where the
    /// mouse is.
    fn frame_value(&self, parts: &[&str]) -> Option<Value> {
        let [namespace, name] = ungrouped(parts) else {
            return None;
        };
        if *namespace == POINTER
            && let Some((_, value)) = POINTER_VALUES.iter().find(|(known, _)| known == name)
        {
            return Some(self.pointer_value(*value));
        }
        if *namespace == STICK
            && let Some((_, value)) = STICK_VALUES.iter().find(|(known, _)| known == name)
        {
            return Some(self.stick_value(*value));
        }
        if *namespace == TOUCH && *name == TOUCH_COUNT {
            // `usize` to `f64` is exact for every count a hand can produce,
            // and the platform bounds it to ten regardless.
            #[allow(clippy::cast_precision_loss)]
            return Some(Value::Number(self.context.input.touch_count() as f64));
        }
        if *namespace == CAMERA
            && let Some((_, value)) = CAMERA_VALUES.iter().find(|(known, _)| known == name)
        {
            return Some(self.camera_value(*value));
        }
        if *namespace == GESTURE
            && let Some((_, value)) = GESTURE_VALUES.iter().find(|(known, _)| known == name)
        {
            return Some(self.gesture_value(*value));
        }
        if *namespace == AIM
            && let Some((_, value)) = AIM_VALUES.iter().find(|(known, _)| known == name)
        {
            return Some(self.aim_value(*value));
        }
        if *namespace == crate::surface::GAME && *name == "can_quit" {
            let can = self.blackboard.get(crate::CAN_QUIT_BOARD, 0.0) > 0.0;
            return Some(Value::Bool(can));
        }
        if *namespace == crate::surface::GRAPHICS && *name == "quality" {
            // The host publishes the level it draws at; High until it has.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let index = self.blackboard.get(sindri_scene::QUALITY_BOARD, 2.0) as usize;
            let level = sindri_scene::GraphicsQuality::ALL
                .get(index)
                .copied()
                .unwrap_or_default();
            return Some(Value::String(level.name().into()));
        }
        if *namespace == VIEWPORT
            && let Some((_, value)) = VIEWPORT_VALUES.iter().find(|(known, _)| known == name)
        {
            return Some(Value::Number(f64::from(match value {
                ViewportValue::Aspect => self
                    .screen_ui
                    .map_or(1.0, sindri_scene::ScreenUi::viewport_aspect),
            })));
        }
        None
    }

    /// Component leaves whose typed defaults and validation own their reads.
    fn load_checked_leaf(
        &self,
        entity: EntityId,
        leaf: Leaf,
        path: &Path,
    ) -> Result<Option<Value>, RuntimeError> {
        match leaf {
            Leaf::Light(field) => self.load_light(entity, field, path).map(Some),
            Leaf::Environment(field) => self.load_environment(entity, field, path).map(Some),
            _ => Ok(None),
        }
    }

    /// Whole copied values with checked specialized storage at the host seam.
    fn load_copied_value(
        &self,
        subject: Option<u64>,
        path: &Path,
        under: &[&str],
    ) -> Result<Option<Value>, RuntimeError> {
        if let Some(color) = self.load_environment_color(subject, path, under)? {
            return Ok(Some(color));
        }
        if let Some(color) = self.load_light_color(subject, path, under)? {
            return Ok(Some(color));
        }
        self.load_rotation(subject, path, under)
    }

    /// Everything the script printed during the call.
    pub fn take_printed(&mut self) -> Vec<String> {
        std::mem::take(&mut self.printed)
    }

    /// `print` and the maths, which are the only calls with no namespace.
    ///
    /// Their own function because the dispatch that follows them is one arm per
    /// namespace, and a reader looking for `World.spawn` should not have to
    /// scroll past the argument handling for `min`.
    fn bare_call(
        &mut self,
        parts: &[&str],
        path: &Path,
        args: &[Value],
    ) -> Result<Option<Value>, RuntimeError> {
        let [name] = parts else {
            return Ok(None);
        };
        {
            if *name == PRINT {
                self.printed.push(print::printed(args.first()));
                return Ok(Some(Value::Unit));
            }
            if let Some((_, function)) = FUNCTIONS.iter().find(|(known, _)| known == name) {
                let argument = |index: usize| -> Result<f64, RuntimeError> {
                    args.get(index)
                        .ok_or_else(|| {
                            RuntimeError::Host(format!("{} wants more arguments", path.dotted()))
                        })
                        .and_then(|value| number(path, value))
                };
                return Ok(Some(Value::Number(match function {
                    HostFunction::Unary(apply) => apply(argument(0)?),
                    HostFunction::Binary(apply) => apply(argument(0)?, argument(1)?),
                    HostFunction::Ternary(apply) => apply(argument(0)?, argument(1)?, argument(2)?),
                })));
            }
        }
        Ok(None)
    }

    /// One of the numbers a script reads about the pointer.
    ///
    /// A pointer that is not there reads as zero rather than as an error,
    /// because "the mouse left the window" is an ordinary thing that happens
    /// mid-frame and not a mistake in a script. `Pointer.inside` is how a
    /// script that cares asks, and it has to be asked *before* the position is
    /// believed.
    pub(super) fn transform_of(&self, entity: EntityId) -> Option<Transform3D> {
        self.world.get(entity)?.transform_3d
    }

    /// Which entity a call is about: the one the script runs on, or the one a
    /// reference names.
    ///
    /// A reference that no longer resolves is an error naming the path rather
    /// than a silent no-op, because a script holding a stale handle is a bug in
    /// the script and the whole point of generation checking is to say so.
    pub(super) fn subject(
        &self,
        subject: Option<u64>,
        path: &Path,
    ) -> Result<EntityId, RuntimeError> {
        let Some(bits) = subject else {
            return Ok(self.entity);
        };
        let entity = EntityId::from_bits(bits);
        if self.world.get(entity).is_some() {
            Ok(entity)
        } else {
            Err(RuntimeError::Host(format!(
                "{} is about an entity that no longer exists",
                path.dotted()
            )))
        }
    }

    /// The parts of a path that address an entity's members.
    ///
    /// With a subject the path is already rooted at it, so every part counts.
    /// Without one the path is the script's own and starts with `this`.
    /// A whole vector, read one component at a time through the leaves that
    /// answer each of them.
    fn load_vector(
        &mut self,
        subject: Option<u64>,
        path: &Path,
        under: &[&str],
    ) -> Result<Option<Value>, RuntimeError> {
        let Some(components) = vector_components(under, subject.is_some()) else {
            return Ok(None);
        };
        let mut numbers = Vec::with_capacity(components.len());
        for (name, _) in components {
            let mut part = path.clone();
            part.0.push((*name).to_owned());
            match self.load(subject, &part)? {
                Some(Value::Number(number)) => numbers.push(number),
                _ => return Ok(None),
            }
        }
        Ok(Value::vector(&numbers))
    }

    /// A whole vector, written one component at a time.
    fn store_vector(
        &mut self,
        subject: Option<u64>,
        path: &Path,
        under: &[&str],
        value: &Value,
    ) -> Result<bool, RuntimeError> {
        let Some(components) = vector_components(under, subject.is_some()) else {
            return Ok(false);
        };
        let numbers = value
            .components()
            .filter(|numbers| numbers.len() == components.len())
            .ok_or_else(|| {
                RuntimeError::Host(format!(
                    "{} takes a {}, and the script gave {value:?}",
                    path.dotted(),
                    if components.len() == 4 {
                        "Color".to_owned()
                    } else {
                        format!("Vec{}", components.len())
                    }
                ))
            })?
            .to_vec();
        for ((name, _), number) in components.iter().zip(numbers) {
            let mut part = path.clone();
            part.0.push((*name).to_owned());
            if !self.store(subject, &part, Value::Number(number))? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn addressed(subject: Option<u64>, path: &Path) -> Option<Vec<&str>> {
        if subject.is_some() {
            return Some(path.0.iter().map(String::as_str).collect());
        }
        Self::under_this(path)
    }

    /// The parts of a path after `this`, when it starts with `this`.
    pub(super) fn under_this(path: &Path) -> Option<Vec<&str>> {
        let mut parts = path.0.iter().map(String::as_str);
        (parts.next()? == "this").then(|| parts.collect())
    }
}
