//! The desktop backend, over Rodio.

use std::{
    collections::BTreeMap,
    io::Cursor,
    sync::{
        Arc,
        mpsc::{Receiver, TryRecvError, channel},
    },
    thread,
};

use rodio::{Source as _, queue::SourcesQueueOutput};

use super::{AudioBackend, AudioClip, AudioError, AudioVoiceId, PlaybackMode, PlaybackSettings};

type Decoding = rodio::Decoder<Cursor<Arc<[u8]>>>;

pub struct NativeAudioBackend {
    device: rodio::MixerDeviceSink,
    clips: BTreeMap<String, Arc<[u8]>>,
    voices: BTreeMap<AudioVoiceId, rodio::Player>,
    /// Voices that start together, asked for since the last time some did.
    together: Vec<Together>,
    /// Those on their way. A Vorbis clip can only be read from its beginning, so
    /// one that starts well into it is not ready at once, and is waited for
    /// aside rather than by the game.
    coming: Vec<Coming>,
    next_voice: u64,
}

/// A voice that is not heard yet: nothing takes samples from `heard`.
struct Together {
    voice: AudioVoiceId,
    heard: SourcesQueueOutput,
    id: String,
    bytes: Arc<[u8]>,
    settings: PlaybackSettings,
}

struct Coming {
    voices: Vec<AudioVoiceId>,
    ready: Receiver<Vec<Ready>>,
}

/// The same, with its clip read as far as it is to start.
struct Ready {
    asked: Together,
    partway: Result<Decoding, AudioError>,
}

fn open(id: &str, bytes: &Arc<[u8]>) -> Result<Decoding, AudioError> {
    rodio::Decoder::try_from(Cursor::new(Arc::clone(bytes))).map_err(|error| AudioError::Decode {
        id: id.to_owned(),
        message: error.to_string(),
    })
}

/// A clip read `seconds` into it, to the sample, going round if it is shorter.
fn partway(id: &str, bytes: &Arc<[u8]>, seconds: f32) -> Result<Decoding, AudioError> {
    let mut clip = open(id, bytes)?;
    let frames = (f64::from(seconds.max(0.0)) * f64::from(clip.sample_rate().get())).round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let mut left = frames as usize * usize::from(clip.channels().get());
    while left > 0 {
        let read = clip.by_ref().take(left).count();
        if read == left {
            break;
        }
        clip = open(id, bytes)?;
        if read == 0 {
            break;
        }
        left %= read;
    }
    Ok(clip)
}

/// What a voice that starts partway plays: the rest of its clip, and then, for
/// a loop, all of it over and over.
fn fill(player: &rodio::Player, ready: Decoding, asked: &Together) -> Result<(), AudioError> {
    player.append(ready);
    if asked.settings.mode == PlaybackMode::Loop {
        player.append(open(&asked.id, &asked.bytes)?.repeat_infinite());
    }
    Ok(())
}

/// Reads each as far as it is to start, all at once.
fn read_ahead(asked: Vec<Together>) -> Vec<Ready> {
    let reading: Vec<_> = asked
        .into_iter()
        .map(|asked| {
            thread::spawn(move || {
                let from = asked.settings.from.unwrap_or(0.0);
                let partway = partway(&asked.id, &asked.bytes, from);
                Ready { asked, partway }
            })
        })
        .collect();
    reading
        .into_iter()
        .filter_map(|one| one.join().ok())
        .collect()
}

impl NativeAudioBackend {
    pub fn new() -> Result<Self, AudioError> {
        let device = rodio::DeviceSinkBuilder::open_default_sink()
            .map_err(|error| AudioError::Output(error.to_string()))?;
        Ok(Self {
            device,
            clips: BTreeMap::new(),
            voices: BTreeMap::new(),
            together: Vec::new(),
            coming: Vec::new(),
            next_voice: 0,
        })
    }

    fn reap(&mut self) {
        let ended: Vec<_> = self
            .voices
            .keys()
            .filter(|voice| !self.is_active(**voice))
            .copied()
            .collect();
        for voice in ended {
            self.voices.remove(&voice);
        }
    }

    /// Whether a voice has not been given anything to play yet.
    fn is_waiting(&self, voice: AudioVoiceId) -> bool {
        self.together.iter().any(|one| one.voice == voice)
            || self.coming.iter().any(|one| one.voices.contains(&voice))
    }

    /// Connects what has been read, one right after the other: the device asks
    /// for samples every few milliseconds, and this takes microseconds.
    fn connect(&mut self, ready: Vec<Ready>) {
        let mut heard = Vec::with_capacity(ready.len());
        for Ready { asked, partway } in ready {
            // One that was stopped in the meantime is not there any more.
            let Some(player) = self.voices.get(&asked.voice) else {
                continue;
            };
            match partway.and_then(|clip| fill(player, clip, &asked)) {
                Ok(()) => heard.push(asked.heard),
                Err(error) => {
                    log::warn!("{error}");
                    self.voices.remove(&asked.voice);
                }
            }
        }
        for source in heard {
            self.device.mixer().add(source);
        }
    }
}

impl AudioBackend for NativeAudioBackend {
    fn register(&mut self, clip: AudioClip) -> Result<(), AudioError> {
        self.clips.insert(clip.id, clip.bytes.into());
        Ok(())
    }

    fn play(&mut self, clip: &str, settings: PlaybackSettings) -> Result<AudioVoiceId, AudioError> {
        self.reap();
        let bytes = self
            .clips
            .get(clip)
            .cloned()
            .ok_or_else(|| AudioError::MissingClip(clip.to_owned()))?;
        let source = open(clip, &bytes)?;
        let voice = AudioVoiceId(self.next_voice);
        let player = if settings.from.is_some() {
            let (player, heard) = rodio::Player::new();
            self.together.push(Together {
                voice,
                heard,
                id: clip.to_owned(),
                bytes,
                settings,
            });
            player
        } else {
            let player = rodio::Player::connect_new(self.device.mixer());
            match settings.mode {
                PlaybackMode::Once => player.append(source),
                PlaybackMode::Loop => player.append(source.repeat_infinite()),
            }
            player
        };
        player.set_volume(settings.volume.clamp(0.0, 1.0));
        self.next_voice = self.next_voice.wrapping_add(1);
        self.voices.insert(voice, player);
        Ok(voice)
    }

    fn start_together(&mut self) {
        for coming in std::mem::take(&mut self.coming) {
            match coming.ready.try_recv() {
                Ok(ready) => self.connect(ready),
                Err(TryRecvError::Empty) => self.coming.push(coming),
                Err(TryRecvError::Disconnected) => {}
            }
        }
        if self.together.is_empty() {
            return;
        }
        let asked = std::mem::take(&mut self.together);
        if asked
            .iter()
            .all(|one| one.settings.from.unwrap_or(0.0) <= 0.0)
        {
            let ready = asked
                .into_iter()
                .map(|asked| Ready {
                    partway: open(&asked.id, &asked.bytes),
                    asked,
                })
                .collect();
            self.connect(ready);
            return;
        }
        let (done, ready) = channel();
        self.coming.push(Coming {
            voices: asked.iter().map(|one| one.voice).collect(),
            ready,
        });
        thread::spawn(move || {
            let _ = done.send(read_ahead(asked));
        });
    }

    fn stop(&mut self, voice: AudioVoiceId) {
        if let Some(player) = self.voices.remove(&voice) {
            player.stop();
        }
    }

    fn set_volume(&mut self, voice: AudioVoiceId, volume: f32) {
        if let Some(player) = self.voices.get(&voice) {
            player.set_volume(volume.clamp(0.0, 1.0));
        }
    }

    fn is_active(&self, voice: AudioVoiceId) -> bool {
        self.voices
            .get(&voice)
            .is_some_and(|player| !player.empty() || self.is_waiting(voice))
    }

    fn pause_all(&mut self) {
        for voice in self.voices.values() {
            voice.pause();
        }
    }

    fn resume_all(&mut self) {
        for voice in self.voices.values() {
            voice.play();
        }
    }

    fn stop_all(&mut self) {
        for (_, voice) in std::mem::take(&mut self.voices) {
            voice.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{AudioVoiceId, PlaybackSettings, Together, fill, open, partway};

    /// A clip of `frames` samples, no two alike.
    fn counting(frames: u16) -> Arc<[u8]> {
        let mut bytes = Vec::new();
        bytes.extend(b"RIFF");
        bytes.extend((36 + u32::from(frames) * 2).to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        bytes.extend(16_u32.to_le_bytes());
        for field in [1_u16, 1] {
            bytes.extend(field.to_le_bytes());
        }
        bytes.extend(1000_u32.to_le_bytes());
        bytes.extend(2000_u32.to_le_bytes());
        for field in [2_u16, 16] {
            bytes.extend(field.to_le_bytes());
        }
        bytes.extend(b"data");
        bytes.extend((u32::from(frames) * 2).to_le_bytes());
        for sample in 0..frames {
            bytes.extend((sample * 4).to_le_bytes());
        }
        bytes.into()
    }

    #[test]
    fn a_clip_is_read_to_the_sample_it_starts_at_and_goes_round() {
        let bytes = counting(3000);
        let whole: Vec<f32> = open("count", &bytes).unwrap().collect();
        assert_eq!(whole.len(), 3000);
        for (seconds, at) in [(0.0, 0), (1.25, 1250), (2.999, 2999), (4.5, 1500)] {
            let rest: Vec<f32> = partway("count", &bytes, seconds).unwrap().collect();
            assert!(rest == whole[at..], "{seconds} s in");
        }
    }

    #[test]
    fn a_loop_from_partway_goes_on_from_its_beginning_without_a_gap() {
        let bytes = counting(3000);
        let whole: Vec<f32> = open("count", &bytes).unwrap().collect();
        let (player, heard) = rodio::Player::new();
        let (_, nothing) = rodio::Player::new();
        let asked = Together {
            voice: AudioVoiceId(0),
            heard: nothing,
            id: "count".to_owned(),
            bytes: Arc::clone(&bytes),
            settings: PlaybackSettings::looping_from(1.0, 2.0),
        };
        fill(&player, partway("count", &bytes, 2.0).unwrap(), &asked).unwrap();
        let heard: Vec<f32> = heard.take(1000 + 3000 * 2 + 10).collect();
        let wanted: Vec<f32> = whole[2000..]
            .iter()
            .chain(&whole)
            .chain(&whole)
            .chain(&whole[..10])
            .copied()
            .collect();
        let differs = heard
            .iter()
            .zip(&wanted)
            .position(|(heard, wanted)| (heard - wanted).abs() > 1e-5);
        assert_eq!(differs, None);
    }
}
