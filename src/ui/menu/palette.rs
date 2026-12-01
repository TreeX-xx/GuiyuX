use super::*;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};

pub(super) struct Palette {
    pub face: u32,
    pub border: u32,
    pub hover: u32,
    pub divider: u32,
    pub text: u32,
    pub icon: u32,
    pub danger: u32,
}

// Design colours are written as sRGB, while GDI expects a COLORREF.
const fn rgb(value: u32) -> u32 {
    (value & 0xff) << 16 | (value & 0xff00) | (value >> 16)
}

pub(super) const LIGHT: Palette = Palette {
    face: rgb(0xffffff),
    border: rgb(0xebecf0),
    hover: rgb(0xd4e2ff),
    divider: rgb(0xebecf0),
    text: rgb(0x080808),
    icon: rgb(0x6c707e),
    danger: rgb(0xdb3b4b),
};

pub(super) const DARK: Palette = Palette {
    face: rgb(0x2b2d30),
    border: rgb(0x43454a),
    hover: rgb(0x2e436e),
    divider: rgb(0x393b40),
    text: rgb(0xdfe1e5),
    icon: rgb(0xced0d6),
    danger: rgb(0xff8d80),
};

pub(super) fn system() -> &'static Palette {
    let mut light = 1u32;
    let mut bytes = size_of::<u32>() as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows_sys::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            windows_sys::w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut light as *mut u32).cast(),
            &mut bytes,
        )
    };
    if result == ERROR_SUCCESS && light == 0 {
        &DARK
    } else {
        &LIGHT
    }
}
