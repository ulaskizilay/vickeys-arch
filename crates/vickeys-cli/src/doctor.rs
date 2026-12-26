//! System diagnostics for `vickeys doctor`.

use std::fs;
use std::path::Path;
use vickeys_core::backend::{HP_WMI_SYSFS_DIR, VICKEYS_SYSFS_DIR};
use vickeys_core::{discover_backend, HardwareError};

pub fn print_report() {
    let product = read_trimmed("/sys/class/dmi/id/product_name");
    let board = read_trimmed("/sys/class/dmi/id/board_name");
    let kernel = read_trimmed("/proc/sys/kernel/osrelease");

    println!("vickeys doctor");
    println!("  product : {}", product.as_deref().unwrap_or("unknown"));
    println!("  board   : {}", board.as_deref().unwrap_or("unknown"));
    println!("  kernel  : {}", kernel.as_deref().unwrap_or("unknown"));
    println!(
        "  dkms    : {}",
        sysfs_status(Path::new(VICKEYS_SYSFS_DIR).join("fourzone").as_path())
    );
    println!(
        "  hp-wmi  : {}",
        sysfs_status(Path::new(HP_WMI_SYSFS_DIR).join("fourzone_color").as_path())
    );

    match discover_backend() {
        Ok(backend) => println!("  active  : {}", backend.name()),
        Err(HardwareError::BackendUnavailable) => {
            println!("  active  : none (RGB interface missing)");
            println!("  hint    : install vickeys-arch-dkms and run `sudo modprobe vickeys_wmi`");
        }
        Err(error) => {
            println!("  active  : none ({error})");
            println!("  hint    : check the installed udev rule and video group in this session");
        }
    }
}

fn sysfs_status(path: &Path) -> &'static str {
    if !path.exists() {
        return "not present";
    }
    match fs::OpenOptions::new().write(true).open(path) {
        Ok(_) => "present (writable)",
        Err(_) => "present (read-only; check udev rule / video group)",
    }
}

fn read_trimmed(path: &str) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
