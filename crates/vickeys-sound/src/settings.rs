//! Persistent sound settings (`~/.config/vickeys/sound.toml`) and sound daemon
//! discovery.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Sound playback and key capture settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundSettings {
    /// Master switch for key sounds.
    pub enabled: bool,
    /// Output volume (`0..=100`).
    pub volume: u8,
    /// Pack identifier (`switch:blue`, `switch:red`, `path:/…/pack`).
    pub pack: String,
    /// Play the release segment of two-part sounds when available.
    pub release_sounds: bool,
    /// cpal output device identifier; `None` follows the system default.
    pub output_device: Option<String>,
    /// Case-insensitive device name fragments to ignore.
    pub excluded_devices: Vec<String>,
}

impl Default for SoundSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            volume: 70,
            pack: crate::soundpack::builtin_pack_id(crate::synth::SwitchKind::Blue),
            release_sounds: true,
            output_device: None,
            excluded_devices: Vec::new(),
        }
    }
}

impl SoundSettings {
    /// Clamps volume and falls back to the default pack when empty.
    #[must_use]
    pub fn normalized(mut self) -> Self {
        self.volume = self.volume.min(100);
        if self.pack.trim().is_empty() {
            self.pack = crate::soundpack::builtin_pack_id(crate::synth::SwitchKind::Blue);
        }
        self.excluded_devices.retain(|name| !name.trim().is_empty());
        self
    }

    /// Resolves the default XDG config file path (`~/.config/vickeys/sound.toml`).
    pub fn default_path() -> Result<PathBuf, SettingsError> {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.trim().is_empty() {
                return Ok(PathBuf::from(xdg).join("vickeys").join("sound.toml"));
            }
        }
        let home = std::env::var("HOME").map_err(|_| SettingsError::NoConfigDir)?;
        Ok(PathBuf::from(home)
            .join(".config")
            .join("vickeys")
            .join("sound.toml"))
    }

    /// Loads settings from `path`, returning defaults if missing.
    pub fn load_or_default(path: &Path) -> Result<Self, SettingsError> {
        match fs::read_to_string(path) {
            Ok(raw) => Ok(toml::from_str::<Self>(&raw)?.normalized()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(source) => Err(SettingsError::Read {
                path: path.to_path_buf(),
                source,
            }),
        }
    }

    /// Atomically saves settings to `path`, creating parent directories as needed.
    pub fn save(&self, path: &Path) -> Result<(), SettingsError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| SettingsError::Write {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let body = toml::to_string_pretty(&self.clone().normalized())?;
        let map_error = |source| SettingsError::Write {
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

/// Settings persistence errors.
#[derive(Debug, Error)]
pub enum SettingsError {
    #[error("kullanıcı yapılandırma dizini belirlenemedi")]
    NoConfigDir,
    #[error("{path} okunamadı: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{path} yazılamadı: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("geçersiz TOML: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("ayarlar serileştirilemedi: {0}")]
    Serialize(#[from] toml::ser::Error),
}

// ---------------------------------------------------------------------------
// Sound daemon discovery
// ---------------------------------------------------------------------------

fn runtime_dir() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

/// PID file used by `vickeys-soundd`.
#[must_use]
pub fn daemon_pid_path() -> PathBuf {
    runtime_dir().join("vickeys-soundd.pid")
}

/// PID of a running `vickeys-soundd`, if any.
#[must_use]
pub fn running_daemon_pid() -> Option<u32> {
    let raw = fs::read_to_string(daemon_pid_path()).ok()?;
    let pid: u32 = raw.trim().parse().ok()?;
    let comm = fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    (comm.trim() == "vickeys-soundd").then_some(pid)
}

/// Publishes the current process as the running sound daemon.
pub fn write_daemon_pid() -> io::Result<()> {
    fs::write(daemon_pid_path(), std::process::id().to_string())
}

/// Removes this process' PID file when it still belongs to us.
pub fn clear_daemon_pid() {
    let path = daemon_pid_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if raw.trim() == std::process::id().to_string() {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn roundtrips_settings_toml() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("vickeys-sound-{nanos}.toml"));

        let settings = SoundSettings {
            enabled: false,
            volume: 140,
            pack: "path:/tmp/pack".to_string(),
            release_sounds: false,
            output_device: Some("alsa:default".to_string()),
            excluded_devices: vec!["AT Translated".to_string(), "  ".to_string()],
        };
        settings.save(&path).expect("save");
        let loaded = SoundSettings::load_or_default(&path).expect("load");
        assert_eq!(loaded.volume, 100);
        assert_eq!(loaded.pack, "path:/tmp/pack");
        assert!(!loaded.enabled);
        assert_eq!(loaded.excluded_devices, vec!["AT Translated".to_string()]);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn missing_file_yields_defaults() {
        let path = std::env::temp_dir().join("vickeys-sound-missing.toml");
        let _ = fs::remove_file(&path);
        let loaded = SoundSettings::load_or_default(&path).expect("defaults");
        assert!(loaded.enabled);
        assert!(loaded.pack.starts_with("switch:"));
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let parsed: SoundSettings =
            toml::from_str("enabled = true\nvolume = 42\nfuture_option = 3\n").expect("parse");
        assert_eq!(parsed.volume, 42);
        assert_eq!(parsed.pack, SoundSettings::default().pack);
    }
}
