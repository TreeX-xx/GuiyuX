// Unified vector artwork for the island bar and drawer.
// See .agents/notes/ui-redesign.md.
use super::*;

// Draw symbols and transient hover surfaces on the same subpixel grid.
const SCALE: i32 = 6;
const WHITE: u32 = 0xffffff;
// Keep a corner-bound plate the same distance from the panel edge as its sides.
const PLATE_MARGIN: f32 = 1.5;

// The expanded panel in the control's local coordinates. Plate corners near
// the panel rim follow its curve instead of being cut by it afterwards.
#[derive(Clone, Copy)]
pub(super) struct Panel {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub radius: f32,
}

impl Panel {
    fn region(self) -> HRGN {
        let radius = (self.radius - PLATE_MARGIN).max(0.);
        unsafe {
            CreateRoundRectRgn(
                px(self.left + PLATE_MARGIN),
                px(self.top + PLATE_MARGIN),
                px(self.right - PLATE_MARGIN) + 1,
                px(self.bottom - PLATE_MARGIN) + 1,
                px(2. * radius),
                px(2. * radius),
            )
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum Symbol {
    Category(crate::collection::Category),
    System(crate::collection::SystemShortcut),
    CustomFolder,
    Directory,
    File,
    More,
    Less,
    Collapse(DockEdge),
    Back,
    Prev,
    Next,
    Settings,
    Search,
}

#[derive(Clone, Copy)]
pub(super) struct Icon<'a> {
    pub symbol: Symbol,
    pub file: Option<&'a std::path::Path>,
}

pub(super) fn mix(a: u32, b: u32, t: f32) -> u32 {
    let channel = |shift: u32| {
        let from = ((a >> shift) & 255) as f32;
        let to = ((b >> shift) & 255) as f32;
        (from + (to - from) * t).round() as u32
    };
    channel(0) | (channel(8) << 8) | (channel(16) << 16)
}

fn px(value: f32) -> i32 {
    (value * SCALE as f32).round() as i32
}

fn plate(dc: HDC, bounds: [f32; 4], radius: f32, color: u32, panel: Option<Panel>) {
    let [x, y, w, h] = bounds;
    unsafe {
        let region = CreateRoundRectRgn(
            px(x),
            px(y),
            px(x + w) + 1,
            px(y + h) + 1,
            px(2. * radius),
            px(2. * radius),
        );
        if region.is_null() {
            return;
        }
        if let Some(panel) = panel {
            let rim = panel.region();
            if !rim.is_null() {
                CombineRgn(region, region, rim, RGN_AND);
                DeleteObject(rim);
            }
        }
        let brush = CreateSolidBrush(color);
        if !brush.is_null() {
            FillRgn(dc, region, brush);
            DeleteObject(brush);
        }
        DeleteObject(region);
    }
}

fn pen(width: f32, color: u32) -> HPEN {
    let brush = LOGBRUSH {
        lbStyle: BS_SOLID,
        lbColor: color,
        lbHatch: 0,
    };
    unsafe {
        ExtCreatePen(
            (PS_GEOMETRIC | PS_SOLID | PS_ENDCAP_ROUND | PS_JOIN_ROUND) as u32,
            px(width) as u32,
            &brush,
            0,
            null_mut(),
        )
    }
}

fn mark(dc: HDC, symbol: Symbol, cx: f32, cy: f32, size: f32) {
    use crate::collection::Category::*;
    let point = |x: f32, y: f32| POINT {
        x: px(cx + (x - 12.0) * size / 24.0),
        y: px(cy + (y - 12.0) * size / 24.0),
    };
    let line = |coords: &[(i32, i32)]| {
        let pts: Vec<_> = coords
            .iter()
            .map(|&(x, y)| point(x as f32, y as f32))
            .collect();
        unsafe {
            Polyline(dc, pts.as_ptr(), pts.len() as i32);
        }
    };
    let rect = |l, t, r, b, radius: f32| {
        let a = point(l, t);
        let b = point(r, b);
        let round = px(radius * size / 24.0);
        unsafe {
            RoundRect(dc, a.x, a.y, b.x, b.y, round, round);
        }
    };
    unsafe {
        let state = SaveDC(dc);
        if state == 0 {
            return;
        }
        let stroke = pen(1.75 * size / 24.0, WHITE);
        SelectObject(dc, stroke);
        SelectObject(dc, GetStockObject(NULL_BRUSH));
        match symbol {
            Symbol::Category(Office) => line(&[
                (4, 4),
                (20, 4),
                (20, 15),
                (11, 15),
                (6, 20),
                (6, 15),
                (4, 15),
                (4, 4),
            ]),
            Symbol::Category(Assistant) => line(&[
                (12, 2),
                (15, 9),
                (22, 12),
                (15, 15),
                (12, 22),
                (9, 15),
                (2, 12),
                (9, 9),
                (12, 2),
            ]),
            Symbol::Category(Developer) => {
                line(&[(7, 7), (2, 12), (7, 17)]);
                line(&[(14, 4), (10, 20)]);
                line(&[(17, 7), (22, 12), (17, 17)]);
            }
            Symbol::Category(Design) => {
                line(&[(4, 20), (5, 15), (17, 3), (21, 7), (9, 19), (4, 20)]);
                line(&[(14, 6), (18, 10)]);
            }
            Symbol::Category(Utilities) => {
                line(&[(3, 8), (21, 8)]);
                line(&[(8, 5), (8, 11)]);
                line(&[(3, 16), (21, 16)]);
                line(&[(16, 13), (16, 19)]);
            }
            Symbol::Category(Documents) => {
                line(&[(5, 3), (14, 3), (19, 8), (19, 21), (5, 21), (5, 3)]);
                line(&[(14, 3), (14, 8), (19, 8)]);
                line(&[(8, 13), (16, 13)]);
                line(&[(8, 17), (13, 17)]);
            }
            Symbol::Category(Images) => {
                rect(5., 4., 9., 8., 4.);
                line(&[(2, 19), (9, 12), (13, 16), (17, 10), (22, 16)]);
            }
            Symbol::Category(Media) => line(&[(7, 3), (21, 12), (7, 21), (7, 3)]),
            Symbol::Category(Archives) => {
                rect(3., 4., 21., 8., 1.);
                line(&[(5, 9), (5, 20), (19, 20), (19, 9)]);
                line(&[(10, 13), (14, 13)]);
            }
            Symbol::Category(Folders) => {
                line(&[(3, 5), (9, 5), (12, 8), (21, 8), (21, 19), (3, 19), (3, 5)])
            }
            Symbol::Category(Other) => {
                line(&[
                    (3, 13),
                    (7, 6),
                    (17, 6),
                    (21, 13),
                    (21, 19),
                    (3, 19),
                    (3, 13),
                    (8, 13),
                    (10, 15),
                    (14, 15),
                    (16, 13),
                    (21, 13),
                ]);
            }
            // Custom collection folder: folder silhouette with an inner bookmark ribbon.
            Symbol::CustomFolder => {
                line(&[(3, 5), (9, 5), (12, 8), (21, 8), (21, 19), (3, 19), (3, 5)]);
                line(&[(13, 8), (13, 15), (15, 13), (17, 15), (17, 8)]);
            }
            // Pinned local directory fallback: open folder with tilted front flap.
            Symbol::Directory => {
                line(&[(3, 6), (9, 6), (11, 9), (19, 9), (19, 12)]);
                line(&[(3, 6), (3, 19), (19, 19), (22, 12), (6, 12), (3, 19)]);
            }
            // Pinned generic file fallback: folded sheet without text lines.
            Symbol::File => {
                line(&[(6, 3), (14, 3), (19, 8), (19, 21), (6, 21), (6, 3)]);
                line(&[(14, 3), (14, 8), (19, 8)]);
            }
            // 2x2 grid mark — clearly distinct from Other (inbox) and Less.
            Symbol::More => {
                rect(4., 4., 10., 10., 2.);
                rect(14., 4., 20., 10., 2.);
                rect(4., 14., 10., 20., 2.);
                rect(14., 14., 20., 20., 2.);
            }
            Symbol::Less => {
                line(&[(6, 12), (18, 12)]);
            }
            // Dock-edge collapse: chevron pointing to an edge bar (distinct from Back/Prev/Next).
            Symbol::Collapse(DockEdge::Top) => {
                line(&[(5, 6), (19, 6)]);
                line(&[(7, 16), (12, 11), (17, 16)]);
            }
            Symbol::Collapse(DockEdge::Bottom) => {
                line(&[(7, 8), (12, 13), (17, 8)]);
                line(&[(5, 18), (19, 18)]);
            }
            Symbol::Collapse(DockEdge::Left) => {
                line(&[(6, 5), (6, 19)]);
                line(&[(16, 7), (11, 12), (16, 17)]);
            }
            Symbol::Collapse(DockEdge::Right) => {
                line(&[(8, 7), (13, 12), (8, 17)]);
                line(&[(18, 5), (18, 19)]);
            }
            // Back arrow with horizontal stem.
            Symbol::Back => {
                line(&[(19, 12), (5, 12)]);
                line(&[(11, 6), (5, 12), (11, 18)]);
            }
            Symbol::Prev => line(&[(15, 6), (9, 12), (15, 18)]),
            Symbol::Next => line(&[(9, 6), (15, 12), (9, 18)]),
            // 6-tooth continuous cog silhouette + center bore (unmistakable Settings gear).
            Symbol::Settings => {
                rect(8.9, 8.9, 15.1, 15.1, 6.2);
                let mut pts = Vec::with_capacity(31);
                for k in 0..6 {
                    let base = -90.0_f32 + k as f32 * 60.0;
                    for (offset, radius) in [
                        (-20.0_f32, 6.7_f32),
                        (-11.0, 9.7),
                        (11.0, 9.7),
                        (20.0, 6.7),
                        (30.0, 6.5),
                    ] {
                        let rad = (base + offset).to_radians();
                        pts.push(point(12.0 + rad.cos() * radius, 12.0 + rad.sin() * radius));
                    }
                }
                pts.push(pts[0]);
                Polyline(dc, pts.as_ptr(), pts.len() as i32);
            }
            Symbol::Search => {
                rect(4., 4., 16., 16., 12.);
                line(&[(15, 15), (20, 20)]);
            }
            // Built-in Windows system location shortcuts (1:1 with settings/src/components.jsx).
            Symbol::System(crate::collection::SystemShortcut::ThisPc) => {
                rect(3., 4., 21., 15., 2.);
                line(&[(12, 15), (12, 19)]);
                line(&[(8, 19), (16, 19)]);
            }
            Symbol::System(crate::collection::SystemShortcut::RecycleBin) => {
                line(&[(4, 7), (20, 7)]);
                line(&[(9, 7), (9, 4), (15, 4), (15, 7)]);
                line(&[(6, 7), (7, 20), (17, 20), (18, 7)]);
                line(&[(10, 11), (10, 16)]);
                line(&[(14, 11), (14, 16)]);
            }
            Symbol::System(crate::collection::SystemShortcut::ControlPanel) => {
                rect(3., 3., 21., 21., 18.);
                rect(10.5, 13.5, 13.5, 16.5, 3.);
                line(&[(13, 14), (17, 9)]);
                line(&[(12, 6), (12, 7)]);
                line(&[(7, 9), (8, 10)]);
            }
            Symbol::System(crate::collection::SystemShortcut::WindowsSettings) => {
                rect(3.5, 4.5, 20.5, 10.5, 6.);
                rect(15., 5.75, 18.5, 9.25, 3.5);
                rect(3.5, 13.5, 20.5, 19.5, 6.);
                rect(5.5, 14.75, 9., 18.25, 3.5);
            }
            Symbol::System(crate::collection::SystemShortcut::Network) => {
                rect(9.5, 3., 14.5, 8., 2.);
                rect(3.5, 16., 8.5, 21., 2.);
                rect(15.5, 16., 20.5, 21., 2.);
                line(&[(12, 8), (12, 12)]);
                line(&[(6, 16), (6, 12), (18, 12), (18, 16)]);
            }
            Symbol::System(crate::collection::SystemShortcut::Downloads) => {
                line(&[(12, 4), (12, 15)]);
                line(&[(8, 11), (12, 15), (16, 11)]);
                line(&[(4, 15), (4, 19), (20, 19), (20, 15)]);
            }
        }
        RestoreDC(dc, state);
        DeleteObject(stroke);
    }
}

// Average actual coverage in the 32-bit image. A display-dependent HALFTONE
// stretch can introduce a dither pattern across low-contrast hover surfaces.
fn resolve(samples: &[u32], w: usize, h: usize) -> Vec<u32> {
    let scale = SCALE as usize;
    let stride = w * scale;
    let count = (scale * scale) as u32;
    let mut pixels = vec![0; w * h];
    for (rows, output) in samples
        .chunks_exact(stride * scale)
        .zip(pixels.chunks_exact_mut(w))
    {
        for (x, pixel) in output.iter_mut().enumerate() {
            let (mut r, mut g, mut b) = (0, 0, 0);
            for row in rows.chunks_exact(stride) {
                for color in &row[x * scale..(x + 1) * scale] {
                    r += (color >> 16) & 255;
                    g += (color >> 8) & 255;
                    b += color & 255;
                }
            }
            *pixel = (((r + count / 2) / count) << 16)
                | (((g + count / 2) / count) << 8)
                | ((b + count / 2) / count);
        }
    }
    pixels
}

#[derive(Clone, Copy, PartialEq)]
struct Glyph {
    symbol: Symbol,
    w: i32,
    h: i32,
    size: f32,
    offset_y: i32,
    color: u32,
}

impl Glyph {
    fn paint(self, dc: HDC, rect: RECT) {
        if self.size <= 1. || self.w <= 0 || self.h <= 0 {
            return;
        }
        let render = || {
            let sw = self.w * SCALE;
            let sh = self.h * SCALE;
            let mut mask = Bitmap::new(sw, sh).ok()?;
            unsafe { PatBlt(mask.dc, 0, 0, sw, sh, BLACKNESS) };
            mark(
                mask.dc,
                self.symbol,
                self.w as f32 / 2.,
                self.h as f32 / 2. + self.offset_y as f32 * 0.5,
                self.size,
            );
            let mut layer = Bitmap::new(self.w, self.h).ok()?;
            let samples = mask.pixels();
            let count = (SCALE * SCALE) as u32;
            for (y, row) in layer.pixels().chunks_exact_mut(self.w as usize).enumerate() {
                for (x, pixel) in row.iter_mut().enumerate() {
                    let start = (y * sw as usize + x) * SCALE as usize;
                    let mut sum = 0;
                    for sy in 0..SCALE as usize {
                        let i = start + sy * sw as usize;
                        sum += samples[i..i + SCALE as usize]
                            .iter()
                            .map(|p| p & 255)
                            .sum::<u32>();
                    }
                    *pixel = ink_pixel(self.color, (sum + count / 2) / count);
                }
            }
            Some(layer)
        };
        GLYPHS.with_borrow_mut(|cache| cache.paint(dc, rect, self, render));
    }
}
thread_local! { static GLYPHS: RefCell<RasterCache<Glyph,96>> = const { RefCell::new(RasterCache::new()) }; }

// Soft squircle container behind vector category icons so they match the visual
// weight of native Shell app bitmaps.
fn paint_squircle(ink: HDC, rect: RECT, color: u32, alpha: u32) {
    let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
    if w < 12 || h < 12 {
        return;
    }
    let Ok(mut image) = Bitmap::new(w, h) else {
        return;
    };
    let premul = ink_pixel(color, alpha);
    image.pixels().fill(premul);
    clip_edges(image.pixels(), w, h, (w.min(h) / 3).max(6));
    composite(ink, rect, &image);
}

pub(super) fn draw(
    target: HDC,
    ink: HDC,
    rect: RECT,
    symbol: Symbol,
    hover: f32,
    focused: bool,
    pressed: bool,
    surface_bg: u32,
    panel: Option<Panel>,
) {
    let active = if focused || pressed { 1. } else { hover };
    if active > 0. {
        paint_control(target, rect, surface_bg, |dc, w, h| {
            if w > 4. && h > 2. {
                let shade = mix(surface_bg, if focused { FOCUS_BG } else { HOVER_BG }, active);
                plate(
                    dc,
                    [1.5, 1., w - 3., h - 2.],
                    ROW_RADIUS as f32,
                    shade,
                    panel,
                );
            }
        });
    } else {
        fill(target, &rect, surface_bg);
    }
    let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
    let subtle = matches!(
        symbol,
        Symbol::Collapse(_) | Symbol::Back | Symbol::Prev | Symbol::Next | Symbol::Settings
    );
    let base_size = match symbol {
        Symbol::Settings => 18.0_f32,
        Symbol::Collapse(_) | Symbol::Back | Symbol::Prev | Symbol::Next => 16.0_f32,
        _ => 22.0_f32,
    };
    Glyph {
        symbol,
        w,
        h,
        size: base_size.min((w.min(h) - 4) as f32),
        offset_y: if pressed { 1 } else { 0 },
        color: mix(if subtle { MUTED } else { SILVER }, WHITE, active),
    }
    .paint(ink, rect);
}

pub(super) fn header_icon(ink: HDC, rect: RECT, symbol: Symbol, color: u32) {
    let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
    Glyph {
        symbol,
        w,
        h,
        size: (w.min(h) as f32 * 0.85).min(15.0),
        offset_y: 0,
        color,
    }
    .paint(ink, rect);
}

pub(super) fn tile_background(
    target: HDC,
    rect: RECT,
    hover: f32,
    focused: bool,
    pressed: bool,
    selected: bool,
    accent: u32,
    surface_bg: u32,
    panel: Option<Panel>,
) {
    if hover <= 0.0 && !focused && !pressed && !selected {
        fill(target, &rect, surface_bg);
        return;
    }
    let strength = if pressed || focused || selected {
        1.0
    } else {
        hover
    };
    let tint = if focused {
        FOCUS_BG
    } else if selected {
        mix(surface_bg, accent, 0.16)
    } else {
        HOVER_BG
    };
    let shade = mix(surface_bg, tint, strength);
    paint_control(target, rect, surface_bg, |dc, w, h| {
        plate(
            dc,
            [0.5, 1.0, w - 1.0, h - 2.0],
            ROW_RADIUS as f32,
            shade,
            panel,
        );
    });
}

pub(super) fn emblem(
    ink: HDC,
    rect: RECT,
    icon: Icon<'_>,
    accent: u32,
    color: u32,
    lift_y: f32,
    squircle: bool,
    dimmed: bool,
) {
    if let Some(path) = icon.file
        && item_icon::draw(ink, path, rect, lift_y)
    {
        return;
    }
    let dy = lift_y.round() as i32;
    let shifted = area(rect.left, rect.top + dy, rect.right, rect.bottom + dy);
    if squircle {
        let side = (shifted.right - shifted.left).min(shifted.bottom - shifted.top);
        let box_side = (side - 2).clamp(20, 30);
        let bx = shifted.left + (shifted.right - shifted.left - box_side) / 2;
        let by = shifted.top + (shifted.bottom - shifted.top - box_side) / 2;
        let bg = mix(PLATE_BG, accent, if dimmed { 0.06 } else { 0.16 });
        paint_squircle(
            ink,
            area(bx, by, bx + box_side, by + box_side),
            bg,
            if dimmed { 145 } else { 215 },
        );
    }
    let (w, h) = (shifted.right - shifted.left, shifted.bottom - shifted.top);
    Glyph {
        symbol: icon.symbol,
        w,
        h,
        size: w.min(h) as f32 * if squircle { 0.56 } else { 0.70 },
        offset_y: 0,
        color: if dimmed { mix(MUTED, color, 0.45) } else { color },
    }
    .paint(ink, shifted);
}

// Subtle indicator dot anchored beside the top-right of a pinned item's icon.
pub(super) fn pinned_dot(ink: HDC, x: i32, y: i32) {
    let side = 6;
    let Ok(mut image) = Bitmap::new(side, side) else {
        return;
    };
    image.pixels().fill(ink_pixel(ACCENT, 235));
    clip_edges(image.pixels(), side, side, side / 2);
    composite(ink, area(x, y, x + side, y + side), &image);
}

// Compact numeric count chip rendered at the top-right corner of non-empty group tiles.
pub(super) fn count_chip(ink: HDC, right: i32, top: i32, count: usize) {
    if count == 0 {
        return;
    }
    let label = if count > 99 {
        "99+".to_owned()
    } else {
        count.to_string()
    };
    let w = (10 + label.len() as i32 * 6).clamp(16, 30);
    let h = 14;
    let rect = area(right - w - 3, top + 3, right - 3, top + 3 + h);
    let Ok(mut bg) = Bitmap::new(w, h) else {
        return;
    };
    bg.pixels().fill(ink_pixel(BG, 210));
    clip_edges(bg.pixels(), w, h, h / 2);
    composite(ink, rect, &bg);
    island_text(ink, rect, &label, 10, SILVER, DT_CENTER);
}

// Pagination dots centered in the drawer footer.
pub(super) fn pagination_dots(ink: HDC, rect: RECT, page: usize, total: usize) {
    if total <= 1 {
        return;
    }
    let shown = total.min(7);
    let dot_h = 5;
    let active_w = 14;
    let dot_w = 5;
    let gap = 5;
    let total_w = (shown as i32 - 1) * (dot_w + gap) + active_w;
    let start_x = rect.left + (rect.right - rect.left - total_w) / 2;
    let y = rect.top + (rect.bottom - rect.top - dot_h) / 2;
    let active_slot = if total <= shown {
        page
    } else {
        (page * (shown - 1)) / (total - 1)
    };
    let mut x = start_x;
    for i in 0..shown {
        let is_active = i == active_slot;
        let w = if is_active { active_w } else { dot_w };
        if let Ok(mut bmp) = Bitmap::new(w, dot_h) {
            bmp.pixels().fill(ink_pixel(
                if is_active { ACCENT } else { MUTED },
                if is_active { 245 } else { 150 },
            ));
            clip_edges(bmp.pixels(), w, dot_h, dot_h / 2);
            composite(ink, area(x, y, x + w, y + dot_h), &bmp);
        }
        x += w + gap;
    }
}

fn paint_control(target: HDC, rect: RECT, surface_bg: u32, paint: impl FnOnce(HDC, f32, f32)) {
    let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
    if w <= 0 || h <= 0 {
        return;
    }
    unsafe {
        let (sw, sh) = (w * SCALE, h * SCALE);
        let Ok(mut bitmap) = Bitmap::new(sw, sh) else {
            return;
        };
        let dc = bitmap.dc;
        fill(
            dc,
            &RECT {
                left: 0,
                top: 0,
                right: sw,
                bottom: sh,
            },
            surface_bg,
        );
        paint(dc, w as f32, h as f32);
        let pixels = resolve(bitmap.pixels(), w as usize, h as usize);
        SetDIBitsToDevice(
            target,
            rect.left,
            rect.top,
            w as u32,
            h as u32,
            0,
            0,
            0,
            h as u32,
            pixels.as_ptr().cast(),
            &bitmap_info(w, h),
            DIB_RGB_COLORS,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_plate_has_partial_coverage_and_returns_to_idle() {
        let rect = RECT {
            left: 0,
            top: 0,
            right: 48,
            bottom: 40,
        };
        let mut frame = Bitmap::new(48, 40).unwrap();
        let render = |frame: &mut Bitmap, hover| {
            draw(
                frame.dc,
                frame.dc,
                rect,
                Symbol::Category(crate::collection::Category::Media),
                hover,
                false,
                false,
                BG,
                None,
            );
            frame.pixels().to_vec()
        };
        let idle = render(&mut frame, 0.0);
        let levels =
            [0.0, 0.25, 0.5, 0.75, 1.0].map(|hover| render(&mut frame, hover)[20 * 48 + 4] & 255);
        assert!(levels.windows(2).all(|p| p[0] < p[1]));

        let hot = render(&mut frame, 1.0);
        assert_eq!(hot[10 * 48 + 4], hot[30 * 48 + 4]);
        assert_eq!(hot[0], idle[0]);
        assert_eq!(render(&mut frame, 0.0), idle);
    }

    #[test]
    fn end_plates_follow_the_panel_rim_instead_of_being_cut_by_it() {
        const W: usize = 64;
        const H: usize = 50;
        let rect = RECT {
            left: 0,
            top: 0,
            right: W as i32,
            bottom: H as i32,
        };
        let mut frame = Bitmap::new(W as i32, H as i32).unwrap();
        let symbol = Symbol::Category(crate::collection::Category::Media);
        let mut render = |panel| {
            draw(
                frame.dc,
                frame.dc,
                rect,
                symbol,
                1.,
                false,
                false,
                BG,
                panel,
            );
            frame.pixels().to_vec()
        };
        let loose = render(None);
        let fitted = render(Some(Panel {
            left: 0.,
            top: -6.,
            right: 99.,
            bottom: 56.,
            radius: 32.,
        }));
        let at = |pixels: &[u32], x: usize, y: usize| {
            let color = pixels[y * W + x] & 0xffffff;
            (color & 0xff) << 16 | (color & 0xff00) | (color >> 16)
        };
        assert_eq!(at(&loose, 8, 1), HOVER_BG);
        assert_eq!(at(&fitted, 8, 1), BG);
        assert_eq!(at(&fitted, 20, 1), HOVER_BG);
    }

    #[test]
    fn the_open_category_keeps_a_selection_plate_without_underline() {
        const W: usize = 64;
        const H: usize = 50;
        let rect = area(0, 0, W as i32, H as i32);
        let mut frame = Bitmap::new(W as i32, H as i32).unwrap();
        let accent = hue(crate::collection::Category::Developer);
        let mut render = |selected| {
            tile_background(frame.dc, rect, 0., false, false, selected, accent, BG, None);
            frame.pixels().to_vec()
        };
        let at = |pixels: &[u32], x: usize, y: usize| {
            let color = pixels[y * W + x] & 0xffffff;
            (color & 0xff) << 16 | (color & 0xff00) | (color >> 16)
        };
        let idle = render(false);
        assert_eq!(at(&idle, W / 2, H / 2), BG);
        let open = render(true);
        let plate = mix(BG, accent, 0.16);
        assert_eq!(at(&open, W / 2, H / 2), plate);
        assert_eq!(at(&open, W / 2, H - 3), plate);
        assert_eq!(at(&open, 8, H - 3), plate);
    }
}
