<div align="center">

# vickeys-arch

**HP Victus and OMEN 4-zone RGB keyboard controller and animation daemon for Arch Linux and CachyOS, written in Rust.**

[![CI](https://github.com/ulaskizilay/vickeys-arch/actions/workflows/ci.yml/badge.svg)](https://github.com/ulaskizilay/vickeys-arch/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![DKMS: GPL-2.0-only](https://img.shields.io/badge/dkms-GPL--2.0--only-orange.svg)](dkms/LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](rust-toolchain.toml)
[![Arch Linux / CachyOS](https://img.shields.io/badge/platform-Arch%20Linux%20%7C%20CachyOS-1793d1.svg)](#installation)

</div>

---

## Overview

Windows ships OMEN Gaming Hub to control HP Victus and OMEN 4-zone RGB keyboards with solid colors and animated effects such as Wave and Radial. On Linux, mainline `hp-wmi` does not expose 4-zone RGB sysfs controls on many Victus models (such as the Victus 16-r1xxx / board `8C99`).

`vickeys-arch` solves this end-to-end with zero external driver dependencies:

- **Pure Rust userspace**: `vickeys` CLI and `vickeys-daemon` synthesize Solid, Per-Zone, Wave, Radial, Breathing, and Spectrum effects deterministically.
- **Independent DKMS WMI bridge**: `vickeys_wmi` exposes `/sys/class/vickeys/kbd_rgb/` without conflicting with stock `hp-wmi`, and automatically detects `CONFIG_CC_IS_CLANG=y` (`LLVM=1`) for CachyOS kernels as well as standard GCC Arch kernels.
- **Multi-backend discovery**: Automatically uses `vickeys_wmi` sysfs when loaded or falls back to upstream/patched `hp-wmi` `fourzone_color` sysfs on other Linux distributions.
- **Unprivileged operation**: Shipped udev rules grant write access to the `video` group; the daemon runs as a standard `systemd --user` service.
- **Terminal preview**: `vickeys preview` renders any effect in 24-bit ANSI truecolor without requiring hardware access.

---

## Architecture

```mermaid
flowchart LR
    CLI[vickeys CLI] -->|writes profile| CFG["~/.config/vickeys/config.toml"]
    CFG -->|hot-reloaded by| D[vickeys-daemon]
    D -->|samples t, brightness| E[EffectEngine]
    E -->|4-zone RGB frame| B{KeyboardBackend}
    B -->|vickeys-dkms| K1["/sys/class/vickeys/kbd_rgb/fourzone"]
    B -->|upstream hp-wmi| K2["/sys/devices/platform/hp-wmi/fourzone_color"]
    B -->|tests / dry-run| M[MockBackend]
    K1 -->|ACPI WMI 0x20009| FW["HP BIOS / EC"]
```

See [docs/adr](docs/adr) for architectural decision records in Turkish:
- [ADR-0001: Mimari ve Cekirdek Erisim Katmani](docs/adr/0001-mimari-ve-cekirdek-erisim-katmani.md)
- [ADR-0002: Efekt Motoru ve Daemon Tasarimi](docs/adr/0002-efekt-motoru-ve-daemon-tasarimi.md)

---

## Effects & Commands

| Command | Description | Example |
| :--- | :--- | :--- |
| `vickeys doctor` | Inspect DMI board, kernel, sysfs nodes, and permissions | `vickeys doctor` |
| `vickeys solid <HEX>` | Set a uniform solid color across all 4 zones | `vickeys solid 00d4ff --brightness 85` |
| `vickeys zones <L> <C> <R> <W>` | Set independent colors for Left, Center, Right, WASD | `vickeys zones ff0055 00d4ff 7b2cbf ffff00` |
| `vickeys wave <HEX...>` | Directional traveling color wave across zones | `vickeys wave ff0055 00d4ff 7b2cbf --speed 1.4` |
| `vickeys radial <IN> <OUT>` | Center-outward (or `--inward`) radial ripple | `vickeys radial ffffff 0055ff --speed 1.2` |
| `vickeys breathing <HEX>` | Smooth sinusoidal pulse (single or `--secondary`) | `vickeys breathing 00ffaa --secondary 0022ff` |
| `vickeys spectrum` | Full-keyboard HSV rainbow cycle | `vickeys spectrum --speed 1.0` |
| `vickeys preview` | Render active profile as a 24-bit ANSI terminal bar | `vickeys preview --seconds 4` |
| `vickeys off` | Turn keyboard backlight off | `vickeys off` |

---

## Installation

### Arch Linux & CachyOS (`PKGBUILD`)

```bash
git clone https://github.com/ulaskizilay/vickeys-arch.git
cd vickeys-arch/packaging/vickeys-arch-git
makepkg -si
```

Enable unprivileged access, load the kernel module, and start the user daemon:

```bash
sudo usermod -aG video "$USER"
sudo modprobe vickeys_wmi
vickeys doctor
systemctl --user enable --now vickeys
```

> Note: On CachyOS kernels built with Clang (`CONFIG_CC_IS_CLANG=y`), ensure `clang` and `linux-cachyos-headers` (or `linux-cachyos-lts-headers`) are installed. `dkms/Makefile` passes `LLVM=1` automatically.

### Other Linux Distributions

Build the Rust binaries with Cargo:

```bash
cargo build --release --locked
```

If your kernel's `hp-wmi` already exposes `/sys/devices/platform/hp-wmi/fourzone_color`, `vickeys` detects and uses it automatically. Otherwise, build and load `dkms/vickeys_wmi.c` with `make -C dkms`.

---

## License

- Userspace Rust crates (`crates/`), CLI, daemon, packaging, and site: [MIT License](LICENSE).
- Kernel DKMS module (`dkms/`): [GPL-2.0-only](dkms/LICENSE).
