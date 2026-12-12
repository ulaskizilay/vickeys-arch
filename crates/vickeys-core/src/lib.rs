//! Core library for `vickeys-arch`.
//!
//! Provides deterministic color primitives, 4-zone keyboard effect synthesis,
//! configuration persistence, and a hardware-agnostic [`KeyboardBackend`] trait.

pub mod backend;
pub mod color;
pub mod config;
pub mod effect;

pub use backend::{
    discover_backend, HardwareError, KeyboardBackend, MockBackend, SysfsBackend, SysfsLayout,
};
pub use color::{ColorError, Rgb, ZoneColors, ZONE_COUNT};
pub use config::{ConfigError, ProfileConfig};
pub use effect::{EffectEngine, EffectSpec, WaveDirection};
