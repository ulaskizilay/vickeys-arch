//! Hardware abstraction layer for HP Victus / OMEN RGB keyboards.

use crate::color::ZoneColors;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use thiserror::Error;

/// Default sysfs root exposed by the bundled `vickeys-dkms` kernel module.
pub const VICKEYS_SYSFS_DIR: &str = "/sys/class/vickeys/kbd_rgb";

/// Standard upstream / patched `hp-wmi` sysfs directory.
pub const HP_WMI_SYSFS_DIR: &str = "/sys/devices/platform/hp-wmi";

/// Errors returned by keyboard hardware backends.
#[derive(Debug, Error)]
pub enum HardwareError {
    #[error("no supported HP Victus/OMEN RGB sysfs interface found; ensure the vickeys-dkms module is loaded")]
    BackendUnavailable,
    #[error("failed to access sysfs path {path}: {source}")]
    SysfsIo {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("unexpected sysfs state: {0}")]
    InvalidState(String),
}

/// Known sysfs attribute layouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SysfsLayout {
    /// Bundled `vickeys-dkms` module: `fourzone` (24-hex) + `brightness` (0..255).
    VickeysDkms,
    /// Upstream/patched `hp-wmi` `fourzone_color` + `fourzone_brightness`.
    HpWmiFourzone,
}

/// Hardware interface for reading and writing 4-zone keyboard colors.
pub trait KeyboardBackend: Send + Sync {
    /// Human-readable backend identifier.
    fn name(&self) -> &'static str;

    /// Returns `true` if the hardware interface is present.
    fn probe(&self) -> bool;

    /// Reads the current 4-zone colors if supported by the backend.
    fn read_zones(&self) -> Result<ZoneColors, HardwareError>;

    /// Writes a 4-zone color frame to the keyboard hardware.
    fn apply_zones(&self, zones: ZoneColors) -> Result<(), HardwareError>;
}

/// Sysfs-backed hardware implementation supporting both `vickeys-dkms` and `hp-wmi`.
#[derive(Debug, Clone)]
pub struct SysfsBackend {
    root: PathBuf,
    layout: SysfsLayout,
}

impl SysfsBackend {
    /// Creates a backend targeting a specific sysfs directory and layout.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>, layout: SysfsLayout) -> Self {
        Self {
            root: root.into(),
            layout,
        }
    }

    /// Probes default system paths for an active RGB keyboard sysfs interface.
    #[must_use]
    pub fn detect() -> Option<Self> {
        Self::candidates().into_iter().find(Self::probe)
    }

    /// Selects a writable interface and preserves the access error if all present interfaces fail.
    pub fn detect_writable() -> Result<Self, HardwareError> {
        let mut result = Err(HardwareError::BackendUnavailable);
        for backend in Self::candidates().into_iter().filter(Self::probe) {
            let path = backend.color_attr_path();
            match fs::OpenOptions::new().write(true).open(&path) {
                Ok(_) => return Ok(backend),
                Err(source) => result = Err(HardwareError::SysfsIo { path, source }),
            }
        }
        result
    }

    fn candidates() -> [Self; 2] {
        [
            Self::new(VICKEYS_SYSFS_DIR, SysfsLayout::VickeysDkms),
            Self::new(HP_WMI_SYSFS_DIR, SysfsLayout::HpWmiFourzone),
        ]
    }

    fn color_attr_path(&self) -> PathBuf {
        match self.layout {
            SysfsLayout::VickeysDkms => self.root.join("fourzone"),
            SysfsLayout::HpWmiFourzone => self.root.join("fourzone_color"),
        }
    }
}

impl KeyboardBackend for SysfsBackend {
    fn name(&self) -> &'static str {
        match self.layout {
            SysfsLayout::VickeysDkms => "vickeys-dkms (sysfs)",
            SysfsLayout::HpWmiFourzone => "hp-wmi (fourzone sysfs)",
        }
    }

    fn probe(&self) -> bool {
        self.color_attr_path().exists()
    }

    fn read_zones(&self) -> Result<ZoneColors, HardwareError> {
        let path = self.color_attr_path();
        let raw = fs::read_to_string(&path).map_err(|source| HardwareError::SysfsIo {
            path: path.clone(),
            source,
        })?;
        ZoneColors::from_fourzone_hex(&raw)
            .map_err(|err| HardwareError::InvalidState(err.to_string()))
    }

    fn apply_zones(&self, zones: ZoneColors) -> Result<(), HardwareError> {
        let path = self.color_attr_path();
        let payload = zones.to_fourzone_hex();
        write_sysfs(&path, &payload)
    }
}

/// In-memory mock backend for unit tests, dry runs, and preview mode.
#[derive(Debug, Default)]
pub struct MockBackend {
    last: Mutex<ZoneColors>,
    writes: Mutex<Vec<ZoneColors>>,
}

impl MockBackend {
    /// Creates a new mock backend initialized to all-off zones.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns all frames written to this mock backend in order.
    #[must_use]
    pub fn recorded_frames(&self) -> Vec<ZoneColors> {
        self.writes
            .lock()
            .expect("mock backend lock poisoned")
            .clone()
    }
}

impl KeyboardBackend for MockBackend {
    fn name(&self) -> &'static str {
        "mock (in-memory)"
    }

    fn probe(&self) -> bool {
        true
    }

    fn read_zones(&self) -> Result<ZoneColors, HardwareError> {
        Ok(*self.last.lock().expect("mock backend lock poisoned"))
    }

    fn apply_zones(&self, zones: ZoneColors) -> Result<(), HardwareError> {
        *self.last.lock().expect("mock backend lock poisoned") = zones;
        self.writes
            .lock()
            .expect("mock backend lock poisoned")
            .push(zones);
        Ok(())
    }
}

/// Discovers the best available real hardware backend on the host.
pub fn discover_backend() -> Result<Box<dyn KeyboardBackend>, HardwareError> {
    SysfsBackend::detect_writable().map(|backend| Box::new(backend) as Box<dyn KeyboardBackend>)
}

fn write_sysfs(path: &Path, value: &str) -> Result<(), HardwareError> {
    fs::write(path, value).map_err(|source| HardwareError::SysfsIo {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Rgb;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_sysfs_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock error")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("vickeys-test-{label}-{nanos}"));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn sysfs_backend_reads_and_writes_fourzone_file() {
        let dir = temp_sysfs_dir("dkms");
        let attr = dir.join("fourzone");
        fs::write(&attr, "000000000000000000000000").expect("seed sysfs file");

        let backend = SysfsBackend::new(&dir, SysfsLayout::VickeysDkms);
        assert!(backend.probe());

        let target = ZoneColors::uniform(Rgb::new(10, 20, 30));
        backend.apply_zones(target).expect("apply zones");
        assert_eq!(backend.read_zones().expect("read zones"), target);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mock_backend_records_frames() {
        let mock = MockBackend::new();
        let frame = ZoneColors::uniform(Rgb::new(255, 128, 0));
        mock.apply_zones(frame).expect("apply");
        assert_eq!(mock.read_zones().expect("read"), frame);
        assert_eq!(mock.recorded_frames(), vec![frame]);
    }
}
