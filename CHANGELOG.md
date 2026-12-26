# Changelog

All notable changes to `vickeys-arch` will be documented in this file.

## [Unreleased]

### Added
- `vickeys-sound` crate: procedural Blue/Brown/Red/Topre switch synthesis, Mechvibes V2 sound packs (`config.json` + OGG/WAV timing slices) with best-effort V1 `defines`, a preallocated cpal voice mixer, evdev key capture, and `sound.toml` persistence.
- `vickeys-soundd` daemon that keeps key sounds alive in the background and hot-reloads `~/.config/vickeys/sound.toml`.
- `vickeys-ui` eframe/egui control panel with sound, lighting, keyboard, and about tabs, live key visualizer, sound-pack drag and drop, and lighting effect preview.
- Static color sync for verified external keyboard controllers, with a device-safe color palette.
- A desktop launcher, shared app and site icon, and interactive four-zone keyboard preview.
- `systemd/vickeys-sound.service` user unit plus PKGBUILD/release packaging for `vickeys-ui` and `vickeys-soundd`.
- ADR-0003 documenting the Rust sound engine, daemon/GUI split, and dependency choices.

### Fixed
- Lighting actions stay visible at the top right while settings scroll.
- Sound preview playback with the main sound toggle off, and focused-window playback when global keyboard access is unavailable.
- Atomic profile writes, writable RGB detection, and exclusive RGB writes while the lighting daemon is active.

## [0.1.1] - 2026-12-13

### Fixed
- `vickeys_wmi`: fixed HP WMI `0x20009` commandtype IDs (`0x02` get, `0x03` set, `0x05` brightness) and implemented 128-byte firmware state read-modify-write with lighting enable (`228`) on module init.
- `README.md` & `site/`: quoted Mermaid node labels, added an interactive HP Victus 16 4-zone RGB keyboard preview, and aligned the footer with `ulaskizilay.me`.

## [0.1.0] - 2026-12-13

### Added
- `vickeys-core` Rust crate with sRGB/HSV color math, deterministic 4-zone effect synthesis (`Solid`, `Zones`, `Wave`, `Radial`, `Breathing`, `Spectrum`, `Off`), TOML profile config, and `KeyboardBackend` trait.
- Independent `vickeys_wmi` DKMS kernel module (`GPL-2.0-only`) exposing `/sys/class/vickeys/kbd_rgb/{fourzone,brightness,board}` with automatic `LLVM=1` detection for CachyOS Clang kernels.
- `vickeys` CLI (`doctor`, `status`, `solid`, `zones`, `wave`, `radial`, `breathing`, `spectrum`, `preview`, `off`) and `vickeys-daemon` background animation runner.
- Arch Linux / CachyOS split `PKGBUILD`, systemd user unit, modules-load config, and udev rules.
