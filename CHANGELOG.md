# Changelog

All notable changes to `vickeys-arch` will be documented in this file.

## [0.1.0] - 2026-12-13

### Added
- `vickeys-core` Rust crate with sRGB/HSV color math, deterministic 4-zone effect synthesis (`Solid`, `Zones`, `Wave`, `Radial`, `Breathing`, `Spectrum`, `Off`), TOML profile config, and `KeyboardBackend` trait.
- Independent `vickeys_wmi` DKMS kernel module (`GPL-2.0-only`) exposing `/sys/class/vickeys/kbd_rgb/{fourzone,brightness,board}` with automatic `LLVM=1` detection for CachyOS Clang kernels.
- `vickeys` CLI (`doctor`, `status`, `solid`, `zones`, `wave`, `radial`, `breathing`, `spectrum`, `preview`, `off`) and `vickeys-daemon` background animation runner.
- Arch Linux / CachyOS split `PKGBUILD`, systemd user unit, modules-load config, and udev rules.
