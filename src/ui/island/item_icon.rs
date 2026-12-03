use super::*;
use std::{
    collections::VecDeque,
    path::Path,
    sync::mpsc::{self, Receiver, Sender},
};

// The window owns the cache. The Shell thread returns pixels, never a GDI or
// COM object. A slow icon provider may finish after the user has changed pages.
pub(super) const READY: u32 = WM_APP + 2;
pub(super) const PAINT_TIMER: usize = 6;
const CACHE_SIZE: usize = 96;

struct Icon(HICON);
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe { DestroyIcon(self.0) };
    }
}

struct Pixels {
    side: i32,
    bgra: Vec<u32>,
}

impl Pixels {
    fn load(path: &Path) -> Option<Self> {
        let name: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut info = SHFILEINFOW::default();
        unsafe {
            if SHGetFileInfoW(
                name.as_ptr(),
                0,
                &mut info,
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            ) == 0
                || info.hIcon.is_null()
            {
                return None;
            }
            let icon = Icon(info.hIcon);
            let side = GetSystemMetrics(SM_CXICON).clamp(16, 128);
            Self::from_icon(&icon, side)
        }
    }

    fn from_icon(icon: &Icon, side: i32) -> Option<Self> {
        unsafe {
            let mut dark = Bitmap::new(side, side).ok()?;
            let mut light = Bitmap::new(side, side).ok()?;
            dark.pixels().fill(0xff000000);
            light.pixels().fill(0xffffffff);
            for dc in [dark.dc, light.dc] {
                if DrawIconEx(dc, 0, 0, icon.0, side, side, 0, null_mut(), DI_NORMAL) == 0 {
                    return None;
                }
            }
            // Drawing on two mattes preserves both modern alpha and legacy
            // AND masks, including opaque black details in either kind of icon.
            let bgra = dark
                .pixels()
                .iter()
                .zip(light.pixels())
                .map(|(&black, white)| {
                    let transmission = (*white as u8).saturating_sub(black as u8);
                    (255 - u32::from(transmission)) << 24 | (black & 0x00ffffff)
                })
                .collect();
            Some(Self { side, bgra })
        }
    }

    fn sample(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.side || y >= self.side {
            return 0;
        }
        self.bgra[(y * self.side + x) as usize]
    }

    fn render(&self, size: i32, tilt: f32) -> Option<Bitmap> {
        let mut out = Bitmap::new(size, size).ok()?;
        let scale = self.side as f32 / (size as f32 * 0.74).min(26.);
        let center = (size - 1) as f32 * 0.5;
        let source_center = (self.side - 1) as f32 * 0.5;
        let (sin, cos) = tilt.sin_cos();
        for (y, row) in out.pixels().chunks_exact_mut(size as usize).enumerate() {
            let dy = (y as f32 - center) * scale;
            for (x, pixel) in row.iter_mut().enumerate() {
                let dx = (x as f32 - center) * scale;
                let u = source_center + cos * dx + sin * dy;
                let v = source_center - sin * dx + cos * dy;
                let (ix, iy) = (u.floor() as i32, v.floor() as i32);
                let (fx, fy) = (
                    ((u - ix as f32) * 256.) as u32,
                    ((v - iy as f32) * 256.) as u32,
                );
                *pixel = lerp(
                    lerp(self.sample(ix, iy), self.sample(ix + 1, iy), fx),
                    lerp(self.sample(ix, iy + 1), self.sample(ix + 1, iy + 1), fx),
                    fy,
                );
            }
        }
        Some(out)
    }
}

fn lerp(a: u32, b: u32, weight: u32) -> u32 {
    let channel = |shift: u32| {
        let from = (a >> shift) & 255;
        let to = (b >> shift) & 255;
        (from * (256 - weight) + to * weight + 128) >> 8
    };
    channel(24) << 24 | channel(16) << 16 | channel(8) << 8 | channel(0)
}

struct FileIcon {
    pixels: Pixels,
    upright: Option<(i32, Bitmap)>,
}

impl FileIcon {
    fn draw(&mut self, dc: HDC, rect: RECT, lift_y: f32) -> bool {
        let size = rect.right - rect.left;
        if size < 8 {
            return false;
        }
        if self.upright.as_ref().is_none_or(|(s, _)| *s != size) {
            self.upright = self.pixels.render(size, 0.).map(|bmp| (size, bmp));
        }
        if let Some((_, bmp)) = &self.upright {
            let dy = lift_y.round() as i32;
            let shifted = area(rect.left, rect.top + dy, rect.right, rect.bottom + dy);
            composite(dc, shifted, bmp);
            return true;
        }
        false
    }
}

type Loaded = (PathBuf, Option<Pixels>);

struct Loader {
    requests: Sender<PathBuf>,
    results: Receiver<Loaded>,
    visible: Vec<PathBuf>,
    busy: bool,
    icons: VecDeque<(PathBuf, Option<FileIcon>)>,
}

impl Loader {
    fn start(hwnd: HWND) -> io::Result<Self> {
        let (requests, jobs) = mpsc::channel::<PathBuf>();
        let (done, results) = mpsc::channel();
        let window = hwnd as usize;
        std::thread::Builder::new()
            .name("GuiyuX shell icons".into())
            .spawn(move || {
                let apartment = crate::shell::Apartment::open();
                for path in jobs {
                    let pixels = apartment.as_ref().ok().and_then(|_| Pixels::load(&path));
                    if done.send((path, pixels)).is_err() {
                        break;
                    }
                    unsafe { PostMessageW(window as HWND, READY, 0, 0) };
                }
            })?;
        Ok(Self {
            requests,
            results,
            visible: Vec::new(),
            busy: false,
            icons: VecDeque::new(),
        })
    }

    fn request_next(&mut self) {
        if !self.busy
            && let Some(path) = self
                .visible
                .iter()
                .find(|p| !self.icons.iter().any(|(key, _)| key == *p))
        {
            self.busy = self.requests.send(path.clone()).is_ok();
        }
    }

    fn set_visible(&mut self, paths: Vec<PathBuf>) {
        if self.visible != paths {
            for path in &paths {
                if let Some(i) = self.icons.iter().position(|(key, _)| key == path)
                    && let Some(entry) = self.icons.remove(i)
                {
                    self.icons.push_back(entry);
                }
            }
            self.visible = paths;
            self.request_next();
        }
    }

    fn receive(&mut self) -> bool {
        let Ok((path, pixels)) = self.results.try_recv() else {
            return false;
        };
        self.busy = false;
        let redraw = pixels.is_some() && self.visible.contains(&path);
        if self.icons.len() == CACHE_SIZE
            && let Some(pos) = self
                .icons
                .iter()
                .position(|(key, _)| !self.visible.contains(key))
        {
            self.icons.remove(pos);
        }
        self.icons.push_back((
            path,
            pixels.map(|pixels| FileIcon {
                pixels,
                upright: None,
            }),
        ));
        self.request_next();
        redraw
    }
}

thread_local! {
    static LOADER: RefCell<Option<Loader>> = const { RefCell::new(None) };
    static PAINT_DUE: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn set_visible(hwnd: HWND, paths: Vec<PathBuf>) {
    LOADER.with_borrow_mut(|slot| {
        if slot.is_none() && !paths.is_empty() {
            *slot = Loader::start(hwnd).ok();
        }
        if let Some(loader) = slot {
            loader.set_visible(paths);
        }
    });
}

pub(super) fn receive(hwnd: HWND) {
    if LOADER.with_borrow_mut(|slot| slot.as_mut().is_some_and(Loader::receive)) && !PAINT_DUE.get()
    {
        // A pageful of fast Shell replies shares the next animation or timer frame.
        if unsafe { SetTimer(hwnd, PAINT_TIMER, 16, None) } != 0 {
            PAINT_DUE.set(true);
        } else {
            schedule_frame(hwnd);
        }
    }
}

pub(super) fn clear_paint_timer(hwnd: HWND) {
    if PAINT_DUE.replace(false) {
        unsafe { KillTimer(hwnd, PAINT_TIMER) };
    }
}

pub(super) fn reset() {
    LOADER.take();
}

pub(super) fn draw(dc: HDC, path: &Path, rect: RECT, lift_y: f32) -> bool {
    LOADER.with_borrow_mut(|slot| {
        slot.as_mut()
            .and_then(|loader| loader.icons.iter_mut().find(|(key, _)| key == path))
            .and_then(|(_, icon)| icon.as_mut())
            .is_some_and(|icon| icon.draw(dc, rect, lift_y))
    })
}

pub(crate) fn png_data_uri(path: &Path) -> Option<String> {
    let cached = LOADER.with_borrow(|slot| {
        slot.as_ref()
            .and_then(|loader| loader.icons.iter().find(|(key, _)| key == path))
            .and_then(|(_, icon)| icon.as_ref())
            .map(|icon| encode_png_rgba(icon.pixels.side as u32, &icon.pixels.bgra))
    });
    let png = match cached {
        Some(bytes) => bytes,
        None => {
            let pixels = Pixels::load(path)?;
            encode_png_rgba(pixels.side as u32, &pixels.bgra)
        }
    };
    Some(format!("data:image/png;base64,{}", base64_encode(&png)))
}

fn encode_png_rgba(side: u32, bgra: &[u32]) -> Vec<u8> {
    let s = side as usize;
    let mut raw = Vec::with_capacity(s * (1 + s * 4));
    for row in bgra.chunks_exact(s) {
        raw.push(0); // filter type: None
        for &px in row {
            let a = (px >> 24) & 0xff;
            if a == 0 {
                raw.extend_from_slice(&[0, 0, 0, 0]);
            } else if a == 255 {
                raw.extend_from_slice(&[
                    ((px >> 16) & 0xff) as u8,
                    ((px >> 8) & 0xff) as u8,
                    (px & 0xff) as u8,
                    255,
                ]);
            } else {
                let unpremul = |c: u32| ((c * 255 + a / 2) / a).min(255) as u8;
                raw.extend_from_slice(&[
                    unpremul((px >> 16) & 0xff),
                    unpremul((px >> 8) & 0xff),
                    unpremul(px & 0xff),
                    a as u8,
                ]);
            }
        }
    }
    let mut zlib = Vec::with_capacity(raw.len() + 32);
    zlib.extend_from_slice(&[0x78, 0x01]);
    let chunks = raw.chunks(65535);
    let total = chunks.len();
    for (idx, chunk) in chunks.enumerate() {
        zlib.push(u8::from(idx + 1 == total));
        let len = chunk.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(chunk);
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut out = Vec::with_capacity(zlib.len() + 64);
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&side.to_be_bytes());
    ihdr[4..8].copy_from_slice(&side.to_be_bytes());
    ihdr[8] = 8; // 8-bit depth
    ihdr[9] = 6; // RGBA
    push_png_chunk(&mut out, *b"IHDR", &ihdr);
    push_png_chunk(&mut out, *b"IDAT", &zlib);
    push_png_chunk(&mut out, *b"IEND", &[]);
    out
}

fn push_png_chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&kind);
    out.extend_from_slice(data);
    let crc = crc32(&kind, data);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn crc32(kind: &[u8; 4], data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &b in kind.iter().chain(data.iter()) {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 { u32::from(chunk[1]) } else { 0 };
        let b2 = if chunk.len() > 2 { u32::from(chunk[2]) } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests;
