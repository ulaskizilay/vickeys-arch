//! Shared animation daemon loop.

use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant, SystemTime};
use vickeys_core::{
    discover_backend, EffectEngine, HardwareError, KeyboardBackend, ProfileConfig, ZoneColors,
};

/// Stateful frame runner shared between `vickeys-daemon` and unit tests.
pub struct DaemonLoop<B: KeyboardBackend> {
    backend: B,
    config: ProfileConfig,
    started_at: Instant,
    last_frame: Option<ZoneColors>,
}

impl<B: KeyboardBackend> DaemonLoop<B> {
    /// Creates a new daemon loop targeting `backend` with initial `config`.
    pub fn new(backend: B, config: ProfileConfig) -> Self {
        Self {
            backend,
            config: config.normalized(),
            started_at: Instant::now(),
            last_frame: None,
        }
    }

    /// Replaces the active profile and resets animation phase if needed.
    pub fn update_config(&mut self, next: ProfileConfig) {
        let normalized = next.normalized();
        if self.config != normalized {
            self.config = normalized;
            self.last_frame = None;
        }
    }

    /// Evaluates one frame at `now` and writes to hardware only when colors change.
    pub fn tick(&mut self, now: Instant) -> Result<bool, HardwareError> {
        let elapsed = now.duration_since(self.started_at).as_secs_f32();
        let frame = EffectEngine::sample(&self.config.effect, elapsed, self.config.brightness);
        if self.last_frame == Some(frame) {
            return Ok(false);
        }
        self.backend.apply_zones(frame)?;
        self.last_frame = Some(frame);
        Ok(true)
    }

    /// Sleep interval between ticks based on whether the current effect is animated.
    pub fn sleep_duration(&self) -> Duration {
        if EffectEngine::is_animated(&self.config.effect) {
            Duration::from_secs_f64(1.0 / f64::from(self.config.fps.max(1)))
        } else {
            Duration::from_millis(250)
        }
    }
}

/// Runs the blocking animation daemon using the discovered hardware backend.
pub fn run_daemon(config_path: &Path) -> Result<(), String> {
    let _lock = ProfileConfig::try_lock_hardware()
        .map_err(|e| e.to_string())?
        .ok_or("an RGB writer is already active")?;
    let backend = discover_backend().map_err(|e| e.to_string())?;
    let initial = ProfileConfig::load_or_default(config_path).map_err(|e| e.to_string())?;
    let mut last_mtime = file_mtime(config_path);
    let mut loop_state = DaemonLoop::new(BoxedBackend(backend), initial);
    let mut checks = 0u32;
    let mut last_write_error = None;

    loop {
        let now = Instant::now();
        if last_write_error
            .is_none_or(|started: Instant| started.elapsed() >= Duration::from_secs(1))
        {
            match loop_state.tick(now) {
                Ok(_) => last_write_error = None,
                Err(error) => {
                    eprintln!("vickeys-daemon write error: {error}");
                    last_write_error = Some(now);
                }
            }
        }

        checks = checks.wrapping_add(1);
        if checks.is_multiple_of(8) || !EffectEngine::is_animated(&loop_state.config.effect) {
            let current_mtime = file_mtime(config_path);
            if current_mtime != last_mtime {
                last_mtime = current_mtime;
                match ProfileConfig::load_or_default(config_path) {
                    Ok(reloaded) => loop_state.update_config(reloaded),
                    Err(error) => eprintln!("vickeys-daemon: keeping previous profile ({error})"),
                }
            }
        }

        thread::sleep(loop_state.sleep_duration());
    }
}

struct BoxedBackend(Box<dyn KeyboardBackend>);

impl KeyboardBackend for BoxedBackend {
    fn name(&self) -> &'static str {
        self.0.name()
    }

    fn probe(&self) -> bool {
        self.0.probe()
    }

    fn read_zones(&self) -> Result<ZoneColors, HardwareError> {
        self.0.read_zones()
    }

    fn apply_zones(&self, zones: ZoneColors) -> Result<(), HardwareError> {
        self.0.apply_zones(zones)
    }
}

fn file_mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use vickeys_core::{EffectSpec, MockBackend, Rgb};

    #[test]
    fn daemon_loop_skips_duplicate_static_frames() {
        let mock = MockBackend::new();
        let cfg = ProfileConfig {
            brightness: 100,
            fps: 30,
            effect: EffectSpec::Solid {
                color: Rgb::new(10, 20, 30),
            },
        };
        let mut runner = DaemonLoop::new(mock, cfg);
        let t0 = Instant::now();
        assert!(runner.tick(t0).expect("first tick"));
        assert!(!runner
            .tick(t0 + Duration::from_millis(50))
            .expect("second tick skipped"));
        assert_eq!(runner.backend.recorded_frames().len(), 1);
    }
}
