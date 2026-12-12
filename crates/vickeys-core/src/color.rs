//! RGB color primitives and 4-zone keyboard color buffers.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;
use thiserror::Error;

/// Number of physical lighting zones on HP Victus / OMEN 4-zone keyboards.
///
/// Order matches HP WMI firmware layout: Left (0), Center (1), Right (2), WASD (3).
pub const ZONE_COUNT: usize = 4;

/// Errors raised when parsing RGB colors or zone buffers.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ColorError {
    #[error("invalid hex color '{0}': expected 6 hex digits (optionally prefixed with '#')")]
    InvalidHex(String),
    #[error("invalid 4-zone hex payload '{0}': expected 24 hex digits")]
    InvalidZonePayload(String),
    #[error("zone index {0} out of range (expected 0..4)")]
    ZoneOutOfRange(usize),
}

/// 24-bit sRGB color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const BLACK: Self = Self { r: 0, g: 0, b: 0 };
    pub const WHITE: Self = Self {
        r: 255,
        g: 255,
        b: 255,
    };

    /// Creates a new RGB color from channel bytes.
    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Formats the color as an uppercase 6-character hex string without `#`.
    #[must_use]
    pub fn to_hex(self) -> String {
        format!("{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// Linearly interpolates between `self` and `other` for `t` clamped to `[0.0, 1.0]`.
    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let factor = t.clamp(0.0, 1.0);
        Self {
            r: lerp_channel(self.r, other.r, factor),
            g: lerp_channel(self.g, other.g, factor),
            b: lerp_channel(self.b, other.b, factor),
        }
    }

    /// Scales all channels by `brightness` (`0..=100` percentage).
    #[must_use]
    pub fn scale_brightness(self, brightness: u8) -> Self {
        let clamped = brightness.min(100) as f32 / 100.0;
        Self {
            r: (f32::from(self.r) * clamped).round() as u8,
            g: (f32::from(self.g) * clamped).round() as u8,
            b: (f32::from(self.b) * clamped).round() as u8,
        }
    }

    /// Converts HSV (`hue` in `[0.0, 360.0)`, `sat` and `val` in `[0.0, 1.0]`) to [`Rgb`].
    #[must_use]
    pub fn from_hsv(hue: f32, sat: f32, val: f32) -> Self {
        let h = hue.rem_euclid(360.0);
        let s = sat.clamp(0.0, 1.0);
        let v = val.clamp(0.0, 1.0);

        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = v - c;

        let (r1, g1, b1) = match h {
            h if h < 60.0 => (c, x, 0.0),
            h if h < 120.0 => (x, c, 0.0),
            h if h < 180.0 => (0.0, c, x),
            h if h < 240.0 => (0.0, x, c),
            h if h < 300.0 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };

        Self {
            r: ((r1 + m) * 255.0).round() as u8,
            g: ((g1 + m) * 255.0).round() as u8,
            b: ((b1 + m) * 255.0).round() as u8,
        }
    }
}

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

impl FromStr for Rgb {
    type Err = ColorError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        let trimmed = raw.trim();
        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ColorError::InvalidHex(raw.to_string()));
        }
        let r = u8::from_str_radix(&hex[0..2], 16)
            .map_err(|_| ColorError::InvalidHex(raw.to_string()))?;
        let g = u8::from_str_radix(&hex[2..4], 16)
            .map_err(|_| ColorError::InvalidHex(raw.to_string()))?;
        let b = u8::from_str_radix(&hex[4..6], 16)
            .map_err(|_| ColorError::InvalidHex(raw.to_string()))?;
        Ok(Self { r, g, b })
    }
}

/// Color state for all four physical keyboard zones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ZoneColors(pub [Rgb; ZONE_COUNT]);

impl ZoneColors {
    /// Creates a buffer where every zone shares `color`.
    #[must_use]
    pub const fn uniform(color: Rgb) -> Self {
        Self([color; ZONE_COUNT])
    }

    /// Creates a buffer from an explicit 4-zone array.
    #[must_use]
    pub const fn from_array(zones: [Rgb; ZONE_COUNT]) -> Self {
        Self(zones)
    }

    /// Returns the color for `index` (`0..4`).
    pub fn get(self, index: usize) -> Result<Rgb, ColorError> {
        self.0
            .get(index)
            .copied()
            .ok_or(ColorError::ZoneOutOfRange(index))
    }

    /// Scales all four zones by `brightness` (`0..=100`).
    #[must_use]
    pub fn scale_brightness(self, brightness: u8) -> Self {
        Self([
            self.0[0].scale_brightness(brightness),
            self.0[1].scale_brightness(brightness),
            self.0[2].scale_brightness(brightness),
            self.0[3].scale_brightness(brightness),
        ])
    }

    /// Serializes all four zones into a 24-character hex string (`RRGGBB` x 4).
    #[must_use]
    pub fn to_fourzone_hex(self) -> String {
        format!(
            "{}{}{}{}",
            self.0[0].to_hex(),
            self.0[1].to_hex(),
            self.0[2].to_hex(),
            self.0[3].to_hex()
        )
    }

    /// Parses a 24-character hex payload (`RRGGBB` x 4) into [`ZoneColors`].
    pub fn from_fourzone_hex(raw: &str) -> Result<Self, ColorError> {
        let hex = raw.trim();
        if hex.len() != 24 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ColorError::InvalidZonePayload(raw.to_string()));
        }
        Ok(Self([
            Rgb::from_str(&hex[0..6])?,
            Rgb::from_str(&hex[6..12])?,
            Rgb::from_str(&hex[12..18])?,
            Rgb::from_str(&hex[18..24])?,
        ]))
    }
}

fn lerp_channel(a: u8, b: u8, t: f32) -> u8 {
    let af = f32::from(a);
    let bf = f32::from(b);
    (af + (bf - af) * t).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_with_and_without_hash() {
        assert_eq!("#ff00aa".parse::<Rgb>(), Ok(Rgb::new(255, 0, 170)));
        assert_eq!("00ffcc".parse::<Rgb>(), Ok(Rgb::new(0, 255, 204)));
        assert!("#12345".parse::<Rgb>().is_err());
        assert!("gggggg".parse::<Rgb>().is_err());
    }

    #[test]
    fn roundtrips_fourzone_hex() {
        let zones = ZoneColors::from_array([
            Rgb::new(255, 0, 0),
            Rgb::new(0, 255, 0),
            Rgb::new(0, 0, 255),
            Rgb::new(255, 255, 0),
        ]);
        let encoded = zones.to_fourzone_hex();
        assert_eq!(encoded, "FF000000FF000000FFFFFF00");
        assert_eq!(ZoneColors::from_fourzone_hex(&encoded), Ok(zones));
    }

    #[test]
    fn scales_brightness_accurately() {
        let color = Rgb::new(200, 100, 50);
        assert_eq!(color.scale_brightness(50), Rgb::new(100, 50, 25));
        assert_eq!(color.scale_brightness(0), Rgb::BLACK);
        assert_eq!(color.scale_brightness(200), color);
    }

    #[test]
    fn converts_hsv_primary_colors() {
        assert_eq!(Rgb::from_hsv(0.0, 1.0, 1.0), Rgb::new(255, 0, 0));
        assert_eq!(Rgb::from_hsv(120.0, 1.0, 1.0), Rgb::new(0, 255, 0));
        assert_eq!(Rgb::from_hsv(240.0, 1.0, 1.0), Rgb::new(0, 0, 255));
    }
}
