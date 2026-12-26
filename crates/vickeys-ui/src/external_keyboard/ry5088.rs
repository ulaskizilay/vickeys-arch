//! Static lighting for wired RY5088 controllers with verified device IDs.
//! The USB ID is shared by several brands. Check the HID interface and query
//! the device's own ID before sending any LED settings.
use super::{Connection, StaticColor};
use std::fs::{self, File};
use std::io;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

const HID_ROOT: &str = "/sys/bus/hid/devices";
const DEVICE_PREFIX: &str = "0003:3151:502D.";
// USB IDs can also identify incompatible boards. Only enable confirmed controller IDs.
const SUPPORTED_CONTROLLER_IDS: &[u32] = &[2418];
const VERIFIED_COLORS: &[StaticColor] = &[
    StaticColor::Red,
    StaticColor::Green,
    StaticColor::Blue,
    StaticColor::White,
];
const STATIC_MODE: u8 = 1;
const SOLID_COLOR_OPTION: u8 = 7;
const REPORT_DESCRIPTOR: [u8; 20] = [
    0x06, 0xff, 0xff, 0x09, 0x02, 0xa1, 0x01, 0x09, 0x02, 0x15, 0x80, 0x25, 0x7f, 0x95, 0x40, 0x75,
    0x08, 0xb1, 0x02, 0xc0,
];
const REPORT_SIZE: usize = 65;
// Linux HIDIOCSFEATURE(65) and HIDIOCGFEATURE(65), including report ID zero.
const SET_FEATURE: libc::Ioctl = 0xc041_4806;
const GET_FEATURE: libc::Ioctl = 0xc041_4807;
const GET_DEVICE_ID: u8 = 0x8f;
const GET_LIGHTING: u8 = 0x87;
const SET_LIGHTING: u8 = 0x07;

pub(super) fn connection() -> Connection {
    let Ok(paths) = candidates() else {
        return Connection::Disconnected;
    };
    match paths.as_slice() {
        [] => Connection::Disconnected,
        [path] if open(path).is_ok() => Connection::Ready(VERIFIED_COLORS),
        [_] => Connection::NeedsPermission,
        _ => Connection::Multiple,
    }
}

pub(super) fn apply_static(color: StaticColor, brightness: u8) -> Result<(), String> {
    if !VERIFIED_COLORS.contains(&color) {
        return Err("Seçilen renk bu RGB denetleyicisinde desteklenmiyor.".to_string());
    }
    let paths = candidates().map_err(|error| error.to_string())?;
    let path = match paths.as_slice() {
        [] => return Err("Uyumlu harici klavye bulunamadı.".to_string()),
        [path] => path,
        _ => {
            return Err(
                "Birden fazla harici klavye aynı denetim arayüzünü kullanıyor. Eşitlemek istediğiniz klavyeyi bağlı bırakın.".to_string(),
            )
        }
    };
    let device = open(path).map_err(|error| {
            if error.kind() == io::ErrorKind::PermissionDenied {
                "Harici klavye için RGB izni gerekiyor. Klavyeyi yeniden bağlayın ve erişim kuralını kontrol edin.".to_string()
            } else {
                format!("Harici klavyenin RGB arayüzü açılamadı. {error}")
            }
        })?;
    device
        .try_lock()
        .map_err(|error| format!("Harici klavyenin RGB arayüzü meşgul. {error}"))?;
    let id = query(&device, GET_DEVICE_ID).map_err(|error| error.to_string())?;
    let id = u32::from_le_bytes(id[2..6].try_into().expect("four-byte device ID"));
    if !SUPPORTED_CONTROLLER_IDS.contains(&id) {
        return Err(format!(
            "Bu harici klavyenin RGB denetleyicisi desteklenmiyor (kimlik {id})."
        ));
    }

    let previous = query(&device, GET_LIGHTING).map_err(|error| error.to_string())?;
    let desired = lighting_fields(color, brightness, previous[3]);
    if previous[2..9] == desired {
        return Ok(());
    }

    send(&device, &report(SET_LIGHTING, &desired, 8)).map_err(|error| error.to_string())?;
    thread::sleep(Duration::from_millis(100));
    match query(&device, GET_LIGHTING) {
        Ok(actual) if actual[2..9] == desired => Ok(()),
        verification => {
            let restore = send(&device, &report(SET_LIGHTING, &previous[2..9], 8)).and_then(|_| {
                thread::sleep(Duration::from_millis(100));
                let restored = query(&device, GET_LIGHTING)?;
                if restored[2..9] == previous[2..9] {
                    Ok(())
                } else {
                    Err(io::Error::other(
                        "Klavye önceki aydınlatma ayarını doğrulamadı.",
                    ))
                }
            });
            let detail = match verification {
                Ok(_) => "Harici klavye seçilen rengi doğrulamadı.".into(),
                Err(error) => error.to_string(),
            };
            match restore {
                Ok(()) => Err(format!("{detail} Önceki renk geri yüklendi.")),
                Err(error) => Err(format!(
                    "{detail} Önceki LED ayarı geri yüklenemedi. {error}"
                )),
            }
        }
    }
}

fn candidates() -> io::Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(HID_ROOT)?.flatten() {
        if !entry
            .file_name()
            .to_string_lossy()
            .starts_with(DEVICE_PREFIX)
        {
            continue;
        }
        let dir = entry.path();
        if !fs::read(dir.join("report_descriptor")).is_ok_and(|report| report == REPORT_DESCRIPTOR)
        {
            continue;
        }
        if let Ok(devices) = fs::read_dir(dir.join("hidraw")) {
            paths.extend(
                devices
                    .flatten()
                    .map(|device| Path::new("/dev").join(device.file_name())),
            );
        }
    }
    Ok(paths)
}

fn open(path: &Path) -> io::Result<File> {
    fs::OpenOptions::new().read(true).write(true).open(path)
}

fn lighting_fields(color: StaticColor, brightness: u8, speed: u8) -> [u8; 7] {
    let brightness = (u16::from(brightness.min(100)) * 4).div_ceil(100) as u8;
    let rgb = color.rgb();
    [
        STATIC_MODE,
        speed,
        brightness,
        SOLID_COLOR_OPTION,
        rgb.r,
        rgb.g,
        rgb.b,
    ]
}

fn report(command: u8, fields: &[u8], checksum_index: usize) -> [u8; REPORT_SIZE] {
    let mut packet = [0; REPORT_SIZE];
    packet[1] = command;
    packet[2..2 + fields.len()].copy_from_slice(fields);
    let sum = packet[1..=checksum_index]
        .iter()
        .copied()
        .fold(0u8, u8::wrapping_add);
    packet[checksum_index + 1] = !sum;
    packet
}

fn send(device: &File, packet: &[u8; REPORT_SIZE]) -> io::Result<()> {
    // The feature ioctl reads exactly REPORT_SIZE bytes from the fixed buffer.
    let result = unsafe { libc::ioctl(device.as_raw_fd(), SET_FEATURE, packet.as_ptr()) };
    if result < 0 {
        return Err(io::Error::last_os_error());
    }
    if result as usize != REPORT_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::WriteZero,
            "Harici klavye LED paketini eksik aldı.",
        ));
    }
    Ok(())
}

fn query(device: &File, command: u8) -> io::Result<[u8; REPORT_SIZE]> {
    send(device, &report(command, &[], 7))?;
    for _ in 0..4 {
        thread::sleep(Duration::from_millis(65));
        let mut reply = [0u8; REPORT_SIZE];
        // The kernel writes at most REPORT_SIZE bytes into this buffer.
        let read = unsafe { libc::ioctl(device.as_raw_fd(), GET_FEATURE, reply.as_mut_ptr()) };
        if read < 0 {
            return Err(io::Error::last_os_error());
        }
        if read as usize == REPORT_SIZE && reply[..2] == [0, command] {
            return Ok(reply);
        }
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "Harici klavyenin RGB arayüzünden yanıt alınamadı.",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_verified_query_and_color_packets() {
        let query = report(GET_DEVICE_ID, &[], 7);
        assert_eq!(&query[..10], &[0, 0x8f, 0, 0, 0, 0, 0, 0, 0x70, 0]);
        let packet = report(SET_LIGHTING, &[1, 2, 4, 7, 30, 140, 220], 8);
        assert_eq!(&packet[..11], &[0, 7, 1, 2, 4, 7, 30, 140, 220, 100, 0]);
    }

    #[test]
    fn only_emits_static_mode_and_keeps_device_speed() {
        assert_eq!(
            lighting_fields(StaticColor::Red, 50, 2),
            [1, 2, 2, 7, 255, 0, 0]
        );
        assert_eq!(
            lighting_fields(StaticColor::White, 100, 3),
            [1, 3, 4, 7, 255, 255, 255]
        );
    }
}
