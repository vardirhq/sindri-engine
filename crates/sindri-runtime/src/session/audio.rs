//! What a run sounds like: the scene's autoplaying sources, and what the
//! scripts asked to hear.

use sindri_core::World;
use sindri_decay::AudioCommand;
use sindri_platform::{AudioBackend, AudioError, PlaybackSettings};
use sindri_scene::AudioSourceComponent;

use super::Session;
use crate::RuntimeError;

/// Loops that were asked for while a browser would not play yet.
///
/// A title screen asks for its song once, as it opens, and that is before the
/// first tap or key the browser waits for. A single sound that is refused is
/// over and forgotten; a song would be missing for as long as the title stays.
#[derive(Clone, Debug, Default)]
pub(super) struct HeldLoops {
    loops: Vec<AudioCommand>,
    /// Everything is paused, so they wait for that to end as well.
    paused: bool,
}

impl Session {
    pub(super) fn start_autoplay(
        &mut self,
        world: &World,
        audio: &mut dyn AudioBackend,
    ) -> Result<(), RuntimeError> {
        if self.autoplay_started {
            return Ok(());
        }
        for (_, source) in self.components.query::<AudioSourceComponent>(world)? {
            if !source.autoplay {
                continue;
            }
            let settings = if source.looping {
                PlaybackSettings::looping(source.normalized_volume())
            } else {
                PlaybackSettings::once(source.normalized_volume())
            };
            match self.mixer.play(audio, &source.clip, settings, source.bus()) {
                Ok(_) => {}
                Err(AudioError::Locked) => return Ok(()),
                Err(error) => return Err(error.into()),
            }
        }
        self.autoplay_started = true;
        Ok(())
    }

    pub(super) fn flush_audio(&mut self, audio: &mut dyn AudioBackend) -> Result<(), RuntimeError> {
        fn survivable(error: &AudioError) -> bool {
            matches!(error, AudioError::MissingClip(_) | AudioError::Locked)
        }

        let held = if self.held_loops.paused {
            Vec::new()
        } else {
            std::mem::take(&mut self.held_loops.loops)
        };
        let asked_before = held.len();
        let asked = std::mem::take(&mut self.pending_audio);
        for (index, command) in held.into_iter().chain(asked).enumerate() {
            let repeated = matches!(command, AudioCommand::Loop { .. }).then(|| command.clone());
            let played = match command {
                AudioCommand::Play { clip, volume, bus } => {
                    self.mixer
                        .play(audio, &clip, PlaybackSettings::once(volume), &bus)
                }
                AudioCommand::Loop {
                    clip,
                    volume,
                    bus,
                    from,
                } => {
                    let settings = PlaybackSettings {
                        from,
                        ..PlaybackSettings::looping(volume)
                    };
                    self.mixer.play(audio, &clip, settings, &bus)
                }
                AudioCommand::Prepare { clip } => {
                    audio.prepare(&clip);
                    continue;
                }
                AudioCommand::SetVolume { bus, volume } => {
                    self.mixer.set_bus_volume(audio, &bus, volume);
                    continue;
                }
                AudioCommand::StopAll => {
                    self.mixer.stop_all(audio);
                    self.held_loops = HeldLoops::default();
                    continue;
                }
                AudioCommand::PauseAll => {
                    audio.pause_all();
                    self.held_loops.paused = true;
                    continue;
                }
                AudioCommand::ResumeAll => {
                    audio.resume_all();
                    self.held_loops.paused = false;
                    continue;
                }
            };
            match played {
                Ok(_) => {}
                Err(error) if survivable(&error) => {
                    // Said once, and not again each time it is tried.
                    if index >= asked_before {
                        log::warn!("{error}");
                    }
                    if error == AudioError::Locked {
                        self.held_loops.loops.extend(repeated);
                    }
                }
                Err(error) => return Err(error.into()),
            }
        }
        audio.start_together();
        Ok(())
    }

    /// What the scripts and sequences asked to hear since this was last
    /// asked, for a host that plays sound its own way rather than through a
    /// backend this session drives: the editor, with its mixer monitor.
    pub fn take_audio_commands(&mut self) -> Vec<AudioCommand> {
        std::mem::take(&mut self.pending_audio)
    }
}

#[cfg(test)]
mod tests {
    use sindri_core::ComponentSchemaRegistry;
    use sindri_decay::{AudioCommand, ScriptSources};
    use sindri_platform::{
        AudioBackend, AudioClip, AudioError, AudioEvent, AudioVoiceId, PlaybackSettings,
        SilentAudioBackend,
    };

    use super::Session;

    /// A browser's sound, which plays nothing before the first tap.
    struct Browser {
        tapped: bool,
        sound: SilentAudioBackend,
        /// How many voices there were each time some were to start together.
        together: Vec<usize>,
    }

    impl AudioBackend for Browser {
        fn register(&mut self, clip: AudioClip) -> Result<(), AudioError> {
            self.sound.register(clip)
        }
        fn play(
            &mut self,
            clip: &str,
            settings: PlaybackSettings,
        ) -> Result<AudioVoiceId, AudioError> {
            if !self.tapped {
                return Err(AudioError::Locked);
            }
            self.sound.play(clip, settings)
        }
        fn prepare(&mut self, clip: &str) {
            self.sound.prepare(clip);
        }
        fn start_together(&mut self) {
            let played = heard(self).len();
            self.together.push(played);
        }
        fn stop(&mut self, voice: AudioVoiceId) {
            self.sound.stop(voice);
        }
        fn set_volume(&mut self, voice: AudioVoiceId, volume: f32) {
            self.sound.set_volume(voice, volume);
        }
        fn is_active(&self, voice: AudioVoiceId) -> bool {
            self.sound.is_active(voice)
        }
        fn pause_all(&mut self) {
            self.sound.pause_all();
        }
        fn resume_all(&mut self) {
            self.sound.resume_all();
        }
        fn stop_all(&mut self) {
            self.sound.stop_all();
        }
    }

    fn browser() -> Browser {
        let mut sound = SilentAudioBackend::default();
        for id in ["title.ogg", "road.ogg", "step.wav"] {
            sound
                .register(AudioClip::new(id, Vec::new(), "audio/ogg"))
                .expect("registers");
        }
        Browser {
            tapped: false,
            sound,
            together: Vec::new(),
        }
    }

    fn session() -> Session {
        Session::with_sources(ComponentSchemaRegistry::default(), ScriptSources::new())
    }

    fn song(clip: &str) -> AudioCommand {
        AudioCommand::Loop {
            clip: clip.into(),
            volume: 0.5,
            bus: "music".into(),
            from: None,
        }
    }

    fn step(session: &mut Session, browser: &mut Browser, asked: Vec<AudioCommand>) {
        session.pending_audio = asked;
        session.flush_audio(browser).expect("goes on");
    }

    fn heard(browser: &Browser) -> Vec<&str> {
        browser
            .sound
            .events()
            .iter()
            .filter_map(|event| match event {
                AudioEvent::Played { clip, .. } => Some(clip.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_song_asked_for_before_the_first_tap_plays_after_it() {
        let (mut session, mut browser) = (session(), browser());
        let footstep = AudioCommand::Play {
            clip: "step.wav".into(),
            volume: 1.0,
            bus: "effects".into(),
        };
        step(
            &mut session,
            &mut browser,
            vec![song("title.ogg"), footstep],
        );
        step(&mut session, &mut browser, vec![]);
        browser.tapped = true;
        step(&mut session, &mut browser, vec![]);
        step(&mut session, &mut browser, vec![]);
        assert_eq!(heard(&browser), ["title.ogg"], "once, and not the step");
    }

    #[test]
    fn only_the_song_that_was_not_stopped_plays_after_the_tap() {
        let (mut session, mut browser) = (session(), browser());
        step(&mut session, &mut browser, vec![song("title.ogg")]);
        let change = vec![AudioCommand::StopAll, song("road.ogg")];
        step(&mut session, &mut browser, change);
        browser.tapped = true;
        step(&mut session, &mut browser, vec![]);
        assert_eq!(heard(&browser), ["road.ogg"]);
    }

    #[test]
    fn a_song_said_to_be_coming_is_prepared_before_the_tap_too() {
        let (mut session, mut browser) = (session(), browser());
        let clip = "road.ogg".to_owned();
        let coming = vec![AudioCommand::Prepare { clip: clip.clone() }];
        step(&mut session, &mut browser, coming);
        assert_eq!(
            browser.sound.events().last(),
            Some(&AudioEvent::Prepared(clip))
        );
    }

    #[test]
    fn the_parts_of_a_song_start_together_after_the_tap_and_as_far_in() {
        let (mut session, mut browser) = (session(), browser());
        let part = |clip: &str| AudioCommand::Loop {
            clip: clip.into(),
            volume: 0.5,
            bus: clip.into(),
            from: Some(29.5),
        };
        let parts = vec![part("title.ogg"), part("road.ogg")];
        step(&mut session, &mut browser, parts);
        browser.tapped = true;
        step(&mut session, &mut browser, vec![]);
        assert_eq!(browser.together, [0, 2]);
        for event in browser.sound.events() {
            if let AudioEvent::Played { settings, .. } = event {
                assert_eq!(*settings, PlaybackSettings::looping_from(0.5, 29.5));
            }
        }
    }

    #[test]
    fn a_held_song_waits_for_a_pause_to_end() {
        let (mut session, mut browser) = (session(), browser());
        let asked = vec![song("title.ogg"), AudioCommand::PauseAll];
        step(&mut session, &mut browser, asked);
        browser.tapped = true;
        step(&mut session, &mut browser, vec![]);
        assert!(heard(&browser).is_empty());
        step(&mut session, &mut browser, vec![AudioCommand::ResumeAll]);
        step(&mut session, &mut browser, vec![]);
        assert_eq!(heard(&browser), ["title.ogg"]);
    }
}
