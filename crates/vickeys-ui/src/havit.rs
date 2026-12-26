//! Wired RGB control for the verified Havit board (3151:502d, device ID 2418).
//! The USB ID is shared by several brands. Check the HID interface and query
//! the device's own ID before sending any LED settings.
use std::fs::{self, File};
use std::io;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;
use vickeys_core::{EffectSpec, ProfileConfig, Rgb, WaveDirection};

const HID_ROOT: &str = "/sys/bus/hid/devices";
const DEVICE_PREFIX: &str = "0003:3151:502D.";
const DEVICE_ID: u32 = 2418;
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

pub(crate) fn detected() -> bool {
    candidates().is_ok_and(|paths| !paths.is_empty())
}

pub(crate) fn apply(profile: &ProfileConfig) -> Result<(), String> {
    let paths = candidates().map_err(|error| error.to_string())?;
    let path = match paths.as_slice() {
        [] => return Err("Uyumlu Havit USB arayüzü bulunamadı.".to_string()),
        [path] => path,
        _ => {
            return Err(
                "Birden çok uyumlu USB arayüzü bulundu. Diğer klavyeleri çıkarın.".to_string(),
            )
        }
    };
    let device = fs::OpenOptions::new().read(true).write(true).open(path)
        .map_err(|error| {
            if error.kind() == io::ErrorKind::PermissionDenied {
                format!("{} için RGB izni gerekiyor. Vickeys udev kuralını kurup klavyeyi yeniden takın.", path.display())
            } else {
                format!("{} açılamadı. {error}", path.display())
            }
        })?;
    device
        .try_lock()
        .map_err(|error| format!("Havit RGB arayüzü meşgul. {error}"))?;
    let id = query(&device, GET_DEVICE_ID).map_err(|error| error.to_string())?;
    let id = u32::from_le_bytes(id[2..6].try_into().expect("four-byte device ID"));
    if id != DEVICE_ID {
        return Err(format!(
            "Bu USB kimliği başka bir klavyeye ait. Aygıt kodu {id}."
        ));
    }

    let previous = query(&device, GET_LIGHTING).map_err(|error| error.to_string())?;
    let desired = lighting_fields(profile);
    if previous[2..9] == desired {
        return Ok(());
    }

    send(&device, &report(SET_LIGHTING, &desired, 8)).map_err(|error| error.to_string())?;
    thread::sleep(Duration::from_millis(100));
    match query(&device, GET_LIGHTING) {
        Ok(actual) if actual[2..9] == desired => Ok(()),
        verification => {
            let restore = send(&device, &report(SET_LIGHTING, &previous[2..9], 8));
            let detail = match verification {
                Ok(_) => "Klavyenin bildirdiği ayarlar gönderilen değerlerle eşleşmedi.".into(),
                Err(error) => error.to_string(),
            };
            match restore {
                Ok(()) => Err(detail),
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

fn lighting_fields(profile: &ProfileConfig) -> [u8; 7] {
    let (mode, speed, options, color) = match &profile.effect {
        EffectSpec::Off => (0, 0.0, 7, Rgb::BLACK),
        EffectSpec::Solid { color } => (1, 1.0, 7, *color),
        EffectSpec::Zones { colors } => (1, 1.0, 7, mean(colors)),
        EffectSpec::Wave {
            colors,
            speed,
            direction,
        } => {
            let options = if *direction == WaveDirection::RightToLeft {
                0x17
            } else {
                7
            };
            (4, *speed, options, mean(colors))
        }
        EffectSpec::Radial {
            inner,
            outer,
            speed,
            outward,
        } => {
            let options = if *outward { 7 } else { 0x17 };
            (15, *speed, options, mean(&[*inner, *outer]))
        }
        EffectSpec::Breathing {
            primary,
            secondary,
            speed,
        } => (
            2,
            *speed,
            7,
            secondary.map_or(*primary, |color| mean(&[*primary, color])),
        ),
        EffectSpec::Spectrum { speed } => (16, *speed, 8, Rgb::WHITE),
    };
    let brightness = u8::try_from((u16::from(profile.brightness.min(100)) * 4).div_ceil(100))
        .expect("brightness in 0..=4");
    let speed = 4 - speed.clamp(0.0, 4.0).round() as u8;
    [mode, speed, brightness, options, color.r, color.g, color.b]
}

fn mean(colors: &[Rgb]) -> Rgb {
    if colors.is_empty() {
        return Rgb::BLACK;
    }
    let mut channels = [0u64; 3];
    for color in colors {
        channels[0] += u64::from(color.r);
        channels[1] += u64::from(color.g);
        channels[2] += u64::from(color.b);
    }
    let count = colors.len() as u64;
    let [r, g, b] = channels.map(|sum| (sum / count) as u8);
    Rgb::new(r, g, b)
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
            "Havit LED paketi eksik yazıldı.",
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
        "Havit RGB arayüzünden yanıt alınamadı.",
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
    fn maps_four_zone_colors_and_brightness_to_supported_hardware_values() {
        let profile = ProfileConfig {
            brightness: 50,
            effect: EffectSpec::Zones {
                colors: [
                    Rgb::new(100, 0, 0),
                    Rgb::BLACK,
                    Rgb::new(0, 200, 0),
                    Rgb::new(0, 0, 40),
                ],
            },
            ..ProfileConfig::default()
        };
        assert_eq!(lighting_fields(&profile), [1, 3, 2, 7, 25, 50, 10]);
    }
}
