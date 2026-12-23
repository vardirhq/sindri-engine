//! Decay, bound to a Sindri world.
//!
//! This is the only crate that knows both halves. `decay-*` knows a language and
//! nothing about entities; the engine knows entities and nothing about scripts.
//! Here a `sindri.script` component names a source and a container, and a
//! [`WorldHost`] gives the language's symbolic paths — `this.transform.position.x`
//! is four strings to the IR — a meaning in terms of a real entity.
//!
//! The direction of the dependency is the point, and it is one way. Nothing
//! under `decay/` may depend on a `sindri-*` crate, and no other engine crate
//! depends on this one. Decay stays a language that could be lifted out and
//! replaced for exactly as long as that holds; see `docs/decay-direction.md` for
//! why that reversibility is what makes committing to it affordable.
//!
//! What this crate deliberately does not do: **any I/O**. It never opens a
//! `.decay` file or an audio device. Sources arrive through [`ScriptSources`],
//! and audio calls become [`AudioCommand`] values for the platform host to
//! perform. That keeps every test here filesystem-free and browser-free.
//!
//! It also does not know what a frame is, or when to run. It moves scripts on by
//! a delta the caller decides — the editor's transport decides what a frame is
//! worth, the same way it does for sprite animation.

mod actions;
mod audio_host;
mod blackboard;
mod check;
mod component;
mod error;
mod exports;
mod host;
mod physics;
mod prefabs;
mod profiles;
mod report;
mod scenes;
mod scripts;
mod surface;
mod tweens;
mod ui_input;
pub use ui_input::ui_input;

pub mod reference;
pub use audio_host::{AudioCommand, AudioQueue, HostServices, WorldHost};
pub use blackboard::{Blackboard, CAN_QUIT_BOARD, QUIT_REQUEST_BOARD};
pub use check::{CheckPhase, SourceCheck, SourceDiagnostic, check_source, check_source_in};
pub use component::ScriptComponent;
/// A value a Decay script holds, re-exported so a host can name one without
/// depending on the language crates directly.
pub use decay_runtime::Value as ScriptValue;
pub use decay_semantic::Environment as ScriptEnvironment;
pub use error::ScriptFailure;
pub use exports::ScriptExport;
pub use host::{ScriptContext, Spawning};
pub use physics::{Characters2d, Characters3d, Physics2d, Physics3d};
pub use prefabs::PrefabSources;
pub use profiles::ProfileSources;
pub use report::{ScriptMessage, ScriptReport, ScriptTiming};
pub use scenes::{SceneChannel, scene_links};
pub use scripts::{
    LIFECYCLE, LifecycleFunction, ScriptFrame, ScriptSlot, ScriptSources, Scripts, environment,
    referenced_sources,
};

pub(crate) use scripts::SPAWN_LIMIT_PER_PASS;
