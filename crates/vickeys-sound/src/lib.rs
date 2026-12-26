//! Keyboard sound engine and global key capture for `vickeys`.
//!
//! - [`synth`] renders built-in mechanical switch sounds procedurally.
//! - [`soundpack`] reads Mechvibes-compatible `config.json` packs.
//! - [`audio`] mixes voices through cpal with low latency.
//! - [`listener`] captures key presses from `/dev/input/event*`.
//! - [`settings`] persists sound options to `~/.config/vickeys/sound.toml`.

pub mod audio;
pub mod keys;
pub mod listener;
pub mod settings;
pub mod soundpack;
pub mod synth;

pub use audio::{output_devices, AudioEngine, AudioError, OutputDevice, PlaybackHandle};
pub use keys::{key_info, KeyCategory, KeyEvent, KeyInfo, KEY_TABLE};
pub use listener::{InputDevice, ListenerHandle, ListenerStatus};
pub use settings::{
    clear_daemon_pid, daemon_pid_path, running_daemon_pid, write_daemon_pid, SettingsError,
    SoundSettings,
};
pub use soundpack::{
    builtin_pack_id, discover_packs, load_pack, path_pack_id, PackEntry, PackError, SoundPack,
};
pub use synth::{SwitchKind, VARIANTS};
