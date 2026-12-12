# Arch Linux & CachyOS Packaging

`packaging/vickeys-arch-git/PKGBUILD` builds both:

1. `vickeys-arch-git`: the Rust CLI (`vickeys`), animation daemon (`vickeys-daemon`), systemd user service, and udev rules.
2. `vickeys-arch-dkms-git`: the independent `vickeys_wmi` DKMS kernel module (auto-detects `LLVM=1` on `linux-cachyos` Clang kernels).

## Local Build & Install

```bash
cd packaging/vickeys-arch-git
makepkg -si
```

## Post-Install Setup

```bash
# Add your user to the video group so udev grants write access without root
sudo usermod -aG video "$USER"

# Load the kernel module immediately (loaded automatically on reboot)
sudo modprobe vickeys_wmi

# Verify hardware and sysfs permissions
vickeys doctor

# Enable the background animation daemon for your user session
systemctl --user enable --now vickeys
```
