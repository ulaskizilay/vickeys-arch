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
- **Mechvibes-style key sounds**: `vickeys-ui` and `vickeys-soundd` play mechanical switch clicks while you type, using built-in synthesized switches or Mechvibes V2 sound packs (OGG/WAV).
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
    EV["/dev/input/event*"] -->|evdev| S[vickeys-ui / vickeys-soundd]
    S -->|pre-rendered voices| A[cpal to PipeWire / PulseAudio]
    S -->|reads & writes| SND["~/.config/vickeys/sound.toml"]
```

See [docs/adr](docs/adr) for architectural decision records in Turkish:
- [ADR-0001: Mimari ve Cekirdek Erisim Katmani](docs/adr/0001-mimari-ve-cekirdek-erisim-katmani.md)
- [ADR-0002: Efekt Motoru ve Daemon Tasarimi](docs/adr/0002-efekt-motoru-ve-daemon-tasarimi.md)
- [ADR-0003: Klavye Sesi Motoru ve Masaustu Arayuzu](docs/adr/0003-klavye-sesi-motoru-ve-arayuz.md)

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

The `video` group grants access to the RGB sysfs interface. Log out and back in (or reboot) for the group change to take effect.

> Note: On CachyOS kernels built with Clang (`CONFIG_CC_IS_CLANG=y`), ensure `clang` and `linux-cachyos-headers` (or `linux-cachyos-lts-headers`) are installed. `dkms/Makefile` passes `LLVM=1` automatically.

### Other Linux Distributions

Build the Rust binaries with Cargo:

```bash
cargo build --release --locked
```

If your kernel's `hp-wmi` already exposes `/sys/devices/platform/hp-wmi/fourzone_color`, `vickeys` detects and uses it automatically. Otherwise, build and load `dkms/vickeys_wmi.c` with `make -C dkms`.

---

## Keyboard Sounds & GUI

`vickeys-ui` is a single-window control panel with four tabs: **Ses** (sound), **Aydınlatma** (lighting), **Klavye** (input devices), and **Hakkında** (about). It runs on X11 and Wayland and writes the same configuration files as the CLI tools.

```bash
vickeys-ui        # control panel
vickeys-soundd    # optional background key-sound service
```

### Key capture permission

The desktop app can play key sounds while its window has focus. Global key sounds are read from `/dev/input/event*` through evdev. On systems without `uaccess` ACLs for input devices (most Arch installs), your user must be in the `input` group:

```bash
sudo usermod -aG input "$USER"
```

Membership lets applications running as your user read input devices. Log out and back in afterwards. Check with `id -nG | grep -w input`; the GUI shows a reminder and the exact command when access is denied.

### Sound daemon

For always-on sounds without keeping the window open, enable the user service:

```bash
systemctl --user enable --now vickeys-sound
```

The daemon reads `~/.config/vickeys/sound.toml`, hot-reloads pack/volume/enable changes within a second, and publishes its PID to `$XDG_RUNTIME_DIR/vickeys-soundd.pid`. `vickeys-ui` detects the daemon and disables its own playback to avoid doubled clicks. Output-device and excluded-keyboard changes require restarting the service.

### External keyboard RGB sync

In **Aydınlatma**, choose **Tek renk**, select a color from the connected keyboard’s palette,
and click **Harici klavyeyle eşitle** in the top bar. Vickeys applies the chosen static color
to the laptop and to the external keyboard. The external palette contains red, green, blue,
and white. The laptop's other colors and effects remain available in its lighting editor.

- Verified wired RGB controller: USB `3151:502d`, controller ID `2418`, USB revision `0303`.
  The same USB ID can identify different controllers. Vickeys checks the controller ID before
  writing and reads the LED settings back after applying the color.
- The Arch package includes a udev rule for the verified USB control interface. For a source
  install, copy `udev/71-vickeys-external-rgb.rules` into `/etc/udev/rules.d/`, reload the rules
  and reconnect the keyboard. This grants the active local session access to the RGB interface.

The wired backend uses the documented [RY5088 static LED mode](https://github.com/echtzeit-solutions/monsgeek-akko-linux/blob/master/docs/PROTOCOL.md#51-led-parameters-0x87--0x07).
The four palette colors were written and read back on controller `2418`.

### Sound packs

Built-in packs are synthesized in Rust at the output sample rate (no audio files shipped):

| Pack | Character |
| :--- | :--- |
| `switch:blue` | Clicky, sharp high-frequency click |
| `switch:brown` | Tactile, softer click with more body |
| `switch:red` | Linear, deeper thock |
| `switch:topre` | Deep, rounded thock |

Mechvibes V2 packs (`config.json` with `definitions`/`timing` and one audio file) work as-is; drop the folder onto the GUI or copy it to:

```
~/.local/share/vickeys/soundpacks/<pack-name>/
```

Legacy V1 packs with `defines` key-to-file maps are loaded on a best-effort basis. Audio must be **OGG Vorbis** or **WAV** (PCM 8/16/24/32-bit or float); MP3/FLAC are rejected with a clear error. `~/.local/share/mechvibes/soundpacks` is scanned as well.

### Files

| Path | Contents |
| :--- | :--- |
| `~/.config/vickeys/sound.toml` | Enabled flag, volume, pack, output device, release sounds, excluded keyboards |
| `~/.config/vickeys/config.toml` | Lighting profile shared with `vickeys`/`vickeys-daemon` |
| `$XDG_RUNTIME_DIR/vickeys-soundd.pid` | PID of the running sound daemon |

---

## License

- Userspace Rust crates (`crates/`), CLI, daemon, packaging, and site: [MIT License](LICENSE).
- Kernel DKMS module (`dkms/`): [GPL-2.0-only](dkms/LICENSE).
