//! Persistent TOML profile configuration for `vickeys`.

use crate::effect::EffectSpec;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Default animation frame rate for the background daemon.
pub const DEFAULT_FPS: u8 = 30;
/// Maximum allowed animation frame rate to avoid excessive WMI ACPI traffic.
pub const MAX_FPS: u8 = 60;

/// Configuration persistence errors.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("could not determine user config directory")]
    NoConfigDir,
    #[error("failed to read config at {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("failed to write config at {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("invalid TOML configuration: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("failed to serialize configuration: {0}")]
    Serialize(#[from] toml::ser::Error),
}

/// Active keyboard lighting profile persisted to disk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileConfig {
    /// Global brightness percentage (`0..=100`).
    pub brightness: u8,
    /// Animation update frequency (`1..=60` Hz).
    pub fps: u8,
    /// Active lighting effect.
    pub effect: EffectSpec,
}

impl Default for ProfileConfig {
    fn default() -> Self {
        Self {
            brightness: 100,
            fps: DEFAULT_FPS,
            effect: EffectSpec::default(),
        }
    }
}

impl ProfileConfig {
    /// Returns a normalized copy with `brightness` and `fps` clamped to valid bounds.
    #[must_use]
    pub fn normalized(mut self) -> Self {
        self.brightness = self.brightness.min(100);
        self.fps = self.fps.clamp(1, MAX_FPS);
        self
    }

    /// Resolves the default XDG config file path (`~/.config/vickeys/config.toml`).
    pub fn default_path() -> Result<PathBuf, ConfigError> {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.trim().is_empty() {
                return Ok(PathBuf::from(xdg).join("vickeys").join("config.toml"));
            }
        }
        let home = std::env::var("HOME").map_err(|_| ConfigError::NoConfigDir)?;
        Ok(PathBuf::from(home)
            .join(".config")
            .join("vickeys")
            .join("config.toml"))
    }

    /// Claims RGB writes for this user until the returned file is dropped.
    pub fn try_lock_hardware() -> Result<Option<fs::File>, ConfigError> {
        let path = if let Some(runtime) =
            std::env::var_os("XDG_RUNTIME_DIR").filter(|value| !value.is_empty())
        {
            PathBuf::from(runtime).join("vickeys-rgb.lock")
        } else {
            Self::default_path()?.with_file_name("vickeys-rgb.lock")
        };
        let map_error = |source| ConfigError::Write {
            path: path.clone(),
            source,
        };
        fs::create_dir_all(path.parent().expect("lock has a parent")).map_err(map_error)?;
        let file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(map_error)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(file)),
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(std::fs::TryLockError::Error(error)) => Err(map_error(error)),
        }
    }

    /// Loads configuration from `path`, returning [`ProfileConfig::default`] if missing.
    pub fn load_or_default(path: &Path) -> Result<Self, ConfigError> {
        match fs::read_to_string(path) {
            Ok(raw) => {
                let parsed: Self = toml::from_str(&raw)?;
                Ok(parsed.normalized())
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(source) => Err(ConfigError::Read {
                path: path.to_path_buf(),
                source,
            }),
        }
    }

    /// Atomically saves configuration to `path`, creating parent directories as needed.
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| ConfigError::Write {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let body = toml::to_string_pretty(&self.clone().normalized())?;
        let map_error = |source| ConfigError::Write {
            path: path.to_path_buf(),
            source,
        };
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut pending = tempfile::NamedTempFile::new_in(parent).map_err(map_error)?;
        pending.write_all(body.as_bytes()).map_err(map_error)?;
        pending
            .persist(path)
            .map_err(|error| map_error(error.error))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Rgb;
    use crate::effect::WaveDirection;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn roundtrips_profile_toml() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock error")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("vickeys-cfg-{nanos}.toml"));

        let cfg = ProfileConfig {
            brightness: 80,
            fps: 45,
            effect: EffectSpec::Wave {
                colors: vec![Rgb::new(0, 255, 170), Rgb::new(120, 40, 255)],
                speed: 1.5,
                direction: WaveDirection::RightToLeft,
            },
        };

        cfg.save(&path).expect("save config");
        let loaded = ProfileConfig::load_or_default(&path).expect("load config");
        assert_eq!(loaded, cfg);

        let _ = fs::remove_file(&path);
    }
}
