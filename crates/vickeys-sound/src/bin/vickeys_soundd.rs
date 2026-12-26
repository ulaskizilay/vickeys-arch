//! `vickeys-soundd` — headless mechanical keyboard sound daemon.
//!
//! Reads the same `sound.toml` as the GUI, keeps the audio stream and evdev
//! listener alive, and hot-reloads pack, volume, and enable state when the file
//! changes.

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime};
use vickeys_sound::{
    clear_daemon_pid, load_pack, running_daemon_pid, write_daemon_pid, AudioEngine, ListenerHandle,
    PlaybackHandle, SoundSettings,
};

fn main() {
    if let Err(error) = run() {
        eprintln!("vickeys-soundd: {error}");
        clear_daemon_pid();
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let config_path = parse_config_path()?;
    let settings = match SoundSettings::load_or_default(&config_path) {
        Ok(settings) => settings,
        Err(error) => {
            eprintln!("vickeys-soundd: ayarlar okunamadı ({error}); varsayılanlar kullanılıyor");
            SoundSettings::default()
        }
    };

    if let Some(pid) = running_daemon_pid() {
        if pid != std::process::id() {
            return Err(format!(
                "başka bir vickeys-soundd zaten çalışıyor (pid {pid})"
            ));
        }
    }

    let engine = AudioEngine::start(
        settings.output_device.as_deref(),
        settings.volume,
        settings.enabled,
    )
    .map_err(|error| error.to_string())?;
    let handle = engine.handle();
    let mut active_pack = load_active_pack(&handle, &settings.pack, engine.sample_rate())?;
    handle.set_release_sounds(settings.release_sounds);

    write_daemon_pid().map_err(|error| format!("pid dosyası yazılamadı: {error}"))?;
    let _pid_guard = PidGuard;

    let _listener = start_listener(&settings, &handle);
    println!(
        "vickeys-soundd: {} · {} Hz · paket: {}",
        engine.device().name,
        engine.sample_rate(),
        active_pack
    );

    let mut last_mtime = file_mtime(&config_path);
    let mut current = settings;
    loop {
        thread::sleep(Duration::from_secs(1));
        let mtime = file_mtime(&config_path);
        if mtime == last_mtime {
            continue;
        }
        last_mtime = mtime;
        let Ok(next) = SoundSettings::load_or_default(&config_path) else {
            eprintln!("vickeys-soundd: {config_path:?} okunamadı, eski ayarlar sürüyor");
            continue;
        };

        handle.set_volume(next.volume);
        handle.set_enabled(next.enabled);
        handle.set_release_sounds(next.release_sounds);
        if next.pack != current.pack {
            match load_active_pack(&handle, &next.pack, engine.sample_rate()) {
                Ok(name) => {
                    active_pack = name;
                    println!("vickeys-soundd: paket değişti: {active_pack}");
                }
                Err(error) => eprintln!("vickeys-soundd: {error}"),
            }
        }
        if next.output_device != current.output_device {
            eprintln!(
                "vickeys-soundd: çıkış aygıtı değişikliği için servisi yeniden başlatın: systemctl --user restart vickeys-sound"
            );
        }
        if next.excluded_devices != current.excluded_devices {
            eprintln!(
                "vickeys-soundd: hariç tutulan klavye listesi için servisi yeniden başlatın: systemctl --user restart vickeys-sound"
            );
        }
        current = next;
    }
}

fn start_listener(settings: &SoundSettings, handle: &PlaybackHandle) -> ListenerHandle {
    let playback = handle.clone();
    vickeys_sound::listener::start(settings.excluded_devices.clone(), move |event| {
        playback.play(event.key, event.pressed);
    })
}

fn load_active_pack(
    handle: &PlaybackHandle,
    pack_id: &str,
    sample_rate: u32,
) -> Result<String, String> {
    let pack = load_pack(pack_id, sample_rate).map_err(|error| error.to_string())?;
    let name = pack.name.clone();
    handle.set_pack(pack);
    Ok(name)
}

fn file_mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path)
        .ok()
        .and_then(|metadata| metadata.modified().ok())
}

fn parse_config_path() -> Result<PathBuf, String> {
    let mut path = SoundSettings::default_path().map_err(|error| error.to_string())?;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--config" => {
                path = PathBuf::from(
                    arguments
                        .next()
                        .ok_or_else(|| "--config için dosya yolu gerekli".to_string())?,
                );
            }
            "--help" | "-h" => {
                println!(
                    "vickeys-soundd [--config PATH]\n\n\
                     Klavye seslerini arka planda çalar. Ayar dosyası varsayılan olarak\n\
                     ~/.config/vickeys/sound.toml okunur."
                );
                std::process::exit(0);
            }
            other => return Err(format!("bilinmeyen argüman: {other}")),
        }
    }
    Ok(path)
}

struct PidGuard;

impl Drop for PidGuard {
    fn drop(&mut self) {
        clear_daemon_pid();
    }
}
