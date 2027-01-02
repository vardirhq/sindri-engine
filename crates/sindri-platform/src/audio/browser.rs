//! The browser backend, over the Web Audio API.
//!
//! One `AudioContext` plays every voice. Browsers keep it suspended until the
//! person interacts with the page, and iOS Safari only lets it start from
//! *inside* a gesture's own handler, not from a game frame that runs a moment
//! later. So the backend listens for taps, clicks and key presses itself and
//! resumes the context right there. A backend built on one `<audio>` element
//! per sound could never satisfy that: each new element needs a gesture of its
//! own, and a game's sounds start in its frame loop, which is how a phone
//! played the platformer in silence.
//!
//! A decoded minute of music is over twenty megabytes, so a clip can also be
//! registered as a way to get it ([`BrowserAudioBackend::register_late`]). It
//! is fetched and decoded when it is first played, starts as soon as it is
//! there, and is let go of again when others have stopped after it.
//!
//! Voices that keep time with each other ([`PlaybackSettings::from`]) are
//! started at a set time on the context's own clock, which is exact to the
//! sample; one whose clip was late comes in as far on as it should be by then.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    future::Future,
    pin::Pin,
    rc::Rc,
};

use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AudioBuffer, AudioBufferSourceNode, AudioContext, AudioContextState, AudioScheduledSourceNode,
    GainNode,
};

use super::{AudioBackend, AudioClip, AudioError, AudioVoiceId, PlaybackMode, PlaybackSettings};

/// Gets a clip's encoded bytes, each time it is asked.
pub type ClipSource = Rc<dyn Fn() -> Pin<Box<dyn Future<Output = Result<Vec<u8>, String>>>>>;

/// How far a clip's samples have come.
enum Samples {
    /// Not here, and nobody has asked.
    Absent,
    /// On their way, with the voices that start when they arrive.
    Arriving(Vec<Waiting>),
    Ready(AudioBuffer),
}

/// How many stopped clips stay decoded however long they are: a song, and the
/// air of the place it was heard in.
const KEPT_READY: usize = 2;
/// How much may stay decoded beyond that, in bytes: two songs of three minutes.
/// A song can be in several parts that play at once, each of them a clip.
const KEPT_BYTES: u64 = 128 << 20;
/// How far ahead voices that start together are set to start, in seconds: past
/// whatever the context has already asked for.
const AHEAD: f64 = 0.03;

/// A voice that was asked for before its clip was here.
struct Waiting {
    source: AudioBufferSourceNode,
    /// The voice's own, so one stopped in the meantime never starts.
    ended: Rc<Cell<bool>>,
    /// For one that keeps time with others.
    time: Option<InTime>,
}

/// The time that passes for what is playing: it stands still while that is paused.
#[derive(Default)]
struct Clock {
    /// When everything was paused, if it is.
    paused_at: Cell<Option<f64>>,
    /// How long it has been paused in all, before that.
    paused_for: Cell<f64>,
}

impl Clock {
    /// How much has passed by then, at a time on the context's own clock.
    fn at(&self, real: f64) -> f64 {
        self.paused_at.get().unwrap_or(real) - self.paused_for.get()
    }

    fn pause(&self, context: &AudioContext) {
        if self.paused_at.get().is_none() {
            self.paused_at.set(Some(context.current_time()));
        }
    }

    fn resume(&self, context: &AudioContext) {
        if let Some(at) = self.paused_at.take() {
            self.paused_for
                .set(self.paused_for.get() + context.current_time() - at);
        }
    }
}

/// Where in its clip a voice that keeps time with others is.
struct InTime {
    context: AudioContext,
    clock: Rc<Clock>,
    /// How far in it was to start, in seconds.
    from: f64,
    /// When, on the context's clock, and on the one that stands still.
    when: f64,
    began: f64,
}

/// Starts a voice whose samples are here.
fn start(
    source: &AudioBufferSourceNode,
    buffer: &AudioBuffer,
    time: Option<&InTime>,
) -> Result<(), JsValue> {
    source.set_buffer(Some(buffer));
    let Some(time) = time else {
        return source.unchecked_ref::<AudioScheduledSourceNode>().start();
    };
    let now = time.context.current_time();
    let (when, far) = if time.when > now {
        (time.when, time.from)
    } else {
        let when = now + AHEAD;
        (when, time.from + time.clock.at(when) - time.began)
    };
    source.start_with_when_and_grain_offset(
        when,
        far.rem_euclid(buffer.duration().max(f64::MIN_POSITIVE)),
    )
}

struct BrowserClip {
    samples: Rc<RefCell<Samples>>,
    /// Where to get it again, for a clip that comes when it is played.
    source: Option<ClipSource>,
}

impl BrowserClip {
    /// Gets a clip that comes when it is played, unless it is here or coming.
    fn send_for(&self, context: &AudioContext, id: &str) {
        if let Some(source) = &self.source
            && matches!(*self.samples.borrow(), Samples::Absent)
        {
            send_for(context, id, source, &self.samples);
        }
    }

    /// What its samples take, once they are here.
    fn decoded_bytes(&self) -> u64 {
        match &*self.samples.borrow() {
            Samples::Ready(buffer) => {
                u64::from(buffer.length()) * u64::from(buffer.number_of_channels()) * 4
            }
            _ => 0,
        }
    }
}

/// Puts a clip's samples where voices find them, and starts the ones waiting.
fn arrived(samples: &RefCell<Samples>, buffer: Option<AudioBuffer>) {
    let Samples::Arriving(waiting) = samples.replace(Samples::Absent) else {
        return;
    };
    let nobody_waited = waiting.is_empty();
    let mut wanted = nobody_waited;
    for voice in waiting.into_iter().filter(|voice| !voice.ended.get()) {
        let started = buffer
            .as_ref()
            .is_some_and(|buffer| start(&voice.source, buffer, voice.time.as_ref()).is_ok());
        voice.ended.set(!started);
        wanted |= started;
    }
    if let Some(buffer) = buffer
        && wanted
    {
        samples.replace(Samples::Ready(buffer));
    }
}

/// Gets a clip and decodes it, and hands it to [`arrived`] whichever way it went.
fn send_for(context: &AudioContext, id: &str, source: &ClipSource, samples: &Rc<RefCell<Samples>>) {
    samples.replace(Samples::Arriving(Vec::new()));
    let bytes = source();
    let (context, id, samples) = (context.clone(), id.to_owned(), Rc::clone(samples));
    spawn_local(async move {
        let decoded = async {
            let bytes = js_sys::Uint8Array::from(bytes.await?.as_slice()).buffer();
            let decoding = context
                .decode_audio_data(&bytes)
                .map_err(|error| format!("{error:?}"))?;
            JsFuture::from(decoding)
                .await
                .and_then(JsCast::dyn_into::<AudioBuffer>)
                .map_err(|error| format!("{error:?}"))
        };
        let buffer = decoded.await.inspect_err(|error| {
            log::error!("audio clip '{id}' did not arrive: {error}");
        });
        arrived(&samples, buffer.ok());
    });
}

/// The DOM events a browser counts as a person meaning to interact: the ones
/// that may start audio.
const GESTURES: [&str; 5] = ["pointerdown", "pointerup", "touchend", "keydown", "click"];

/// One playing source and the gain it plays through.
struct BrowserVoice {
    clip: String,
    source: AudioBufferSourceNode,
    gain: GainNode,
    ended: Rc<Cell<bool>>,
    /// Owned so the handler lives as long as the voice it reports on.
    _on_ended: Closure<dyn FnMut()>,
}

impl BrowserVoice {
    fn halt(&self) {
        self.source
            .unchecked_ref::<AudioScheduledSourceNode>()
            .set_onended(None);
        let _ = self
            .source
            .unchecked_ref::<AudioScheduledSourceNode>()
            .stop();
        let _ = self.gain.disconnect();
        self.ended.set(true);
    }
}

pub struct BrowserAudioBackend {
    context: Option<AudioContext>,
    clips: BTreeMap<String, BrowserClip>,
    /// The late clips that stopped last, the latest at the end: kept ready, as a
    /// song is often asked for again right after the one that broke it off.
    just_stopped: Vec<String>,
    voices: BTreeMap<AudioVoiceId, BrowserVoice>,
    clock: Rc<Clock>,
    /// When the voices that start together in this step do. One time for all of
    /// them: the context's goes on while they are asked for.
    together: Option<f64>,
    next_voice: u64,
    unlocked: bool,
    /// Resumes the context from inside a gesture; removed when dropped.
    unlock: Option<Closure<dyn FnMut()>>,
}

impl BrowserAudioBackend {
    #[must_use]
    pub fn new() -> Self {
        let context = AudioContext::new().ok();
        let unlock = context.as_ref().map(|context| {
            let context = context.clone();
            let unlock = Closure::<dyn FnMut()>::new(move || {
                if context.state() != AudioContextState::Running {
                    let _ = context.resume();
                    // Older iOS also wants a sound started inside the gesture.
                    if let (Ok(buffer), Ok(source)) = (
                        context.create_buffer(1, 1, 22_050.0),
                        context.create_buffer_source(),
                    ) {
                        source.set_buffer(Some(&buffer));
                        let _ = source.connect_with_audio_node(&context.destination());
                        let _ = source.unchecked_ref::<AudioScheduledSourceNode>().start();
                    }
                }
            });
            if let Some(document) = web_sys::window().and_then(|window| window.document()) {
                for event in GESTURES {
                    let _ = document
                        .add_event_listener_with_callback(event, unlock.as_ref().unchecked_ref());
                }
            }
            unlock
        });
        if context.is_none() {
            log::warn!("this browser has no Web Audio; the game plays silently");
        }
        Self {
            context,
            clips: BTreeMap::new(),
            just_stopped: Vec::new(),
            voices: BTreeMap::new(),
            clock: Rc::default(),
            together: None,
            next_voice: 0,
            unlocked: false,
            unlock,
        }
    }

    /// Forgets voices that have finished, so a footstep every few frames does
    /// not accumulate a source per sound for as long as the game runs.
    fn reap(&mut self) {
        let ended: Vec<AudioVoiceId> = self
            .voices
            .iter()
            .filter(|(_, voice)| voice.ended.get())
            .map(|(id, _)| *id)
            .collect();
        for id in ended {
            if let Some(voice) = self.voices.remove(&id) {
                self.keep_ready(voice.clip);
            }
        }
    }

    /// Registers a clip that is fetched when it is first played, and again if it
    /// is played after it was let go of. For music: long, and heard one at a time.
    pub fn register_late(&mut self, id: impl Into<String>, source: ClipSource) {
        self.clips.insert(
            id.into(),
            BrowserClip {
                samples: Rc::new(RefCell::new(Samples::Absent)),
                source: Some(source),
            },
        );
    }

    fn is_played(&self, clip: &str) -> bool {
        self.voices.values().any(|voice| voice.clip == clip)
    }

    /// A voice of `clip` is gone. If that was the last one, the clip is kept a
    /// while longer.
    fn keep_ready(&mut self, clip: String) {
        let late = self
            .clips
            .get(&clip)
            .is_some_and(|clip| clip.source.is_some());
        if late && !self.is_played(&clip) {
            self.just_stopped.retain(|kept| *kept != clip);
            self.just_stopped.push(clip);
        }
    }

    /// Lets go of the clips that stopped longest ago. Called once something else
    /// plays, and not as they stop: when a fight is over its song stops first,
    /// and then the one that was playing before it is asked for again.
    fn let_go(&mut self) {
        let mut stopped = std::mem::take(&mut self.just_stopped);
        stopped.retain(|clip| !self.is_played(clip));
        let mut bytes = 0;
        let mut kept = 0;
        for clip in stopped.iter().rev() {
            if let Some(clip) = self.clips.get(clip) {
                bytes += clip.decoded_bytes();
            }
            if kept >= KEPT_READY && bytes > KEPT_BYTES {
                break;
            }
            kept += 1;
        }
        for clip in stopped.drain(..stopped.len() - kept) {
            if let Some(clip) = self.clips.get(&clip)
                && matches!(*clip.samples.borrow(), Samples::Ready(_))
            {
                clip.samples.replace(Samples::Absent);
            }
        }
        self.just_stopped = stopped;
    }
}

impl Default for BrowserAudioBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for BrowserAudioBackend {
    fn drop(&mut self) {
        if let (Some(unlock), Some(document)) = (
            &self.unlock,
            web_sys::window().and_then(|window| window.document()),
        ) {
            for event in GESTURES {
                let _ = document
                    .remove_event_listener_with_callback(event, unlock.as_ref().unchecked_ref());
            }
        }
        if let Some(context) = &self.context {
            let _ = context.close();
        }
    }
}

impl AudioBackend for BrowserAudioBackend {
    fn register(&mut self, clip: AudioClip) -> Result<(), AudioError> {
        let samples = Rc::new(RefCell::new(Samples::Arriving(Vec::new())));
        // Without Web Audio the clip is kept as never-decoded, so the game
        // loads and plays on in silence rather than refusing to start.
        if let Some(context) = &self.context {
            let bytes = js_sys::Uint8Array::from(clip.bytes.as_slice()).buffer();
            let slot = Rc::clone(&samples);
            let on_decoded = Closure::once(move |buffer: JsValue| {
                arrived(&slot, buffer.dyn_into::<AudioBuffer>().ok());
            });
            let id = clip.id.clone();
            let slot = Rc::clone(&samples);
            let on_failed = Closure::once(move |error: JsValue| {
                arrived(&slot, None);
                log::error!("audio clip '{id}' could not be decoded: {error:?}");
            });
            // The promise's own handlers, so a refused clip is reported once
            // rather than also surfacing as an unhandled rejection.
            let decoding = context.decode_audio_data(&bytes).map_err(|error| {
                AudioError::Browser(format!("could not decode audio: {error:?}"))
            })?;
            let _ = decoding.then2(&on_decoded, &on_failed);
            on_decoded.forget();
            on_failed.forget();
        }
        self.clips.insert(
            clip.id,
            BrowserClip {
                samples,
                source: None,
            },
        );
        Ok(())
    }

    fn play(&mut self, clip: &str, settings: PlaybackSettings) -> Result<AudioVoiceId, AudioError> {
        self.reap();
        let context = self.context.as_ref().ok_or(AudioError::Locked)?;
        let known = self
            .clips
            .get(clip)
            .ok_or_else(|| AudioError::MissingClip(clip.to_owned()))?;
        // Sent for even while the context is locked: the tap that unlocks it
        // then finds the song already here.
        known.send_for(context, clip);
        // A sound asked for while the context is still suspended would start
        // late, in a burst with every other one, the moment a tap resumed it.
        if !self.unlocked || context.state() != AudioContextState::Running {
            return Err(AudioError::Locked);
        }
        let mut samples = known.samples.borrow_mut();
        // A short sound still decoding is as good as missing: it would be heard
        // late. A loop, and a clip that comes when it is played, wait for it.
        if known.source.is_none()
            && settings.mode == PlaybackMode::Once
            && !matches!(*samples, Samples::Ready(_))
        {
            return Err(AudioError::MissingClip(clip.to_owned()));
        }
        let failed = |error: JsValue| AudioError::Browser(format!("could not play: {error:?}"));
        let source = context.create_buffer_source().map_err(failed)?;
        let gain = context.create_gain().map_err(failed)?;
        source.set_loop(settings.mode == PlaybackMode::Loop);
        gain.gain().set_value(settings.volume.clamp(0.0, 1.0));
        source.connect_with_audio_node(&gain).map_err(failed)?;
        gain.connect_with_audio_node(&context.destination())
            .map_err(failed)?;
        let ended = Rc::new(Cell::new(false));
        let finished = Rc::clone(&ended);
        let on_ended = Closure::<dyn FnMut()>::new(move || finished.set(true));
        source
            .unchecked_ref::<AudioScheduledSourceNode>()
            .set_onended(Some(on_ended.as_ref().unchecked_ref()));
        let together = &mut self.together;
        let time = settings.from.map(|from| {
            let when = *together.get_or_insert_with(|| context.current_time() + AHEAD);
            InTime {
                context: context.clone(),
                clock: Rc::clone(&self.clock),
                from: f64::from(from),
                when,
                began: self.clock.at(when),
            }
        });
        match &mut *samples {
            Samples::Ready(buffer) => {
                start(&source, buffer, time.as_ref()).map_err(failed)?;
            }
            Samples::Arriving(waiting) => waiting.push(Waiting {
                source: source.clone(),
                ended: Rc::clone(&ended),
                time,
            }),
            Samples::Absent => return Err(AudioError::MissingClip(clip.to_owned())),
        }
        drop(samples);
        let voice = AudioVoiceId(self.next_voice);
        self.next_voice = self.next_voice.wrapping_add(1);
        self.voices.insert(
            voice,
            BrowserVoice {
                clip: clip.to_owned(),
                source,
                gain,
                ended,
                _on_ended: on_ended,
            },
        );
        self.let_go();
        Ok(voice)
    }

    fn prepare(&mut self, clip: &str) {
        if let (Some(context), Some(known)) = (&self.context, self.clips.get(clip)) {
            known.send_for(context, clip);
            // As good as one that has just stopped: it stays until others have.
            self.keep_ready(clip.to_owned());
        }
    }

    fn start_together(&mut self) {
        self.together = None;
    }

    fn stop(&mut self, voice: AudioVoiceId) {
        if let Some(voice) = self.voices.remove(&voice) {
            voice.halt();
            self.keep_ready(voice.clip);
        }
    }

    fn set_volume(&mut self, voice: AudioVoiceId, volume: f32) {
        if let Some(voice) = self.voices.get(&voice) {
            voice.gain.gain().set_value(volume.clamp(0.0, 1.0));
        }
    }

    fn is_active(&self, voice: AudioVoiceId) -> bool {
        self.voices
            .get(&voice)
            .is_some_and(|voice| !voice.ended.get())
    }

    // A buffer source cannot pause, but at a playback rate of zero it holds
    // its place, and a sound started while others are paused still plays —
    // what pausing every element did before.
    fn pause_all(&mut self) {
        if let Some(context) = &self.context {
            self.clock.pause(context);
        }
        for voice in self.voices.values() {
            voice.source.playback_rate().set_value(0.0);
        }
    }

    fn resume_all(&mut self) {
        if let Some(context) = &self.context {
            self.clock.resume(context);
        }
        for voice in self.voices.values() {
            voice.source.playback_rate().set_value(1.0);
        }
    }

    fn stop_all(&mut self) {
        for (_, voice) in std::mem::take(&mut self.voices) {
            voice.halt();
            self.keep_ready(voice.clip);
        }
    }

    fn unlock(&mut self) -> Result<(), AudioError> {
        self.unlocked = true;
        if let Some(context) = &self.context
            && context.state() != AudioContextState::Running
        {
            let _ = context.resume();
        }
        Ok(())
    }
}
