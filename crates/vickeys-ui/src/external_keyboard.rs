//! External keyboard lighting capabilities shared by the editor and the device backend.
mod ry5088;

use vickeys_core::Rgb;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum StaticColor {
    Red,
    Green,
    Blue,
    White,
}

impl StaticColor {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Red => "Kırmızı",
            Self::Green => "Yeşil",
            Self::Blue => "Mavi",
            Self::White => "Beyaz",
        }
    }

    pub(crate) const fn rgb(self) -> Rgb {
        match self {
            Self::Red => Rgb::new(255, 0, 0),
            Self::Green => Rgb::new(0, 255, 0),
            Self::Blue => Rgb::new(0, 0, 255),
            Self::White => Rgb::WHITE,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Connection {
    Disconnected,
    NeedsPermission,
    Multiple,
    Ready(&'static [StaticColor]),
}

impl Connection {
    pub(crate) fn palette(self) -> &'static [StaticColor] {
        match self {
            Self::Ready(colors) => colors,
            _ => &[],
        }
    }
}

pub(crate) fn connection() -> Connection {
    ry5088::connection()
}

pub(crate) fn apply_static(color: StaticColor, brightness: u8) -> Result<(), String> {
    ry5088::apply_static(color, brightness)
}
