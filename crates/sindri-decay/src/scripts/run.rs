//! One tick of the scripts a world holds.

use std::collections::{BTreeMap, BTreeSet};

use decay_ir::{IrContainer, lower_with_environment};
use decay_runtime::{Runtime, ScriptInstance, Value};
use sindri_core::{EntityId, World};
use sindri_platform::InputState;

use crate::{
    Blackboard, Characters2d, Physics2d, PrefabSources, ProfileSources, ScriptComponent,
    ScriptContext, ScriptFailure, WorldHost, audio_host::AudioQueue, host::Peers, host::Spawning,
};

use super::sources::{START, ScriptSources, UPDATE};
use super::{Compiled, Running, ScriptSlot};

/// Everything a tick needs that is not about which entity it is for.
///
/// Grouped rather than passed one by one because the list had grown past what
/// a reader can hold, and every caller passes the same things.
pub(super) struct TickWorld<'a> {
    pub(super) programs: &'a mut BTreeMap<String, Compiled>,
    pub(super) running: &'a mut BTreeMap<ScriptSlot, Running>,
    pub(super) starting: &'a mut super::StartingValues,
    pub(super) tweens: &'a mut crate::tweens::Tweens,
    pub(super) blackboard: &'a mut Blackboard,
    pub(super) audio: &'a mut AudioQueue,
    pub(super) actions: &'a crate::actions::InputActions,
    pub(super) world: &'a mut World,
    pub(super) sources: &'a ScriptSources,
    pub(super) prefabs: &'a PrefabSources,
    /// Which scene is being played, and where a script asked to go.
    pub(super) scenes: Option<&'a mut crate::SceneChannel>,
    pub(super) profiles: &'a ProfileSources,
    pub(super) input: &'a InputState,
    /// Which entities have a script instance.
    ///
    /// Owned and updated as the pass runs rather than snapshotted before it.
    /// A snapshot was wrong for the entity being instantiated in the very tick
    /// that reads it: on its first frame a script could author its own
    /// property, change nothing, and be told nothing.
    pub(super) started: BTreeSet<EntityId>,
    /// What every call in this pass has created so far.
    pub(super) spawned: Vec<EntityId>,
    /// Calls scripts made on each other, waiting for the pass to finish.
    pub(super) messages: Vec<super::Message>,
    /// Scene-owned controller requests and cached results.
    pub(super) characters: Option<Characters2d<'a>>,
    pub(super) characters3d: Option<crate::Characters3d<'a>>,
    /// The physics a script may read and drive, when the host runs any.
    pub(super) physics: Option<Physics2d<'a>>,
    pub(super) physics3d: Option<crate::Physics3d<'a>>,
    /// Where the screen elements are and what the pointer is doing to them.
    pub(super) screen_ui: Option<&'a sindri_scene::ScreenUi>,
    pub(super) aim: Option<sindri_scene::voxel::VolumeAim>,
    /// What the person just did, recognised across frames from the presses.
    pub(super) gestures: Option<&'a sindri_core::Gestures>,
    /// How far this frame's drag asks the camera to move.
    pub(super) camera_pan: Option<[f32; 3]>,
    pub(super) pointer_ray: Option<[[f32; 3]; 2]>,
    /// The run's random stream, when the host is running one.
    pub(super) random: Option<&'a mut sindri_core::Rng>,
    /// What the game remembers, when the host is keeping a save.
    pub(super) saves: Option<&'a mut sindri_core::SaveStore>,
    /// The fleck pool, when the host is running one.
    pub(super) effects: Option<&'a mut sindri_scene::Effects2d>,
    /// Where each animated sprite has got to, when the host advances any.
    pub(super) animations: Option<&'a mut sindri_scene::SpriteAnimations>,
    pub(super) sequences: Option<&'a mut sindri_scene::Sequences>,
    pub(super) model_animations: Option<&'a mut sindri_scene::ModelAnimations>,
    pub(super) meshes: Option<&'a mut sindri_scene::BuiltMeshes>,
    /// What a stacked volume's cells mean, when the host has loaded any.
    pub(super) tile_sets: Option<&'a sindri_scene::TileSetBindings>,
    /// The lights and occluders a script may ask about.
    pub(super) lighting: Option<&'a sindri_scene::LightField2d>,
}

/// Drops instance state and signals whose owners no longer survive the pass.
pub(super) fn retain_live(at: &mut TickWorld<'_>, live: &BTreeSet<ScriptSlot>) {
    at.tweens.retain(|slot| live.contains(slot));
    at.running.retain(|slot, _| live.contains(slot));
    // What was waiting for something that never started goes with it.
    let world = &*at.world;
    at.starting
        .retain(|slot, _| world.get(slot.entity).is_some());
    let world = &*at.world;
    at.blackboard
        .retain_signals(|bits| world.get(EntityId::from_bits(bits)).is_some());
}

pub(super) fn tick(
    at: &mut TickWorld<'_>,
    slot: &ScriptSlot,
    component: &ScriptComponent,
    delta_seconds: f32,
) -> Result<RunOutput, ScriptFailure> {
    let entity = slot.entity;
    ensure_compiled(at.programs, at.sources, entity, component)?;
    let program = std::rc::Rc::clone(&at.programs[&component.source].program);
    let container = program
        .containers
        .iter()
        .find(|container| container.name == component.script)
        .ok_or_else(|| ScriptFailure::UnknownScript {
            entity,
            asset: component.source.clone(),
            script: component.script.clone(),
        })?;

    let elapsed_seconds = at
        .running
        .get(slot)
        .map_or(0.0, |current| current.elapsed_seconds)
        + delta_seconds;
    let fresh = !at.running.get(slot).is_some_and(|current| {
        current.source == component.source && current.script == component.script
    });
    // Recorded before any of this script's code runs, because by then the
    // instance either exists or is being built, and either way its authored
    // properties have been decided.
    at.started.insert(entity);
    if fresh {
        at.tweens.remove_owner(slot);
    } else {
        at.tweens.advance(slot, f64::from(delta_seconds));
    }

    // Taken out of the map for the call, so the host can lend every *other*
    // running script to this one, and put back whatever happens.
    let mut current = if fresh { None } else { at.running.remove(slot) };
    let mut starting_values = if fresh {
        at.starting.remove(slot)
    } else {
        None
    };
    let context = ScriptContext {
        input: at.input,
        delta_seconds,
        elapsed_seconds,
    };
    let mut runtime = Runtime::new(&program, host_for(at, slot, context));
    let outcome = (|| {
        if fresh {
            let mut instance = runtime.instantiate(&component.script).map_err(|error| {
                ScriptFailure::runtime(entity, &component.script, START, &error)
            })?;
            apply_properties(&mut instance, &program, container, entity, component)?;
            // Then what another script set on it before it started, which is
            // later than the scene and so wins.
            for (field, value) in starting_values.take().unwrap_or_default() {
                instance.set_field(&field, value).map_err(|error| {
                    ScriptFailure::runtime(entity, &component.script, START, &error)
                })?;
            }
            current = Some(Running {
                elapsed_seconds,
                source: component.source.clone(),
                script: component.script.clone(),
                instance,
            });
        }
        let Some(running) = current.as_mut() else {
            return Ok(());
        };
        running.elapsed_seconds = elapsed_seconds;
        if fresh && container.functions.iter().any(|f| f.name == START) {
            runtime
                .call_instance(&mut running.instance, START, vec![])
                .map_err(|error| {
                    ScriptFailure::runtime(entity, &component.script, START, &error)
                })?;
        }
        // Time passes for a script that was already running: every timer its
        // fields hold runs down by this frame, before it looks at any. One
        // just started has not lived through the frame, so its timers start
        // full.
        if !fresh {
            running.instance.advance_timers(f64::from(delta_seconds));
        }
        if container.functions.iter().any(|f| f.name == UPDATE) {
            runtime
                .call_instance(
                    &mut running.instance,
                    UPDATE,
                    vec![Value::Number(f64::from(delta_seconds))],
                )
                .map_err(|error| {
                    ScriptFailure::runtime(entity, &component.script, UPDATE, &error)
                })?;
        }
        Ok(())
    })();
    let output = RunOutput::from_host(runtime.into_host());
    if let Some(current) = current {
        at.running.insert(slot.clone(), current);
    }
    outcome.map(|()| output)
}

/// Runs a message another script sent: `function` on `entity`'s script, with
/// the arguments it was sent with.
///
/// Nothing happens for an entity that has gone, or whose script is not
/// running: a message to something destroyed this frame is the ordinary end of
/// a projectile, not a mistake to report.
pub(super) fn deliver(
    at: &mut TickWorld<'_>,
    slot: &ScriptSlot,
    message: super::Message,
) -> Result<RunOutput, ScriptFailure> {
    let entity = slot.entity;
    if at.world.get(entity).is_none() {
        return Ok(RunOutput::default());
    }
    let Some(mut current) = at.running.remove(slot) else {
        return Ok(RunOutput::default());
    };
    let Some(compiled) = at.programs.get(&current.source) else {
        at.running.insert(slot.clone(), current);
        return Ok(RunOutput::default());
    };
    let program = std::rc::Rc::clone(&compiled.program);
    let script = current.script.clone();
    let context = ScriptContext {
        input: at.input,
        delta_seconds: 0.0,
        elapsed_seconds: current.elapsed_seconds,
    };
    let mut runtime = Runtime::new(&program, host_for(at, slot, context));
    let outcome = runtime
        .call_instance(&mut current.instance, &message.name, message.args)
        .map(|_| ())
        .map_err(|error| ScriptFailure::runtime(entity, &script, &message.name, &error));
    let output = RunOutput::from_host(runtime.into_host());
    at.running.insert(slot.clone(), current);
    outcome.map(|()| output)
}

/// Every running script with a function of this name, in the order a pass
/// runs them: who an event is delivered to.
pub(super) fn handlers(at: &TickWorld<'_>, function: &str) -> Vec<ScriptSlot> {
    at.running
        .iter()
        .filter(|(_, running)| {
            at.programs.get(&running.source).is_some_and(|compiled| {
                compiled.program.containers.iter().any(|container| {
                    container.name == running.script
                        && container.functions.iter().any(|f| f.name == function)
                })
            })
        })
        .map(|(slot, _)| slot.clone())
        .collect()
}

/// The host one call on `entity` runs against, with every other running
/// script reachable through it.
fn host_for<'b>(
    at: &'b mut TickWorld<'_>,
    slot: &ScriptSlot,
    context: ScriptContext<'b>,
) -> WorldHost<'b> {
    WorldHost::new(
        &mut *at.world,
        slot.entity,
        context,
        &mut *at.blackboard,
        crate::HostServices {
            spawning: Spawning {
                prefabs: at.prefabs,
                started: &at.started,
                spawned: &mut at.spawned,
            },
            profiles: at.profiles,
            // Reborrowed per tick rather than moved: every script in the
            // pass reads the same frame's events and drives the same world,
            // and one taking physics away from the rest would make which
            // script ran first decide what the others could do.
            physics: at.physics.as_mut().map(|physics| Physics2d {
                world: &mut *physics.world,
                events: physics.events,
            }),
            screen_ui: at.screen_ui,
            aim: at.aim,
            gestures: at.gestures,
            camera_pan: at.camera_pan,
            pointer_ray: at.pointer_ray,
            // Reborrowed per tick like physics: one stream, shared by every
            // script in the pass, so a run's numbers are the run's.
            random: at.random.as_deref_mut(),
            saves: at.saves.as_deref_mut(),
            effects: at.effects.as_deref_mut(),
            // Reborrowed per tick like the rest: every script in the pass
            // reads the same step's playback, and one taking the cursors
            // away from the others would make which script ran first decide
            // what the rest could see.
            animations: at.animations.as_deref_mut(),
            tile_sets: at.tile_sets,
            audio: &mut *at.audio,
            // Reborrowed per tick like the rest: one channel for the pass,
            // so which script ran first does not decide who may ask.
            scenes: at.scenes.as_deref_mut(),
        },
    )
    .with_physics3d(at.physics3d.as_mut().map(|physics| crate::Physics3d {
        world: &mut *physics.world,
        events: physics.events,
    }))
    .with_characters(at.characters.as_mut().map(|characters| Characters2d {
        requests: &mut *characters.requests,
        motions: characters.motions,
    }))
    .with_characters3d(
        at.characters3d
            .as_mut()
            .map(|characters| crate::Characters3d {
                requests: &mut *characters.requests,
                motions: characters.motions,
            }),
    )
    .with_lighting(at.lighting)
    .with_tweens(&mut *at.tweens)
    .with_actions(at.actions)
    .with_sequences(at.sequences.as_deref_mut())
    .with_model_animations(at.model_animations.as_deref_mut())
    .with_meshes(at.meshes.as_deref_mut())
    .with_script_part(slot.part.clone())
    .with_peers(Peers {
        running: &mut *at.running,
        starting: &mut *at.starting,
        project: at.sources.project_ref(),
        messages: &mut at.messages,
    })
}

pub(super) fn ensure_compiled(
    programs: &mut BTreeMap<String, Compiled>,
    sources: &ScriptSources,
    entity: EntityId,
    component: &ScriptComponent,
) -> Result<(), ScriptFailure> {
    let Some(source) = sources.get(&component.source) else {
        return Err(ScriptFailure::MissingSource {
            entity,
            asset: component.source.clone(),
        });
    };
    if let Some(compiled) = programs.get_mut(&component.source) {
        if compiled.revision == sources.revision() {
            return Ok(());
        }
        // The sources changed somewhere; this script is current if its own
        // text and the project's declared shape are what it was built from.
        if compiled.source == source && compiled.project == sources.project_key() {
            compiled.revision = sources.revision();
            return Ok(());
        }
    }

    let lowered = lower_with_environment(source, sources.environment());
    let mut program = lowered.program.ok_or_else(|| ScriptFailure::Compile {
        asset: component.source.clone(),
        diagnostics: lowered
            .analysis
            .diagnostics
            .iter()
            .map(|diagnostic| {
                format!(
                    "{}:{}: {}",
                    diagnostic.line, diagnostic.column, diagnostic.message
                )
            })
            .collect(),
    })?;
    link_shared(&mut program, sources, &component.source)?;
    programs.insert(
        component.source.clone(),
        Compiled {
            revision: sources.revision(),
            source: source.to_owned(),
            project: sources.project_key().to_owned(),
            program: std::rc::Rc::new(program),
        },
    );
    Ok(())
}

/// Links in every shared function the project declares, so a call from this
/// program reaches the one declared in another file.
///
/// A function whose file does not compile is missing, and a program that calls
/// one fails here, naming that file's errors, rather than at the call with an
/// unknown function nobody declared.
fn link_shared(
    program: &mut decay_ir::IrProgram,
    sources: &ScriptSources,
    asset: &str,
) -> Result<(), ScriptFailure> {
    let shared = sources.shared_functions();
    for (broken, declared, diagnostics) in &shared.broken {
        if broken != asset && declared.iter().any(|name| calls(program, name)) {
            return Err(ScriptFailure::Compile {
                asset: broken.clone(),
                diagnostics: diagnostics.clone(),
            });
        }
    }
    program.link(shared.functions.iter().cloned());
    Ok(())
}

/// Whether anything in a program calls a function by this bare name.
fn calls(program: &decay_ir::IrProgram, name: &str) -> bool {
    let is_call = |instruction: &decay_ir::Instruction| {
        matches!(instruction, decay_ir::Instruction::Call { callee, .. }
            if callee.0.len() == 1 && callee.0[0] == name)
    };
    program.containers.iter().any(|container| {
        container
            .functions
            .iter()
            .any(|function| function.instructions.iter().any(is_call))
            || container
                .fields
                .iter()
                .filter_map(|field| field.initializer.as_ref())
                .any(|initializer| initializer.iter().any(is_call))
    })
}

pub(super) fn apply_properties(
    instance: &mut ScriptInstance,
    program: &decay_ir::IrProgram,
    container: &IrContainer,
    entity: EntityId,
    component: &ScriptComponent,
) -> Result<(), ScriptFailure> {
    let refuse = |property: &str, reason: &str| ScriptFailure::Property {
        entity,
        script: component.script.clone(),
        property: property.to_owned(),
        reason: reason.to_owned(),
    };

    for (name, value) in &component.properties {
        let Some(field) = container.fields.iter().find(|field| field.name == *name) else {
            return Err(refuse(name, "the script declares no such field"));
        };
        if !field.exported {
            return Err(refuse(name, "the field is not @export"));
        }
        let compound = super::authored::field_type(field.ty.as_ref(), instance.field(name))
            .filter(|ty| super::authored::is_compound(program, ty));
        let value = if let Some(ty) = compound {
            super::authored::authored(program, &ty, value, instance.field(name))
                .map_err(|reason| refuse(name, &reason))?
        } else if let Some(enumeration) = field_enum(program, instance, field) {
            authored_variant(program, &enumeration, value)
                .map_err(|reason| refuse(name, &reason))?
        } else {
            to_value(value).ok_or_else(|| {
                refuse(
                    name,
                    &format!("{value} is not a number, string, boolean or vector"),
                )
            })?
        };
        instance
            .set_field(name, value)
            .map_err(|error| refuse(name, &format!("{error:?}")))?;
    }
    Ok(())
}

/// The enum a field holds, from its written type or, for a field written
/// `var kind = Kind.Grow;`, from what it starts as.
fn field_enum(
    program: &decay_ir::IrProgram,
    instance: &ScriptInstance,
    field: &decay_ir::IrField,
) -> Option<String> {
    if let Some(written) = field.type_name.as_deref()
        && program.variants(written).is_some()
    {
        return Some(written.to_owned());
    }
    match instance.field(&field.name) {
        Some(Value::Variant(name)) => name.split('.').next().map(str::to_owned),
        _ => None,
    }
}

/// An enum field's authored value: a variant's name, `"Grow"`, or the full
/// `"Kind.Grow"`. Anything else is refused with the variants it could be.
pub(super) fn authored_variant(
    program: &decay_ir::IrProgram,
    enumeration: &str,
    value: &serde_json::Value,
) -> Result<Value, String> {
    let variants = program.variants(enumeration).unwrap_or_default();
    let named = value.as_str().map(|text| {
        text.strip_prefix(enumeration)
            .and_then(|rest| rest.strip_prefix('.'))
            .unwrap_or(text)
    });
    match named {
        Some(variant) if variants.iter().any(|known| known == variant) => {
            Ok(Value::Variant(format!("{enumeration}.{variant}").into()))
        }
        _ => Err(format!(
            "{value} is not a `{enumeration}`; it is one of {}",
            variants.join(", ")
        )),
    }
}

/// A variant's own name, without its enum's: `Grow` for `Kind.Grow`.
pub(crate) fn variant_name(full: &str) -> &str {
    full.split_once('.').map_or(full, |(_, variant)| variant)
}

pub(crate) fn to_value(value: &serde_json::Value) -> Option<Value> {
    Some(match value {
        serde_json::Value::Number(number) => Value::Number(number.as_f64()?),
        serde_json::Value::Bool(value) => Value::Bool(*value),
        serde_json::Value::String(value) => Value::String(value.clone()),
        serde_json::Value::Null => Value::Null,
        // A vector is stored as its components, the way a transform stores a
        // position: `[x, y]` or `[x, y, z]`.
        serde_json::Value::Array(items) => Value::vector(
            &items
                .iter()
                .map(serde_json::Value::as_f64)
                .collect::<Option<Vec<f64>>>()?,
        )?,
        serde_json::Value::Object(_) => return None,
    })
}

/// Side effects from a successful script invocation.
#[derive(Default)]
pub(super) struct RunOutput {
    printed: Vec<String>,
    pointer_lock_request: Option<bool>,
}

impl RunOutput {
    fn from_host(mut host: WorldHost<'_>) -> Self {
        Self {
            printed: host.take_printed(),
            pointer_lock_request: host.take_pointer_lock_request(),
        }
    }
}

pub(super) fn collect(
    report: &mut crate::ScriptReport,
    entity: EntityId,
    outcome: Result<RunOutput, ScriptFailure>,
) {
    match outcome {
        Ok(output) => {
            report.printed.extend(
                output
                    .printed
                    .into_iter()
                    .map(|message| crate::ScriptMessage { entity, message }),
            );
            if output.pointer_lock_request.is_some() {
                report.pointer_lock_request = output.pointer_lock_request;
            }
        }
        Err(failure) => report.failures.push(failure),
    }
}
