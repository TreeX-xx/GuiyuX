use super::*;

pub(super) fn sync_backdrop(hwnd: HWND) {
    if ISLAND.get() != hwnd {
        return;
    }
    let mut bounds = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut bounds) };
    backdrop::sync(hwnd, bounds, APPEARANCE_STYLE.get(), high_contrast());
}

// Glass affects the material plane. Icons and text retain their own alpha above it.
pub(super) fn present(hwnd: HWND) -> io::Result<()> {
    let rect = FRAME_RECT.get();
    let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
    if w <= 0 || h <= 0 {
        return Ok(());
    }
    let mut face = Bitmap::new(w, h)?;
    let style = APPEARANCE_STYLE.get();
    let high_contrast = high_contrast();
    if let Some(collapsed) = capsule::collapsed_surface(w, h) {
        let header = unsafe { GetDlgItem(hwnd, HEADER) };
        let focused = KEYBOARD.get()
            && unsafe {
                windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus() == header
            };
        let edge = nav::dock().edge;
        let hover = if nav::dock().mode == DockMode::AlwaysVisible {
            motion::strength(HEADER)
        } else {
            0.
        };
        match collapsed {
            CollapsedStyle::Arc => capsule::paint(
                &mut face,
                w,
                capsule::Outline::current(w, h),
                edge.vertical(),
                style.transparency,
                high_contrast,
                focused,
            ),
            CollapsedStyle::Notch => {
                let pressed = unsafe {
                    SendMessageW(header, BM_GETSTATE, 0, 0) & BST_PUSHED as isize != 0
                };
                capsule::paint_notch(
                    &mut face,
                    w,
                    h,
                    edge,
                    capsule::Outline::current(w, h),
                    style.transparency,
                    style.frosted,
                    high_contrast,
                    focused,
                    hover,
                    pressed,
                );
            }
            CollapsedStyle::Ghost => {
                capsule::paint_ghost(&mut face, w, h, edge, high_contrast, focused, hover);
            }
        }
    } else {
        let mut style = style;
        if high_contrast {
            style.transparency = 0;
        }
        paint_contents(hwnd, &mut face, w, h, style)?;
    }
    face.present(
        hwnd,
        Some(POINT {
            x: rect.left,
            y: rect.top,
        }),
        SIZE { cx: w, cy: h },
    )?;
    backdrop::sync(hwnd, rect, style, high_contrast);
    Ok(())
}

fn paint_contents(
    hwnd: HWND,
    face: &mut Bitmap,
    w: i32,
    h: i32,
    style: crate::config::Appearance,
) -> io::Result<()> {
    let mut ink = Bitmap::new(w, h)?;
    ink.pixels().fill(0);
    paint_background(face.dc, ink.dc, area(0, 0, w, h));
    unsafe {
        let mut current = RECT::default();
        GetWindowRect(hwnd, &mut current);
        for id in BUTTONS {
            let child = GetDlgItem(hwnd, id);
            if GetWindowLongW(child, GWL_STYLE) as u32 & WS_VISIBLE == 0 {
                continue;
            }
            let mut bounds = RECT::default();
            GetWindowRect(child, &mut bounds);
            let local = area(0, 0, bounds.right - bounds.left, bounds.bottom - bounds.top);
            for dc in [face.dc, ink.dc] {
                SaveDC(dc);
                SetViewportOrgEx(
                    dc,
                    bounds.left - current.left,
                    bounds.top - current.top,
                    null_mut(),
                );
                IntersectClipRect(dc, 0, 0, local.right, local.bottom);
            }
            let pressed = SendMessageW(child, BM_GETSTATE, 0, 0) & BST_PUSHED as isize != 0;
            let item = DRAWITEMSTRUCT {
                CtlID: id as u32,
                hwndItem: child,
                hDC: face.dc,
                rcItem: local,
                itemState: if pressed { ODS_SELECTED } else { 0 },
                ..Default::default()
            };
            draw(&item, ink.dc);
            for dc in [face.dc, ink.dc] {
                RestoreDC(dc, -1);
            }
        }
    }
    drag::paint_line(face.dc);

    finish(face, &mut ink, w, h, style, CONTENT_ALPHA.get());
    Ok(())
}

// Source-over for premultiplied BGRA, including the expand/collapse opacity.
pub(super) fn over(dst: u32, src: u32, opacity: u32) -> u32 {
    if src == 0 || opacity == 0 {
        return dst;
    }
    if opacity == 255 && src >> 24 == 255 {
        return src;
    }
    let rest = 255 - ((src >> 24) * opacity + 127) / 255;
    let channel = |shift: u32| {
        ((((src >> shift) & 255) * opacity + ((dst >> shift) & 255) * rest + 127) / 255).min(255)
    };
    channel(24) << 24 | channel(16) << 16 | channel(8) << 8 | channel(0)
}

fn frost(pixel: u32, x: i32, y: i32, w: i32, h: i32, radius: f32) -> u32 {
    let transmission = 255 - (pixel >> 24);
    if transmission == 0 {
        return pixel;
    }
    let top = (h - 1 - y) as u32 * 255 / h.max(1) as u32;
    // A soft halo hugging the outline: full sheen at the rim, fading to nothing
    // a few pixels inward, instead of a hard one-pixel white line. The interior
    // transmits the selected percentage of the background without a second coat.
    let edge_x = x.min(w - 1 - x);
    let edge_y = y.min(h - 1 - y);
    let depth = if (edge_x.min(edge_y) as f32) < radius && (edge_x.max(edge_y) as f32) < radius {
        let dx = radius - edge_x as f32 - 0.5;
        let dy = radius - edge_y as f32 - 0.5;
        radius - dx.hypot(dy)
    } else {
        edge_x.min(edge_y) as f32 + 0.5
    };
    let halo = (1. - depth / capsule::STYLE.rim_width).clamp(0., 1.);
    let sheen = (halo * halo * (60 + top / 3) as f32) as u32;
    over(pixel, 0xffd5e2ed, sheen * transmission / 255)
}

pub(super) fn finish(
    face: &mut Bitmap,
    ink: &mut Bitmap,
    w: i32,
    h: i32,
    style: crate::config::Appearance,
    opacity: u32,
) {
    let base = ink_pixel(BG, 255);
    let drawer_base = ink_pixel(DRAWER_BG, 255);
    let flat = glass::blend_pixel(base, BG, style.transparency, || None);
    let drawer_flat = glass::blend_pixel(drawer_base, DRAWER_BG, style.transparency, || None);
    let foreground = ink.pixels();
    let pixels = face.pixels();
    let shadow = u32::from(style.transparency.saturating_sub(50)) * 180 / 50;
    let radius = frame_radius();
    let rim_radius = (radius as f32).min(w.min(h) as f32 * 0.5);
    let margin = (rim_radius.max(capsule::STYLE.rim_width).ceil() as i32).max(1);
    for (y, row) in pixels.chunks_exact_mut(w as usize).enumerate() {
        let y = y as i32;
        let finish_material = |pixel, x| {
            if style.frosted && style.transparency > 0 {
                frost(pixel, x, y, w, h, rim_radius)
            } else {
                pixel
            }
        };
        // Most of the panel is the same tint and sheen across a scanline.
        let interior = finish_material(flat, w / 2);
        let drawer_interior = finish_material(drawer_flat, w / 2);
        for (x, pixel) in row.iter_mut().enumerate() {
            let i = y as usize * w as usize + x;
            let x = x as i32;
            let color = *pixel | 0xff000000;
            *pixel = if color == base {
                if x >= margin && x < w - margin {
                    interior
                } else {
                    finish_material(flat, x)
                }
            } else if color == drawer_base {
                if x >= margin && x < w - margin {
                    drawer_interior
                } else {
                    finish_material(drawer_flat, x)
                }
            } else {
                let material =
                    glass::blend_pixel(over(base, color, opacity), BG, style.transparency, || None);
                finish_material(material, x)
            };
            // At high transmission, a one-pixel dark edge retains legibility over
            // light windows. The glyph coverage itself stays untouched.
            if shadow > 0 && x > 0 && x + 1 < w && y > 0 && y + 1 < h {
                let side = (foreground[i - 1].max(foreground[i + 1]) >> 24) * 3 / 4;
                let above = (foreground[i + w as usize] >> 24) / 2;
                let below = foreground[i - w as usize] >> 24;
                let coverage = below.max(side).max(above);
                *pixel = over(
                    *pixel,
                    0xff11151a,
                    coverage * shadow * opacity / (255 * 255),
                );
            }
            *pixel = over(*pixel, foreground[i], opacity);
        }
    }
    clip_edges(pixels, w, h, radius);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_changes_leave_glyph_coverage_on_the_foreground() {
        let (w, h) = (112, 36);
        let r = area(0, 0, w, h);
        let mut face = Bitmap::new(w, h).unwrap();
        let mut ink = Bitmap::new(w, h).unwrap();
        ink.pixels().fill(0);
        island_text(ink.dc, r, "工具 83%", 16, INK, DT_CENTER);
        let glyphs = ink.pixels().to_vec();
        assert!(glyphs.iter().any(|p| p >> 24 == 255));
        assert!(glyphs.iter().any(|p| (1..255).contains(&(p >> 24))));
        for frosted in [false, true] {
            for transparency in [0, 37, 100] {
                let style = crate::config::Appearance {
                    frosted,
                    transparency,
                    ..Default::default()
                };
                let mut empty = Bitmap::new(w, h).unwrap();
                empty.pixels().fill(0);
                let mut material = Bitmap::new(w, h).unwrap();
                fill(material.dc, &r, BG);
                finish(&mut material, &mut empty, w, h, style, 255);
                fill(face.dc, &r, BG);
                finish(&mut face, &mut ink, w, h, style, 255);
                let actual = face.pixels();
                let background = material.pixels();
                assert_eq!(actual[0], 0);
                assert_ne!(background[(w * (h / 2) + 8) as usize] >> 24, 0);
                for (i, &glyph) in glyphs.iter().enumerate().filter(|(_, p)| **p >> 24 != 0) {
                    if transparency <= 50 || glyph >> 24 == 255 {
                        assert_eq!(actual[i], over(background[i], glyph, 255));
                    }
                }
            }
        }
    }
}
