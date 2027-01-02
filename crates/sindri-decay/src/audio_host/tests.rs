use decay_ir::Path;
use decay_runtime::{Host, RuntimeError, Value};
use sindri_core::{EntityData, World};
use sindri_platform::InputState;

use super::{AudioCommand, AudioQueue, WorldHost};
use crate::{Blackboard, ScriptContext, host::Spawning};

/// A spawning context for a test that is not about spawning.
fn nothing_to_spawn() -> (
    crate::PrefabSources,
    std::collections::BTreeSet<sindri_core::EntityId>,
    Vec<sindri_core::EntityId>,
) {
    (
        crate::PrefabSources::new(),
        std::collections::BTreeSet::new(),
        Vec::new(),
    )
}

fn spawning<'a>(
    prefabs: &'a crate::PrefabSources,
    started: &'a std::collections::BTreeSet<sindri_core::EntityId>,
    spawned: &'a mut Vec<sindri_core::EntityId>,
) -> Spawning<'a> {
    Spawning {
        prefabs,
        started,
        spawned,
    }
}

fn asked(name: &str, args: &[Value]) -> Result<Vec<AudioCommand>, RuntimeError> {
    let mut queue = AudioQueue::default();
    let path = Path(vec!["Audio".to_owned(), name.to_owned()]);
    super::audio_call(&mut queue, name, &path, args)?;
    Ok(queue.take())
}

#[test]
fn a_loop_can_start_partway_in_and_says_when_it_cannot() {
    let part = |seconds: f64| {
        [
            Value::String("drums".to_owned()),
            Value::String("audio/drums.ogg".to_owned()),
            Value::Number(0.5),
            Value::Number(seconds),
        ]
    };
    let command = |from| AudioCommand::Loop {
        clip: "audio/drums.ogg".to_owned(),
        volume: 0.5,
        bus: "drums".to_owned(),
        from,
    };
    assert_eq!(
        asked("loop_from", &part(29.5)).unwrap(),
        [command(Some(29.5))]
    );
    assert_eq!(asked("loop_on", &part(29.5)[..3]).unwrap(), [command(None)]);
    for wrong in [-1.0, f64::NAN, f64::INFINITY] {
        assert!(asked("loop_from", &part(wrong)).is_err());
    }
}

#[test]
fn audio_call_emits_intent_without_a_device() {
    let mut world = World::default();
    let entity = world.spawn(EntityData::default());
    let input = InputState::default();
    let mut board = Blackboard::new();
    let mut queue = AudioQueue::default();
    let (prefabs, started, mut spawned) = nothing_to_spawn();
    let mut host = WorldHost::new(
        &mut world,
        entity,
        ScriptContext {
            input: &input,
            delta_seconds: 0.0,
            elapsed_seconds: 0.0,
        },
        &mut board,
        crate::HostServices {
            profiles: crate::ProfileSources::none(),
            spawning: spawning(&prefabs, &started, &mut spawned),
            physics: None,
            screen_ui: None,
            aim: None,
            gestures: None,
            camera_pan: None,
            pointer_ray: None,
            random: None,
            saves: None,
            effects: None,
            animations: None,
            audio: &mut queue,
            scenes: None,
            tile_sets: None,
        },
    );
    host.call(
        None,
        &Path(vec!["Audio".to_owned(), "play".to_owned()]),
        &[
            Value::String("audio/pickup.wav".to_owned()),
            Value::Number(0.8),
        ],
    )
    .expect("audio call");
    host.call(
        None,
        &Path(vec!["Audio".to_owned(), "set_volume".to_owned()]),
        &[Value::String("music".to_owned()), Value::Number(0.25)],
    )
    .expect("set a bus");
    let heard = host
        .call(
            None,
            &Path(vec!["Audio".to_owned(), "volume".to_owned()]),
            &[Value::String("music".to_owned())],
        )
        .expect("read a bus");
    assert_eq!(heard, Some(Value::Number(0.25)));
    drop(host);
    assert_eq!(
        queue.take(),
        [
            AudioCommand::Play {
                clip: "audio/pickup.wav".to_owned(),
                volume: 0.8,
                bus: "effects".to_owned(),
            },
            AudioCommand::SetVolume {
                bus: "music".to_owned(),
                volume: 0.25,
            },
        ]
    );
}

/// A runner nobody drains does not grow without end.
#[test]
fn an_undrained_queue_keeps_only_the_newest_requests() {
    let mut queue = Vec::new();
    for index in 0..(super::PENDING_LIMIT + 10) {
        super::enqueue(
            &mut queue,
            AudioCommand::Play {
                clip: format!("audio/{index}.wav"),
                volume: 1.0,
                bus: "effects".to_owned(),
            },
        );
    }
    assert_eq!(queue.len(), super::PENDING_LIMIT);
    assert_eq!(
        queue.first(),
        Some(&AudioCommand::Play {
            clip: "audio/10.wav".to_owned(),
            volume: 1.0,
            bus: "effects".to_owned(),
        }),
        "the oldest requests are the ones dropped"
    );
}

#[test]
fn audio_call_rejects_volume_outside_normalized_range() {
    let mut world = World::default();
    let entity = world.spawn(EntityData::default());
    let input = InputState::default();
    let mut board = Blackboard::new();
    let mut queue = AudioQueue::default();
    let (prefabs, started, mut spawned) = nothing_to_spawn();
    let mut host = WorldHost::new(
        &mut world,
        entity,
        ScriptContext {
            input: &input,
            delta_seconds: 0.0,
            elapsed_seconds: 0.0,
        },
        &mut board,
        crate::HostServices {
            profiles: crate::ProfileSources::none(),
            spawning: spawning(&prefabs, &started, &mut spawned),
            physics: None,
            screen_ui: None,
            aim: None,
            gestures: None,
            camera_pan: None,
            pointer_ray: None,
            random: None,
            saves: None,
            effects: None,
            animations: None,
            audio: &mut queue,
            scenes: None,
            tile_sets: None,
        },
    );
    let error = host
        .call(
            None,
            &Path(vec!["Audio".to_owned(), "play".to_owned()]),
            &[
                Value::String("audio/pickup.wav".to_owned()),
                Value::Number(1.5),
            ],
        )
        .expect_err("volume outside 0..=1 must fail");
    assert!(matches!(
        error,
        RuntimeError::Host(message) if message.contains("between 0 and 1")
    ));
    assert!(queue.commands().is_empty());
}
