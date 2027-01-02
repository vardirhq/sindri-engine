//! Playing a sound, whatever is doing the playing.
//!
//! [`AudioBackend`] is the whole contract; one file per backend behind
//! it. A new platform is a file here and its impl, and nothing that
//! asks for a sound has to learn about it.

use thiserror::Error;

// The backends are gated where they are declared rather than inside each file,
// so a file is either compiled whole or not at all.
//
// The native one is behind `audio` as well as its target, because it is the
// one that links a sound card: a tool that only reads the input state should
// not need ALSA installed to build. `SilentAudioBackend` is always here, so a
// build without the feature still has something that satisfies the boundary.
#[cfg(target_arch = "wasm32")]
mod browser;
mod maybe;
mod mixer;
#[cfg(all(not(target_arch = "wasm32"), feature = "audio"))]
mod native;
mod silent;

#[cfg(test)]
mod tests;

#[cfg(target_arch = "wasm32")]
pub use browser::{BrowserAudioBackend, ClipSource};
pub use maybe::MaybeAudio;
pub use mixer::{AudioMixer, EFFECTS_BUS, MASTER_BUS, MUSIC_BUS, PlayingVoice};
#[cfg(all(not(target_arch = "wasm32"), feature = "audio"))]
pub use native::NativeAudioBackend;
pub use silent::SilentAudioBackend;

/// One decoded asset handed to the platform audio boundary.
///
/// The asset pipeline identifies the container; the device backend owns codec
/// decoding because native Rodio and the browser's Web Audio already implement
/// that work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioClip {
    pub id: String,
    pub bytes: Vec<u8>,
    pub mime_type: &'static str,
}

impl AudioClip {
    #[must_use]
    pub fn new(id: impl Into<String>, bytes: Vec<u8>, mime_type: &'static str) -> Self {
        Self {
            id: id.into(),
            bytes,
            mime_type,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct AudioVoiceId(u64);

impl AudioVoiceId {
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PlaybackMode {
    #[default]
    Once,
    Loop,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaybackSettings {
    pub mode: PlaybackMode,
    pub volume: f32,
    /// How many seconds in it starts, for a voice that keeps time with others:
    /// those given one in the same step start at the same sample, and one whose
    /// clip arrives late comes in where it would have been by then.
    pub from: Option<f32>,
}

impl Default for PlaybackSettings {
    fn default() -> Self {
        Self {
            mode: PlaybackMode::Once,
            volume: 1.0,
            from: None,
        }
    }
}

impl PlaybackSettings {
    #[must_use]
    pub const fn once(volume: f32) -> Self {
        Self {
            mode: PlaybackMode::Once,
            volume,
            from: None,
        }
    }

    #[must_use]
    pub const fn looping(volume: f32) -> Self {
        Self {
            mode: PlaybackMode::Loop,
            volume,
            from: None,
        }
    }

    /// A loop that starts `seconds` in and keeps time with others started so.
    /// It goes round to the clip's beginning, not to where it came in.
    #[must_use]
    pub const fn looping_from(volume: f32, seconds: f32) -> Self {
        Self {
            mode: PlaybackMode::Loop,
            volume,
            from: Some(seconds),
        }
    }
}

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum AudioError {
    #[error("audio clip '{0}' has not been registered")]
    MissingClip(String),
    #[error("browser audio is locked until a keyboard or pointer interaction")]
    Locked,
    #[error("could not initialize audio output: {0}")]
    Output(String),
    #[error("could not decode audio clip '{id}': {message}")]
    Decode { id: String, message: String },
    #[error("browser audio failed: {0}")]
    Browser(String),
}

/// Device-independent audio operations available to gameplay.
///
/// Implementations own voices and encoded clip storage. The engine only names
/// sounds and lifecycle operations, which keeps headless tests free of an audio
/// device and prevents the core simulation crate from learning about CPAL or
/// browser APIs.
pub trait AudioBackend {
    fn register(&mut self, clip: AudioClip) -> Result<(), AudioError>;
    fn play(&mut self, clip: &str, settings: PlaybackSettings) -> Result<AudioVoiceId, AudioError>;
    /// Says a clip will be played soon. Only a backend that waits with getting
    /// it, as a browser does with music, has anything to do.
    fn prepare(&mut self, _clip: &str) {}
    /// Lets every voice played with [`PlaybackSettings::from`] since the last
    /// call be heard, all at once. A host calls it when it has played what one
    /// step asked for.
    fn start_together(&mut self) {}
    fn stop(&mut self, voice: AudioVoiceId);
    /// Changes how loud a voice already playing is, from 0 to 1.
    fn set_volume(&mut self, voice: AudioVoiceId, volume: f32);
    /// Whether a voice is still playing or paused, rather than finished,
    /// stopped or refused: what a mixer keeps track of and what it forgets.
    fn is_active(&self, voice: AudioVoiceId) -> bool;
    fn pause_all(&mut self);
    fn resume_all(&mut self);
    fn stop_all(&mut self);

    /// Called from a real user gesture. Native and silent backends need no
    /// unlock; browsers do, and refusing playback before this is intentional.
    fn unlock(&mut self) -> Result<(), AudioError> {
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum AudioEvent {
    Registered(String),
    Prepared(String),
    Played {
        voice: AudioVoiceId,
        clip: String,
        settings: PlaybackSettings,
    },
    Stopped(AudioVoiceId),
    VolumeSet {
        voice: AudioVoiceId,
        volume: f32,
    },
    PausedAll,
    ResumedAll,
    StoppedAll,
    Unlocked,
}
