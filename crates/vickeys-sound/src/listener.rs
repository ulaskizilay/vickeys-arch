//! Global key capture through Linux evdev (`/dev/input/event*`).
//!
//! Keyboard devices are discovered in the background and every key press or
//! release is forwarded to a callback. Reading event devices requires the
//! `input` group (see the README); without it the listener reports a permission
//! error instead of failing silently.

use crate::keys::{key_info, KeyEvent};
use evdev::{Device, EventType, KeyCode};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// How often the device list is refreshed for hotplug.
const RESCAN_INTERVAL: Duration = Duration::from_secs(2);

/// A keyboard device currently being read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputDevice {
    pub path: PathBuf,
    pub name: String,
}

/// Snapshot of the listener state for the UI.
#[derive(Debug, Clone, Default)]
pub struct ListenerStatus {
    pub devices: Vec<InputDevice>,
    /// Permission and open errors, one line per device.
    pub errors: Vec<String>,
}

impl ListenerStatus {
    /// `true` when at least one keyboard is being read.
    #[must_use]
    pub fn is_listening(&self) -> bool {
        !self.devices.is_empty()
    }

    /// `true` when no keyboard could be opened because of permissions.
    #[must_use]
    pub fn permission_denied(&self) -> bool {
        self.devices.is_empty()
            && self.errors.iter().any(|error| {
                let error = error.to_ascii_lowercase();
                error.contains("permission") || error.contains("eacces")
            })
    }
}

/// Handle to the background key listener.
#[derive(Clone)]
pub struct ListenerHandle {
    status: Arc<Mutex<ListenerStatus>>,
}

impl ListenerHandle {
    /// Current listener state.
    #[must_use]
    pub fn status(&self) -> ListenerStatus {
        self.status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

/// Starts reading every keyboard device in the background.
///
/// The returned handle is cheap to clone. Listening continues until the process
/// exits; toggle playback through [`crate::audio::PlaybackHandle::set_enabled`]
/// instead of stopping the threads.
pub fn start(
    excluded_devices: Vec<String>,
    callback: impl Fn(KeyEvent) + Send + Sync + 'static,
) -> ListenerHandle {
    let status = Arc::new(Mutex::new(ListenerStatus::default()));
    let callback: Arc<dyn Fn(KeyEvent) + Send + Sync> = Arc::new(callback);
    let shared = Arc::clone(&status);
    let spawn_result = thread::Builder::new()
        .name("vickeys-input-scan".to_string())
        .spawn(move || supervise(excluded_devices, callback, shared));
    if let Err(error) = spawn_result {
        status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .errors
            .push(format!("giriş tarayıcısı başlatılamadı: {error}"));
    }
    ListenerHandle { status }
}

fn supervise(
    excluded: Vec<String>,
    callback: Arc<dyn Fn(KeyEvent) + Send + Sync>,
    status: Arc<Mutex<ListenerStatus>>,
) {
    let excluded: Vec<String> = excluded
        .into_iter()
        .map(|fragment| fragment.to_ascii_lowercase())
        .collect();
    let mut active: HashMap<PathBuf, String> = HashMap::new();
    let (exit_sender, exit_receiver) = channel::<PathBuf>();

    loop {
        while let Ok(path) = exit_receiver.try_recv() {
            active.remove(&path);
        }

        let mut errors = Vec::new();
        let mut seen = HashSet::new();
        for candidate in keyboard_candidates() {
            let path = candidate.path;
            seen.insert(path.clone());
            if active.contains_key(&path) {
                continue;
            }
            if is_excluded(&candidate.name, &excluded) {
                continue;
            }
            match Device::open(&path) {
                Ok(device) => {
                    if !is_keyboard(&device) {
                        continue;
                    }
                    active.insert(path.clone(), candidate.name.clone());
                    spawn_reader(
                        path,
                        candidate.name,
                        Arc::clone(&callback),
                        exit_sender.clone(),
                    );
                }
                Err(error) => {
                    errors.push(format!("{}: {error}", path.display()));
                }
            }
        }
        active.retain(|path, _| seen.contains(path));

        let devices: Vec<InputDevice> = {
            let mut devices: Vec<InputDevice> = active
                .iter()
                .map(|(path, name)| InputDevice {
                    path: path.clone(),
                    name: name.clone(),
                })
                .collect();
            devices.sort_by(|left, right| left.name.cmp(&right.name));
            devices
        };
        *status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = ListenerStatus { devices, errors };

        thread::sleep(RESCAN_INTERVAL);
    }
}

struct Candidate {
    path: PathBuf,
    name: String,
}

/// Keyboards as listed by `/proc/bus/input/devices`.
///
/// Opening every `/dev/input/event*` node just to classify it produces a wall
/// of permission errors on systems without uaccess ACLs, so the kernel's input
/// database is used to pick `kbd` handlers first. Falls back to scanning all
/// event nodes when the file is unavailable.
fn keyboard_candidates() -> Vec<Candidate> {
    if let Ok(raw) = fs::read_to_string("/proc/bus/input/devices") {
        let candidates = parse_input_devices(&raw);
        if !candidates.is_empty() {
            return candidates;
        }
    }
    event_paths()
        .into_iter()
        .map(|path| Candidate {
            name: path.display().to_string(),
            path,
        })
        .collect()
}

fn parse_input_devices(raw: &str) -> Vec<Candidate> {
    let mut candidates = Vec::new();
    for block in raw.split("\n\n") {
        let mut name = None;
        let mut event = None;
        let mut has_keyboard_handler = false;
        for line in block.lines() {
            if let Some(rest) = line.strip_prefix("N: Name=") {
                name = Some(rest.trim().trim_matches('"').to_string());
            } else if let Some(rest) = line.strip_prefix("H: Handlers=") {
                for token in rest.split_whitespace() {
                    if token == "kbd" {
                        has_keyboard_handler = true;
                    }
                    if token.starts_with("event") {
                        event = Some(token.to_string());
                    }
                }
            }
        }
        if has_keyboard_handler {
            if let Some(event) = event {
                candidates.push(Candidate {
                    path: PathBuf::from("/dev/input").join(event),
                    name: name.unwrap_or_else(|| "Klavye".to_string()),
                });
            }
        }
    }
    candidates
}

fn spawn_reader(
    path: PathBuf,
    name: String,
    callback: Arc<dyn Fn(KeyEvent) + Send + Sync>,
    exit_sender: Sender<PathBuf>,
) {
    let result = thread::Builder::new()
        .name(format!("vickeys-input-{name}"))
        .spawn(move || read_device(path, name, callback, exit_sender));
    if let Err(error) = result {
        eprintln!("vickeys: giriş dinleyicisi başlatılamadı: {error}");
    }
}

fn read_device(
    path: PathBuf,
    name: String,
    callback: Arc<dyn Fn(KeyEvent) + Send + Sync>,
    exit_sender: Sender<PathBuf>,
) {
    let mut device = match Device::open(&path) {
        Ok(device) => device,
        Err(error) => {
            eprintln!("vickeys: {} açılamadı: {error}", path.display());
            let _ = exit_sender.send(path);
            return;
        }
    };

    loop {
        match device.fetch_events() {
            Ok(events) => {
                for event in events {
                    if event.event_type() != EventType::KEY {
                        continue;
                    }
                    let value = event.value();
                    if value != 0 && value != 1 {
                        // 2 is kernel auto-repeat; playing it would machine-gun.
                        continue;
                    }
                    if let Some(key) = key_info(event.code()) {
                        callback(KeyEvent {
                            key,
                            pressed: value == 1,
                        });
                    }
                }
            }
            Err(error) => {
                eprintln!("vickeys: {name} ({}): {error}", path.display());
                break;
            }
        }
    }
    let _ = exit_sender.send(path);
}

fn event_paths() -> Vec<PathBuf> {
    let Ok(read) = fs::read_dir("/dev/input") else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = read
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("event"))
        })
        .collect();
    paths.sort();
    paths
}

fn is_keyboard(device: &Device) -> bool {
    if !device.supported_events().contains(EventType::KEY) {
        return false;
    }
    let Some(keys) = device.supported_keys() else {
        return false;
    };
    keys.contains(KeyCode::KEY_A)
        && keys.contains(KeyCode::KEY_SPACE)
        && keys.contains(KeyCode::KEY_ENTER)
}

fn is_excluded(name: &str, excluded: &[String]) -> bool {
    let name = name.to_ascii_lowercase();
    excluded
        .iter()
        .any(|fragment| !fragment.is_empty() && name.contains(fragment))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excludes_matching_name_fragments() {
        let excluded = vec!["translated set 2".to_string(), "video bus".to_string()];
        assert!(is_excluded("AT Translated Set 2 keyboard", &excluded));
        assert!(is_excluded("Video Bus", &excluded));
        assert!(!is_excluded("Keychron K2", &excluded));
    }

    #[test]
    fn empty_exclusions_exclude_nothing() {
        assert!(!is_excluded("Keychron K2", &[]));
    }

    #[test]
    fn permission_hint_detection() {
        let mut status = ListenerStatus::default();
        status
            .errors
            .push("/dev/input/event3: Permission denied (os error 13)".to_string());
        assert!(status.permission_denied());
        status.devices.push(InputDevice {
            path: PathBuf::from("/dev/input/event3"),
            name: "Keyboard".to_string(),
        });
        assert!(!status.permission_denied());
        assert!(status.is_listening());
    }

    #[test]
    fn parses_only_keyboard_handlers() {
        let raw = "I: Bus=0011 Vendor=0001\n\
                   N: Name=\"AT Translated Set 2 keyboard\"\n\
                   H: Handlers=sysrq kbd leds event3\n\
                   \n\
                   I: Bus=0019 Vendor=0000\n\
                   N: Name=\"Video Bus\"\n\
                   H: Handlers=event8\n\
                   \n\
                   I: Bus=0003 Vendor=046d\n\
                   N: Name=\"Logitech USB Keyboard\"\n\
                   H: Handlers=sysrq kbd leds event12\n";
        let candidates = parse_input_devices(raw);
        assert_eq!(candidates.len(), 2);
        assert_eq!(candidates[0].name, "AT Translated Set 2 keyboard");
        assert_eq!(candidates[0].path, PathBuf::from("/dev/input/event3"));
        assert_eq!(candidates[1].name, "Logitech USB Keyboard");
        assert_eq!(candidates[1].path, PathBuf::from("/dev/input/event12"));
    }
}
