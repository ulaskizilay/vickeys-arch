//! Low-latency audio output built on cpal.
//!
//! Built-in packs are rendered at the output device sample rate, so the mixer
//! only has to sum pre-rendered `f32` buffers. Voices are started from key
//! events through a bounded channel; the audio callback never allocates.

use crate::keys::KeyInfo;
use crate::soundpack::SoundPack;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, RwLock};
use thiserror::Error;

/// Maximum number of simultaneously mixed key voices.
const MAX_VOICES: usize = 48;
/// Maximum queued key events while the audio callback is busy.
const ACTION_QUEUE: usize = 256;

/// An output device available for key sounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputDevice {
    /// Stable cpal device identifier (`alsa:default`, …).
    pub id: String,
    /// Human-readable name.
    pub name: String,
    /// Default sample rate, when it could be queried.
    pub sample_rate: Option<u32>,
    /// Default channel count, when it could be queried.
    pub channels: Option<u16>,
}

impl OutputDevice {
    /// Short technical summary for the UI.
    #[must_use]
    pub fn detail(&self) -> String {
        match (self.sample_rate, self.channels) {
            (Some(rate), Some(channels)) => {
                format!("{} Hz, {channels} kanal", rate)
            }
            _ => "sistem varsayılanı".to_string(),
        }
    }
}

/// Audio engine errors.
#[derive(Debug, Error)]
pub enum AudioError {
    #[error("ses çıktısı aygıtı bulunamadı")]
    NoOutputDevice,
    #[error("ses aygıtı bulunamadı: {0}")]
    UnknownDevice(String),
    #[error("ses aygıtı hatası: {0}")]
    Cpal(#[from] cpal::Error),
}

/// Lists output devices that can play key sounds.
pub fn output_devices() -> Result<Vec<OutputDevice>, AudioError> {
    let host = cpal::default_host();
    let mut devices = Vec::new();
    for device in host.devices()?.filter(DeviceTrait::supports_output) {
        let Ok(id) = device.id() else {
            continue;
        };
        let name = device
            .description()
            .map(|description| description.name().to_string())
            .unwrap_or_else(|_| device.to_string());
        let config = device.default_output_config().ok();
        devices.push(OutputDevice {
            id: id.to_string(),
            name,
            sample_rate: config
                .as_ref()
                .map(cpal::SupportedStreamConfig::sample_rate),
            channels: config.as_ref().map(cpal::SupportedStreamConfig::channels),
        });
    }
    if devices.is_empty() {
        return Err(AudioError::NoOutputDevice);
    }
    Ok(devices)
}

/// Running output stream plus the handle used to play sounds.
pub struct AudioEngine {
    _stream: cpal::Stream,
    handle: PlaybackHandle,
    device: OutputDevice,
    sample_rate: u32,
    channels: u16,
}

impl AudioEngine {
    /// Opens an output stream and prepares the mixer.
    pub fn start(device_id: Option<&str>, volume: u8, enabled: bool) -> Result<Self, AudioError> {
        let host = cpal::default_host();
        let device = match device_id {
            Some(id) => {
                let parsed = id
                    .parse()
                    .map_err(|_| AudioError::UnknownDevice(id.to_string()))?;
                host.device_by_id(&parsed)
                    .ok_or_else(|| AudioError::UnknownDevice(id.to_string()))?
            }
            None => host
                .default_output_device()
                .ok_or(AudioError::NoOutputDevice)?,
        };

        let supported = device.default_output_config()?;
        let sample_format = supported.sample_format();
        let config = supported.config();
        let sample_rate = config.sample_rate;
        let channels = config.channels;

        let (sender, receiver) = sync_channel::<Action>(ACTION_QUEUE);
        let volume_shared = Arc::new(AtomicU32::new(volume_to_bits(volume)));
        let enabled_shared = Arc::new(AtomicBool::new(enabled));
        let mixer = Mixer::new(
            receiver,
            Arc::clone(&volume_shared),
            Arc::clone(&enabled_shared),
        );

        let stream = match sample_format {
            SampleFormat::F32 => build_stream::<f32>(&device, config, mixer)?,
            SampleFormat::F64 => build_stream::<f64>(&device, config, mixer)?,
            SampleFormat::I8 => build_stream::<i8>(&device, config, mixer)?,
            SampleFormat::I16 => build_stream::<i16>(&device, config, mixer)?,
            SampleFormat::I32 => build_stream::<i32>(&device, config, mixer)?,
            SampleFormat::I64 => build_stream::<i64>(&device, config, mixer)?,
            SampleFormat::U8 => build_stream::<u8>(&device, config, mixer)?,
            SampleFormat::U16 => build_stream::<u16>(&device, config, mixer)?,
            SampleFormat::U32 => build_stream::<u32>(&device, config, mixer)?,
            SampleFormat::U64 => build_stream::<u64>(&device, config, mixer)?,
            other => {
                return Err(AudioError::UnknownDevice(format!(
                    "desteklenmeyen örnek biçimi: {other}"
                )))
            }
        };
        stream.play()?;

        let output = OutputDevice {
            id: device
                .id()
                .map(|id| id.to_string())
                .unwrap_or_else(|_| "varsayılan".to_string()),
            name: device
                .description()
                .map(|description| description.name().to_string())
                .unwrap_or_else(|_| device.to_string()),
            sample_rate: Some(sample_rate),
            channels: Some(channels),
        };

        let handle = PlaybackHandle {
            actions: sender,
            pack: Arc::new(RwLock::new(None)),
            enabled: enabled_shared,
            release: Arc::new(AtomicBool::new(true)),
            volume: volume_shared,
            rng: Arc::new(Mutex::new(0x9E37_79B9)),
            failed: Arc::new(AtomicBool::new(false)),
        };

        Ok(Self {
            _stream: stream,
            handle,
            device: output,
            sample_rate,
            channels,
        })
    }

    /// Clonable handle used by the key listener and UI.
    #[must_use]
    pub fn handle(&self) -> PlaybackHandle {
        self.handle.clone()
    }

    /// Output device the stream is running on.
    #[must_use]
    pub fn device(&self) -> &OutputDevice {
        &self.device
    }

    /// Actual stream sample rate.
    #[must_use]
    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Actual stream channel count.
    #[must_use]
    pub const fn channels(&self) -> u16 {
        self.channels
    }
}

/// Starts a voice for every captured key. Cheap to clone.
#[derive(Clone)]
pub struct PlaybackHandle {
    actions: SyncSender<Action>,
    pack: Arc<RwLock<Option<Arc<SoundPack>>>>,
    enabled: Arc<AtomicBool>,
    release: Arc<AtomicBool>,
    volume: Arc<AtomicU32>,
    rng: Arc<Mutex<u32>>,
    failed: Arc<AtomicBool>,
}

impl PlaybackHandle {
    /// Replaces the active sound pack.
    pub fn set_pack(&self, pack: SoundPack) {
        *write_lock(&self.pack) = Some(Arc::new(pack));
    }

    /// Enables or disables key sounds without stopping the stream.
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
    }

    /// Whether key sounds are enabled.
    #[must_use]
    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    /// Enables playing second timing segments on key release.
    pub fn set_release_sounds(&self, enabled: bool) {
        self.release.store(enabled, Ordering::Relaxed);
    }

    /// Sets output volume (`0..=100`).
    pub fn set_volume(&self, volume: u8) {
        self.volume.store(volume_to_bits(volume), Ordering::Relaxed);
    }

    /// Plays the press or release sound for `key`.
    pub fn play(&self, key: &KeyInfo, pressed: bool) {
        if !self.enabled() {
            return;
        }
        self.enqueue(key, pressed, false);
    }

    /// Plays a preview voice even when key sounds are disabled.
    pub fn preview(&self, key: &KeyInfo, pressed: bool) {
        self.enqueue(key, pressed, true);
    }

    fn enqueue(&self, key: &KeyInfo, pressed: bool, preview: bool) {
        if !pressed && !self.release.load(Ordering::Relaxed) {
            return;
        }
        let pack = read_lock(&self.pack).clone();
        let Some(pack) = pack else {
            return;
        };
        let Some(voices) = pack.voices(key, pressed) else {
            return;
        };
        let Some(data) = pick_voice(voices, &self.rng) else {
            return;
        };
        match self.actions.try_send(Action { data, preview }) {
            Ok(()) | Err(TrySendError::Full(_)) => {}
            Err(TrySendError::Disconnected(_)) => {
                if !self.failed.swap(true, Ordering::Relaxed) {
                    eprintln!("vickeys: ses akışı kapandı, tuş sesleri çalınamıyor");
                }
            }
        }
    }
}

fn volume_to_bits(volume: u8) -> u32 {
    (f32::from(volume.min(100)) / 100.0).to_bits()
}

fn pick_voice(voices: &[Arc<[f32]>], rng: &Mutex<u32>) -> Option<Arc<[f32]>> {
    if voices.is_empty() {
        return None;
    }
    let mut state = rng.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut value = *state;
    value ^= value << 13;
    value ^= value >> 17;
    value ^= value << 5;
    *state = value;
    let index = (value as usize) % voices.len();
    Some(Arc::clone(&voices[index]))
}

fn read_lock<T>(lock: &RwLock<T>) -> std::sync::RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn write_lock<T>(lock: &RwLock<T>) -> std::sync::RwLockWriteGuard<'_, T> {
    lock.write()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

// ---------------------------------------------------------------------------
// Mixer
// ---------------------------------------------------------------------------

struct Action {
    data: Arc<[f32]>,
    preview: bool,
}

struct Voice {
    action: Action,
    position: usize,
}

struct Mixer {
    receiver: Receiver<Action>,
    voices: [Option<Voice>; MAX_VOICES],
    volume: Arc<AtomicU32>,
    enabled: Arc<AtomicBool>,
}

impl Mixer {
    fn new(receiver: Receiver<Action>, volume: Arc<AtomicU32>, enabled: Arc<AtomicBool>) -> Self {
        Self {
            receiver,
            voices: std::array::from_fn(|_| None),
            volume,
            enabled,
        }
    }

    fn render<T>(&mut self, output: &mut [T], channels: usize)
    where
        T: SizedSample + FromSample<f32>,
    {
        self.drain_actions();
        let enabled = self.enabled.load(Ordering::Relaxed);
        let gain = f32::from_bits(self.volume.load(Ordering::Relaxed));

        for frame in output.chunks_mut(channels) {
            let mut mix = 0.0f32;
            for index in 0..MAX_VOICES {
                if let Some(voice) = &mut self.voices[index] {
                    if let Some(sample) = voice.action.data.get(voice.position) {
                        if enabled || voice.action.preview {
                            mix += *sample;
                        }
                        voice.position += 1;
                    }
                    if voice.position >= voice.action.data.len() {
                        self.voices[index] = None;
                    }
                }
            }
            let value = T::from_sample((mix * gain).clamp(-1.0, 1.0));
            for sample in frame {
                *sample = value;
            }
        }
    }

    fn drain_actions(&mut self) {
        while let Ok(action) = self.receiver.try_recv() {
            self.start_voice(action);
        }
    }

    fn start_voice(&mut self, action: Action) {
        if let Some(slot) = self.voices.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(Voice {
                action,
                position: 0,
            });
            return;
        }
        let slot = self
            .voices
            .iter_mut()
            .max_by_key(|slot| slot.as_ref().map_or(0, |voice| voice.position));
        if let Some(slot) = slot {
            *slot = Some(Voice {
                action,
                position: 0,
            });
        }
    }
}

fn build_stream<T>(
    device: &cpal::Device,
    config: StreamConfig,
    mut mixer: Mixer,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = usize::from(config.channels);
    device.build_output_stream::<T, _, _>(
        config,
        move |output: &mut [T], _: &cpal::OutputCallbackInfo| {
            mixer.render(output, channels);
        },
        |error| eprintln!("vickeys: ses akışı hatası: {error}"),
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mixer(enabled: bool, volume: u8) -> (SyncSender<Action>, Mixer) {
        let (sender, receiver) = sync_channel(4);
        let mixer = Mixer::new(
            receiver,
            Arc::new(AtomicU32::new(volume_to_bits(volume))),
            Arc::new(AtomicBool::new(enabled)),
        );
        (sender, mixer)
    }

    #[test]
    fn mixes_queued_voices_into_every_channel() {
        let (sender, mut mixer) = mixer(true, 100);
        sender
            .send(Action {
                data: Arc::from(vec![0.5f32, -0.5]),
                preview: false,
            })
            .expect("send");
        let mut output = [0.0f32; 8];
        mixer.render(&mut output, 2);
        assert!((output[0] - 0.5).abs() < 1.0e-6);
        assert!((output[1] - 0.5).abs() < 1.0e-6);
        assert!((output[2] + 0.5).abs() < 1.0e-6);
        assert_eq!(output[4], 0.0);
    }

    #[test]
    fn disabled_engine_renders_silence_and_voices_finish() {
        let (sender, mut mixer) = mixer(false, 100);
        sender
            .send(Action {
                data: Arc::from(vec![1.0f32; 4]),
                preview: false,
            })
            .expect("send");
        let mut output = [0.0f32; 8];
        mixer.render(&mut output, 1);
        assert!(output.iter().all(|sample| *sample == 0.0));
        assert!(mixer.voices.iter().all(Option::is_none));
    }

    #[test]
    fn clamps_mixed_output() {
        let (sender, mut mixer) = mixer(true, 100);
        for _ in 0..4 {
            sender
                .send(Action {
                    data: Arc::from(vec![1.0f32; 4]),
                    preview: false,
                })
                .expect("send");
        }
        let mut output = [0.0f32; 4];
        mixer.render(&mut output, 1);
        assert!(output.iter().all(|sample| *sample == 1.0));
    }

    #[test]
    fn preview_bypasses_the_disabled_flag() {
        let (sender, receiver) = sync_channel(4);
        let pack = crate::soundpack::SoundPack::builtin(crate::synth::SwitchKind::Blue, 8_000);
        let handle = PlaybackHandle {
            actions: sender,
            pack: Arc::new(RwLock::new(Some(Arc::new(pack)))),
            enabled: Arc::new(AtomicBool::new(false)),
            release: Arc::new(AtomicBool::new(true)),
            volume: Arc::new(AtomicU32::new(volume_to_bits(70))),
            rng: Arc::new(Mutex::new(0x1234_5678)),
            failed: Arc::new(AtomicBool::new(false)),
        };
        let key = crate::keys::key_info(evdev::KeyCode::KEY_A.code()).expect("KeyA");

        handle.play(key, true);
        assert!(
            receiver.try_recv().is_err(),
            "disabled handle played a voice"
        );

        handle.preview(key, true);
        let mut mixer = Mixer::new(receiver, handle.volume.clone(), handle.enabled.clone());
        let mut output = [0.0f32; 1024];
        mixer.render(&mut output, 1);
        assert!(output.iter().any(|sample| sample.abs() > 0.001));
    }
}
