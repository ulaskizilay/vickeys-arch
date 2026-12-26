//! Procedural mechanical switch sound synthesis.
//!
//! Every built-in pack is generated from noise bursts shaped by resonant
//! filters and short exponential envelopes. No audio files are bundled, so the
//! binaries stay small and every variant is reproducible from its seed.

use crate::keys::KeyCategory;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;
use std::sync::Arc;

/// Number of random variants rendered per key group.
pub const VARIANTS: usize = 4;

/// Synthesized switch families.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SwitchKind {
    Blue,
    Brown,
    Red,
    Topre,
}

impl SwitchKind {
    /// All built-in switch families in display order.
    pub const ALL: [Self; 4] = [Self::Blue, Self::Brown, Self::Red, Self::Topre];

    /// Stable identifier used in the settings file.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Blue => "blue",
            Self::Brown => "brown",
            Self::Red => "red",
            Self::Topre => "topre",
        }
    }

    /// Human-readable Turkish label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Blue => "Mavi switch (clicky)",
            Self::Brown => "Kahverengi switch (tactile)",
            Self::Red => "Kırmızı switch (linear)",
            Self::Topre => "Topre (derin thock)",
        }
    }

    /// Parses [`SwitchKind::id`].
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "blue" => Some(Self::Blue),
            "brown" => Some(Self::Brown),
            "red" => Some(Self::Red),
            "topre" => Some(Self::Topre),
            _ => None,
        }
    }

    const fn character(self) -> Character {
        match self {
            Self::Blue => Character {
                body: 1350.0,
                body_q: 2.2,
                knock: 3200.0,
                knock_q: 3.0,
                click: 0.9,
                click_freq: 3800.0,
                decay: 0.045,
                thump: 0.32,
                thump_freq: 150.0,
                gain: 1.0,
            },
            Self::Brown => Character {
                body: 1100.0,
                body_q: 1.6,
                knock: 2400.0,
                knock_q: 2.2,
                click: 0.35,
                click_freq: 2800.0,
                decay: 0.06,
                thump: 0.45,
                thump_freq: 135.0,
                gain: 1.0,
            },
            Self::Red => Character {
                body: 900.0,
                body_q: 1.4,
                knock: 1900.0,
                knock_q: 1.8,
                click: 0.12,
                click_freq: 2200.0,
                decay: 0.07,
                thump: 0.55,
                thump_freq: 120.0,
                gain: 1.05,
            },
            Self::Topre => Character {
                body: 620.0,
                body_q: 1.2,
                knock: 1500.0,
                knock_q: 1.5,
                click: 0.06,
                click_freq: 1800.0,
                decay: 0.09,
                thump: 0.7,
                thump_freq: 100.0,
                gain: 1.1,
            },
        }
    }
}

/// Sound groups rendered for every synthesized pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum SoundProfile {
    Generic = 0,
    Space = 1,
    Enter = 2,
    Backspace = 3,
    Modifier = 4,
    Numpad = 5,
}

/// Number of [`SoundProfile`] variants.
pub const PROFILE_COUNT: usize = 6;

impl KeyCategory {
    /// Sound group a physical key belongs to.
    #[must_use]
    pub const fn profile(self) -> SoundProfile {
        match self {
            Self::Space => SoundProfile::Space,
            Self::Enter => SoundProfile::Enter,
            Self::Backspace => SoundProfile::Backspace,
            Self::Modifier | Self::Tab | Self::Escape => SoundProfile::Modifier,
            Self::Numpad => SoundProfile::Numpad,
            _ => SoundProfile::Generic,
        }
    }
}

/// Rendered built-in sound set at the output device sample rate.
pub struct SynthPack {
    kind: SwitchKind,
    press: [Vec<Arc<[f32]>>; PROFILE_COUNT],
    release: [Vec<Arc<[f32]>>; PROFILE_COUNT],
}

impl SynthPack {
    /// Renders every profile and variant for `kind` at `sample_rate`.
    #[must_use]
    pub fn render(kind: SwitchKind, sample_rate: u32) -> Self {
        let sample_rate = sample_rate.max(8_000);
        let press = std::array::from_fn(|profile| {
            (0..VARIANTS)
                .map(|variant| Arc::from(render_voice(kind, profile, variant, sample_rate, true)))
                .collect()
        });
        let release = std::array::from_fn(|profile| {
            (0..VARIANTS)
                .map(|variant| Arc::from(render_voice(kind, profile, variant, sample_rate, false)))
                .collect()
        });
        Self {
            kind,
            press,
            release,
        }
    }

    /// Switch family this pack was rendered from.
    #[must_use]
    pub const fn kind(&self) -> SwitchKind {
        self.kind
    }

    /// Press variants for `profile`.
    #[must_use]
    pub fn press(&self, profile: SoundProfile) -> &[Arc<[f32]>] {
        &self.press[profile as usize]
    }

    /// Release variants for `profile`.
    #[must_use]
    pub fn release(&self, profile: SoundProfile) -> &[Arc<[f32]>] {
        &self.release[profile as usize]
    }

    pub(crate) fn press_by_index(&self, index: usize) -> &[Arc<[f32]>] {
        &self.press[index]
    }

    pub(crate) fn release_by_index(&self, index: usize) -> &[Arc<[f32]>] {
        &self.release[index]
    }
}

// ---------------------------------------------------------------------------
// Synthesis
// ---------------------------------------------------------------------------

struct Character {
    body: f32,
    body_q: f32,
    knock: f32,
    knock_q: f32,
    click: f32,
    click_freq: f32,
    decay: f32,
    thump: f32,
    thump_freq: f32,
    gain: f32,
}

struct ProfileParams {
    body_mul: f32,
    knock_mul: f32,
    decay_mul: f32,
    gain: f32,
}

impl SoundProfile {
    const fn params(self) -> ProfileParams {
        match self {
            Self::Generic => ProfileParams {
                body_mul: 1.0,
                knock_mul: 1.0,
                decay_mul: 1.0,
                gain: 1.0,
            },
            Self::Space => ProfileParams {
                body_mul: 0.55,
                knock_mul: 0.6,
                decay_mul: 1.9,
                gain: 0.95,
            },
            Self::Enter => ProfileParams {
                body_mul: 0.72,
                knock_mul: 0.85,
                decay_mul: 1.35,
                gain: 1.0,
            },
            Self::Backspace => ProfileParams {
                body_mul: 0.95,
                knock_mul: 1.15,
                decay_mul: 0.78,
                gain: 0.85,
            },
            Self::Modifier => ProfileParams {
                body_mul: 1.05,
                knock_mul: 1.25,
                decay_mul: 0.6,
                gain: 0.6,
            },
            Self::Numpad => ProfileParams {
                body_mul: 0.9,
                knock_mul: 1.0,
                decay_mul: 0.85,
                gain: 0.9,
            },
        }
    }
}

fn render_voice(
    kind: SwitchKind,
    profile: usize,
    variant: usize,
    sample_rate: u32,
    pressed: bool,
) -> Vec<f32> {
    let character = kind.character();
    let params = SoundProfile::params_for_index(profile);
    let seed = (kind as u32 + 1)
        .wrapping_mul(1_000_003)
        .wrapping_add((profile as u32).wrapping_mul(7_919))
        .wrapping_add((variant as u32).wrapping_mul(104_729));
    let mut rng = Rng::new(seed);

    let pitch = 1.0 + rng.bipolar() * 0.04;
    let decay = character.decay * params.decay_mul * (1.0 + rng.bipolar() * 0.1);
    let click_gain = character.click * (1.0 + rng.bipolar() * 0.12);
    let sr = sample_rate as f32;

    let duration = if pressed {
        (decay * 7.0).clamp(0.05, 0.7)
    } else {
        0.05
    };
    let len = (duration * sr) as usize;
    let mut output = vec![0.0f32; len.max(32)];

    let body_freq = (character.body * params.body_mul * pitch).clamp(80.0, sr * 0.45);
    let knock_freq = (character.knock * params.knock_mul * pitch).clamp(120.0, sr * 0.45);
    let mut body = Biquad::bandpass(body_freq, character.body_q, sample_rate);
    let mut knock = Biquad::bandpass(knock_freq, character.knock_q, sample_rate);
    let mut previous_noise = 0.0f32;
    let mut phase = 0.0f32;
    let thump_freq = character.thump_freq * pitch;

    for (index, sample) in output.iter_mut().enumerate() {
        let t = index as f32 / sr;
        let noise = rng.bipolar();
        let excitation = noise * (-t / 0.003).exp();
        let high = noise - previous_noise;
        previous_noise = noise;

        let body_sample = body.process(excitation);
        let knock_sample = knock.process(excitation);
        let click_env = (-t / 0.0022).exp();
        let click = if pressed {
            high * click_env * click_gain
                + (TAU * character.click_freq * pitch * t).sin() * click_env * click_gain * 0.25
        } else {
            high * click_env * click_gain * 0.35
        };

        phase += TAU * thump_freq / sr;
        let thump_env = (-t / 0.035).exp();
        let thump = phase.sin() * thump_env * character.thump * params.gain * 0.35;

        let envelope = (-t / decay).exp();
        let attack = (t / 0.0012).min(1.0);
        let body_mix = body_sample * envelope * attack;
        let knock_mix = knock_sample * envelope * 0.35 * attack;
        *sample = body_mix + knock_mix + click * attack + thump;
    }

    // Fade out the tail so the buffer never ends on a step.
    let fade_len = ((duration * 0.05 * sr) as usize).clamp(16, output.len() / 3);
    let fade_start = output.len().saturating_sub(fade_len);
    for (offset, sample) in output[fade_start..].iter_mut().enumerate() {
        let gain = 1.0 - offset as f32 / fade_len as f32;
        *sample *= gain;
    }

    let peak = output
        .iter()
        .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
    if peak > 1.0e-6 {
        let amplitude = if pressed {
            0.9 * character.gain * params.gain
        } else {
            0.4 * character.gain * params.gain
        };
        let scale = amplitude / peak;
        for sample in &mut output {
            *sample *= scale;
        }
    }
    output
}

impl SoundProfile {
    fn params_for_index(index: usize) -> ProfileParams {
        match index {
            0 => SoundProfile::Generic.params(),
            1 => SoundProfile::Space.params(),
            2 => SoundProfile::Enter.params(),
            3 => SoundProfile::Backspace.params(),
            4 => SoundProfile::Modifier.params(),
            _ => SoundProfile::Numpad.params(),
        }
    }
}

/// Transposed direct-form II biquad used as a resonant band-pass.
struct Biquad {
    b0: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn bandpass(freq: f32, q: f32, sample_rate: u32) -> Self {
        let w0 = TAU * freq / sample_rate as f32;
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b2: -alpha / a0,
            a1: -2.0 * w0.cos() / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let output = self.b0 * input + self.z1;
        self.z1 = -self.a1 * output + self.z2;
        self.z2 = self.b2 * input - self.a2 * output;
        output
    }
}

struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }

    fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    fn unit(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / 16_777_216.0
    }

    fn bipolar(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_audible_press_and_release() {
        let pack = SynthPack::render(SwitchKind::Blue, 48_000);
        let press = &pack.press(SoundProfile::Generic)[0];
        let release = &pack.release(SoundProfile::Generic)[0];
        assert!(press.len() > 1_000);
        assert!(release.len() > 100);
        let press_peak = press.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
        let release_peak = release.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
        assert!(press_peak > 0.2, "press peak {press_peak}");
        assert!(release_peak > 0.05, "release peak {release_peak}");
        assert!(press_peak <= 1.0 && release_peak <= 1.0);
    }

    #[test]
    fn variants_are_deterministic_and_distinct() {
        let first = SynthPack::render(SwitchKind::Red, 44_100);
        let second = SynthPack::render(SwitchKind::Red, 44_100);
        let variants = first.press(SoundProfile::Generic);
        assert_eq!(
            variants[0].as_ref(),
            second.press(SoundProfile::Generic)[0].as_ref()
        );
        assert_ne!(variants[0].as_ref(), variants[1].as_ref());
    }

    #[test]
    fn samples_are_finite() {
        for kind in SwitchKind::ALL {
            let pack = SynthPack::render(kind, 48_000);
            for profile in 0..PROFILE_COUNT {
                for voice in pack.press_by_index(profile) {
                    assert!(voice.iter().all(|sample| sample.is_finite()));
                }
            }
        }
    }
}
