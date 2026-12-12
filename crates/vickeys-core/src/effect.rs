//! Deterministic 4-zone keyboard effect engine.
//!
//! Synthesizes OMEN Gaming Hub style animations (Wave, Radial, Breathing, Spectrum)
//! as pure functions of elapsed time so every effect is hardware-independent and testable.

use crate::color::{Rgb, ZoneColors};
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// Travel direction for directional wave effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WaveDirection {
    #[default]
    LeftToRight,
    RightToLeft,
}

/// Lighting effect specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "kebab-case")]
pub enum EffectSpec {
    /// Turns all keyboard zones off.
    Off,
    /// Single solid color across all four zones.
    Solid { color: Rgb },
    /// Explicit per-zone static colors (`[Left, Center, Right, WASD]`).
    Zones { colors: [Rgb; 4] },
    /// Traveling color wave across the four zones.
    Wave {
        colors: Vec<Rgb>,
        speed: f32,
        direction: WaveDirection,
    },
    /// Radial ripple expanding outward from center or inward from edges.
    Radial {
        inner: Rgb,
        outer: Rgb,
        speed: f32,
        outward: bool,
    },
    /// Smooth sinusoidal breathing pulse.
    Breathing {
        primary: Rgb,
        secondary: Option<Rgb>,
        speed: f32,
    },
    /// Full-keyboard HSV rainbow spectrum cycle.
    Spectrum { speed: f32 },
}

impl Default for EffectSpec {
    fn default() -> Self {
        Self::Solid {
            color: Rgb::new(0, 212, 255),
        }
    }
}

/// Pure stateless effect frame sampler.
pub struct EffectEngine;

impl EffectEngine {
    /// Computes the 4-zone [`ZoneColors`] at `elapsed_secs` with `brightness` (`0..=100`).
    #[must_use]
    pub fn sample(spec: &EffectSpec, elapsed_secs: f32, brightness: u8) -> ZoneColors {
        let t = elapsed_secs.max(0.0);
        let raw = match spec {
            EffectSpec::Off => return ZoneColors::uniform(Rgb::BLACK),
            EffectSpec::Solid { color } => ZoneColors::uniform(*color),
            EffectSpec::Zones { colors } => ZoneColors::from_array(*colors),
            EffectSpec::Wave {
                colors,
                speed,
                direction,
            } => sample_wave(colors, *speed, *direction, t),
            EffectSpec::Radial {
                inner,
                outer,
                speed,
                outward,
            } => sample_radial(*inner, *outer, *speed, *outward, t),
            EffectSpec::Breathing {
                primary,
                secondary,
                speed,
            } => sample_breathing(*primary, *secondary, *speed, t),
            EffectSpec::Spectrum { speed } => sample_spectrum(*speed, t),
        };

        raw.scale_brightness(brightness)
    }

    /// Returns `true` when the effect produces time-varying frames.
    #[must_use]
    pub const fn is_animated(spec: &EffectSpec) -> bool {
        !matches!(
            spec,
            EffectSpec::Off | EffectSpec::Solid { .. } | EffectSpec::Zones { .. }
        )
    }
}

// Physical horizontal positions for [Left, Center, Right, WASD] in normalized [0.0, 1.0].
const WAVE_POSITIONS: [f32; 4] = [0.15, 0.50, 0.85, 0.05];

// Normalized radial distances from keyboard center [Left, Center, Right, WASD].
const RADIAL_DISTANCES: [f32; 4] = [0.65, 0.0, 0.70, 0.90];

fn sample_wave(colors: &[Rgb], speed: f32, direction: WaveDirection, t: f32) -> ZoneColors {
    if colors.is_empty() {
        return ZoneColors::uniform(Rgb::BLACK);
    }
    if colors.len() == 1 {
        return ZoneColors::uniform(colors[0]);
    }

    let rate = sanitize_speed(speed);
    let sign = match direction {
        WaveDirection::LeftToRight => -1.0,
        WaveDirection::RightToLeft => 1.0,
    };

    let mut out = [Rgb::BLACK; 4];
    for (idx, pos) in WAVE_POSITIONS.iter().enumerate() {
        let phase = (pos + sign * t * rate * 0.35).rem_euclid(1.0);
        out[idx] = sample_palette(colors, phase);
    }
    ZoneColors::from_array(out)
}

fn sample_radial(inner: Rgb, outer: Rgb, speed: f32, outward: bool, t: f32) -> ZoneColors {
    let rate = sanitize_speed(speed);
    let sign = if outward { -1.0 } else { 1.0 };

    let mut out = [Rgb::BLACK; 4];
    for (idx, dist) in RADIAL_DISTANCES.iter().enumerate() {
        let angle = (dist * 0.75 + sign * t * rate * 0.5).rem_euclid(1.0) * TAU;
        let mix = 0.5 - 0.5 * angle.cos();
        out[idx] = inner.lerp(outer, mix);
    }
    ZoneColors::from_array(out)
}

fn sample_breathing(primary: Rgb, secondary: Option<Rgb>, speed: f32, t: f32) -> ZoneColors {
    let rate = sanitize_speed(speed);
    let wave = 0.5 - 0.5 * (t * rate * 1.4).cos();
    let color = match secondary {
        Some(alt) => primary.lerp(alt, wave),
        None => Rgb::BLACK.lerp(primary, wave),
    };
    ZoneColors::uniform(color)
}

fn sample_spectrum(speed: f32, t: f32) -> ZoneColors {
    let rate = sanitize_speed(speed);
    let hue = (t * rate * 60.0).rem_euclid(360.0);
    ZoneColors::uniform(Rgb::from_hsv(hue, 1.0, 1.0))
}

fn sample_palette(colors: &[Rgb], phase: f32) -> Rgb {
    let scaled = phase.rem_euclid(1.0) * colors.len() as f32;
    let idx = scaled.floor() as usize % colors.len();
    let next = (idx + 1) % colors.len();
    let frac = scaled - scaled.floor();
    colors[idx].lerp(colors[next], frac)
}

fn sanitize_speed(speed: f32) -> f32 {
    if speed.is_finite() {
        speed.clamp(0.1, 5.0)
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_ignores_brightness_and_returns_black() {
        let frame = EffectEngine::sample(&EffectSpec::Off, 1.5, 100);
        assert_eq!(frame, ZoneColors::uniform(Rgb::BLACK));
        assert!(!EffectEngine::is_animated(&EffectSpec::Off));
    }

    #[test]
    fn solid_scales_by_brightness() {
        let spec = EffectSpec::Solid {
            color: Rgb::new(100, 200, 50),
        };
        assert_eq!(
            EffectEngine::sample(&spec, 0.0, 50),
            ZoneColors::uniform(Rgb::new(50, 100, 25))
        );
    }

    #[test]
    fn wave_varies_across_zones_and_time() {
        let spec = EffectSpec::Wave {
            colors: vec![Rgb::new(255, 0, 0), Rgb::new(0, 0, 255)],
            speed: 1.0,
            direction: WaveDirection::LeftToRight,
        };
        let f0 = EffectEngine::sample(&spec, 0.0, 100);
        let f1 = EffectEngine::sample(&spec, 0.7, 100);
        assert_ne!(f0.0[0], f0.0[2]);
        assert_ne!(f0, f1);
        assert!(EffectEngine::is_animated(&spec));
    }

    #[test]
    fn radial_creates_center_to_edge_gradient() {
        let spec = EffectSpec::Radial {
            inner: Rgb::new(255, 255, 255),
            outer: Rgb::new(0, 0, 0),
            speed: 1.0,
            outward: true,
        };
        let frame = EffectEngine::sample(&spec, 0.0, 100);
        // Center zone (index 1) is at distance 0.0, so at t=0 it has full inner color.
        assert_eq!(frame.0[1], Rgb::new(255, 255, 255));
        assert_ne!(frame.0[1], frame.0[3]);
    }

    #[test]
    fn spectrum_cycles_hue_over_time() {
        let spec = EffectSpec::Spectrum { speed: 1.0 };
        let f0 = EffectEngine::sample(&spec, 0.0, 100);
        let f2 = EffectEngine::sample(&spec, 2.0, 100);
        assert_eq!(f0.0[0], Rgb::new(255, 0, 0));
        assert_eq!(f2.0[0], Rgb::new(0, 255, 0));
    }
}
