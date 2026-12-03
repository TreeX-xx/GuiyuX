// The settings preview and the desktop capsule share assets/dock-capsule.json.
// See .agents/notes/module.md#灵动岛与菜单外观.
use super::*;
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Style {
    length: i32,
    depth: i32,
    side_length: i32,
    side_depth: i32,
    peek: i32,
    fill: [u8; 3],
    rim_alpha: u32,
    pub(super) rim_width: f32,
}

pub(super) static STYLE: LazyLock<Style> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../assets/dock-capsule.json"))
        .expect("dock capsule style")
});

impl Style {
    pub(super) fn tucked_size(&self, edge: DockEdge) -> (i32, i32) {
        if edge.vertical() {
            (self.peek, self.side_length)
        } else {
            (self.length, self.peek)
        }
    }
}

pub(super) const NOTCH_LENGTH: i32 = 88;
pub(super) const NOTCH_DEPTH: i32 = 14;
pub(super) const NOTCH_SIDE_LENGTH: i32 = 76;
pub(super) const NOTCH_SIDE_DEPTH: i32 = 14;

pub(super) const GHOST_LENGTH: i32 = 160;
pub(super) const GHOST_DEPTH: i32 = 5;
pub(super) const GHOST_SIDE_LENGTH: i32 = 140;
pub(super) const GHOST_SIDE_DEPTH: i32 = 5;

pub(super) fn notch_tucked_size(edge: DockEdge) -> (i32, i32) {
    if edge.vertical() {
        (NOTCH_SIDE_DEPTH, NOTCH_SIDE_LENGTH)
    } else {
        (NOTCH_LENGTH, NOTCH_DEPTH)
    }
}

pub(super) fn ghost_tucked_size(edge: DockEdge) -> (i32, i32) {
    if edge.vertical() {
        (GHOST_SIDE_DEPTH, GHOST_SIDE_LENGTH)
    } else {
        (GHOST_LENGTH, GHOST_DEPTH)
    }
}

pub(super) fn active() -> bool {
    !EXPANDED.get() && FEEDBACK.get().is_none() && nav::dock().mode == DockMode::AutoHide
}

pub(super) fn tucked_frame(w: i32, h: i32) -> bool {
    let dock = nav::dock();
    dock.mode == DockMode::AutoHide && (w, h) == STYLE.tucked_size(dock.edge)
}

pub(super) fn collapsed_surface_for(
    collapsed: CollapsedStyle,
    w: i32,
    h: i32,
) -> Option<CollapsedStyle> {
    if EXPANDED.get() || FEEDBACK.get().is_some() || TRANSITION.get().is_some() {
        return None;
    }
    match collapsed {
        CollapsedStyle::Arc => tucked_frame(w, h).then_some(CollapsedStyle::Arc),
        CollapsedStyle::Notch => Some(CollapsedStyle::Notch),
        CollapsedStyle::Ghost => Some(CollapsedStyle::Ghost),
    }
}

pub(super) fn collapsed_surface(w: i32, h: i32) -> Option<CollapsedStyle> {
    collapsed_surface_for(APPEARANCE_STYLE.get().collapsed, w, h)
}

pub(super) fn hide_backdrop(collapsed: CollapsedStyle, w: i32, h: i32) -> bool {
    collapsed_surface_for(collapsed, w, h) == Some(CollapsedStyle::Ghost)
}

// Only the outer arc of the pill (or the inner rounded corners of a flush notch)
// is visible at the work-area edge. Both the layered pixels and DWM use this
// outline in client coordinates.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Outline {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub diameter: i32,
}

impl Outline {
    fn sliced(edge: DockEdge, width: i32, height: i32) -> Self {
        let (w, h) = if edge.vertical() {
            (STYLE.side_depth, height)
        } else {
            (width, STYLE.depth)
        };
        Self {
            x: if edge == DockEdge::Left { width - w } else { 0 },
            y: if edge == DockEdge::Top { height - h } else { 0 },
            w,
            h,
            diameter: w.min(h),
        }
    }

    pub(super) fn notch(edge: DockEdge, width: i32, height: i32) -> Self {
        let depth = if edge.vertical() { width } else { height };
        let radius = (depth - 5).clamp(6, 10);
        let diameter = (2 * radius).min(width.max(height));
        match edge {
            DockEdge::Top => Self {
                x: 0,
                y: -radius,
                w: width,
                h: height + radius,
                diameter,
            },
            DockEdge::Bottom => Self {
                x: 0,
                y: 0,
                w: width,
                h: height + radius,
                diameter,
            },
            DockEdge::Left => Self {
                x: -radius,
                y: 0,
                w: width + radius,
                h: height,
                diameter,
            },
            DockEdge::Right => Self {
                x: 0,
                y: 0,
                w: width + radius,
                h: height,
                diameter,
            },
        }
    }

    pub(super) fn current(w: i32, h: i32) -> Self {
        let edge = nav::dock().edge;
        match collapsed_surface(w, h) {
            Some(CollapsedStyle::Arc) => Self::sliced(edge, w, h),
            Some(CollapsedStyle::Notch) => Self::notch(edge, w, h),
            _ => Self {
                x: 0,
                y: 0,
                w,
                h,
                diameter: (2 * frame_radius()).min(w).min(h),
            },
        }
    }
}

pub(super) fn paint(
    bitmap: &mut Bitmap,
    width: i32,
    outline: Outline,
    vertical: bool,
    transparency: u8,
    high_contrast: bool,
    focused: bool,
) {
    let rgb = |[r, g, b]: [u8; 3]| u32::from_be_bytes([255, r, g, b]);
    let (fill, rim) = if high_contrast {
        let system = |index| {
            let [r, g, b, _] = unsafe { GetSysColor(index) }.to_le_bytes();
            rgb([r, g, b])
        };
        (system(COLOR_WINDOW), system(COLOR_WINDOWTEXT))
    } else {
        (rgb(STYLE.fill), 0xffffffff)
    };
    let alpha = if high_contrast {
        255
    } else {
        (255 * u32::from(100u8.saturating_sub(transparency)) / 100).max(1)
    };
    let base = surface::over(0, fill, alpha);
    let rim_alpha = if focused || high_contrast {
        255
    } else {
        STYLE.rim_alpha
    };
    let rim_width = if focused || high_contrast {
        1.
    } else {
        STYLE.rim_width
    };
    let radius = outline.diameter as f32 / 2.;
    let cx = outline.x as f32 + outline.w as f32 / 2.;
    let cy = outline.y as f32 + outline.h as f32 / 2.;
    let straight = (outline.w - outline.h).abs() as f32 / 2.;
    let coverage = |distance: f32| (0.5 - distance).clamp(0., 1.);
    for (i, pixel) in bitmap.pixels().iter_mut().enumerate() {
        let x = (i % width as usize) as f32 + 0.5 - cx;
        let y = (i / width as usize) as f32 + 0.5 - cy;
        let (along, across) = if vertical { (y, x) } else { (x, y) };
        let distance = ((along.abs() - straight).max(0.)).hypot(across) - radius;
        let outer = coverage(distance);
        if outer == 0. {
            *pixel = 0;
            continue;
        }
        // A soft halo instead of a hard outline: the sheen peaks at the rim
        // and fades inward over a few pixels, like light catching the edge.
        let halo = (1. + distance / rim_width).clamp(0., 1.);
        let color = surface::over(base, rim, (halo * halo * rim_alpha as f32).round() as u32);
        *pixel = surface::over(0, color, (outer * 255.).round() as u32);
    }
}

pub(super) fn paint_notch(
    bitmap: &mut Bitmap,
    width: i32,
    height: i32,
    edge: DockEdge,
    outline: Outline,
    transparency: u8,
    frosted: bool,
    high_contrast: bool,
    focused: bool,
    hover: f32,
    pressed: bool,
) {
    let rgb = |[r, g, b]: [u8; 3]| u32::from_be_bytes([255, r, g, b]);
    let lerp = |a: u8, b: u8, t: f32| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    let (fill, rim, handle) = if high_contrast {
        let system = |index| {
            let [r, g, b, _] = unsafe { GetSysColor(index) }.to_le_bytes();
            rgb([r, g, b])
        };
        let fg = system(COLOR_WINDOWTEXT);
        (system(COLOR_WINDOW), fg, fg)
    } else {
        let [fr, fg, fb] = STYLE.fill;
        let fill_rgb = if pressed {
            [fr.saturating_add(28), fg.saturating_add(28), fb.saturating_add(30)]
        } else {
            let t = hover.clamp(0., 1.);
            [
                lerp(fr, fr.saturating_add(20), t),
                lerp(fg, fg.saturating_add(22), t),
                lerp(fb, fb.saturating_add(25), t),
            ]
        };
        let rim = if focused {
            ink_pixel(ACCENT, 255)
        } else {
            0xffffffff
        };
        (rgb(fill_rgb), rim, rgb([242, 243, 245]))
    };
    let alpha = if high_contrast {
        255
    } else {
        (255 * u32::from(100u8.saturating_sub(transparency)) / 100).max(1)
    };
    let base = surface::over(0, fill, alpha);
    let rim_alpha = if focused || high_contrast {
        255
    } else if frosted {
        (STYLE.rim_alpha as f32 * (1.0 + hover.clamp(0., 1.) * 0.45))
            .min(180.)
            .round() as u32
    } else {
        ((STYLE.rim_alpha as f32 * 0.65) * (1.0 + hover.clamp(0., 1.) * 0.35))
            .min(130.)
            .round() as u32
    };
    let rim_width = if focused || high_contrast {
        1.2
    } else {
        STYLE.rim_width
    };
    let r = outline.diameter as f32 / 2.;
    let cx = outline.x as f32 + outline.w as f32 / 2.;
    let cy = outline.y as f32 + outline.h as f32 / 2.;
    let hx = outline.w as f32 / 2.;
    let hy = outline.h as f32 / 2.;

    let vertical = edge.vertical();
    let depth = if vertical { width } else { height };
    let bar_len = if vertical {
        (height as f32 * 0.44).clamp(26., 40.)
    } else {
        (width as f32 * 0.40).clamp(32., 46.)
    };
    let bar_r = if depth >= 18 { 1.75 } else { 1.5 };
    let bar_straight = (bar_len / 2. - bar_r).max(0.);
    let bar_cx = width as f32 / 2.;
    let bar_cy = height as f32 / 2.;
    let bar_alpha = if high_contrast || focused {
        245
    } else if pressed {
        235
    } else {
        (160. + hover.clamp(0., 1.) * 70.).round() as u32
    };
    let coverage = |distance: f32| (0.5 - distance).clamp(0., 1.);

    for (i, pixel) in bitmap.pixels().iter_mut().enumerate() {
        let px = (i % width as usize) as f32 + 0.5;
        let py = (i / width as usize) as f32 + 0.5;
        let qx = (px - cx).abs() - (hx - r);
        let qy = (py - cy).abs() - (hy - r);
        let distance = qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - r;
        let outer = coverage(distance);
        if outer == 0. {
            *pixel = 0;
            continue;
        }
        let halo = (1. + distance / rim_width).clamp(0., 1.);
        let mut color = surface::over(base, rim, (halo * halo * rim_alpha as f32).round() as u32);

        let bx = px - bar_cx;
        let by = py - bar_cy;
        let (b_along, b_across) = if vertical { (by, bx) } else { (bx, by) };
        if !high_contrast {
            let shadow_dist = (b_along.abs() - bar_straight)
                .max(0.)
                .hypot(b_across - 0.8)
                - bar_r;
            let shadow_cov = coverage(shadow_dist);
            if shadow_cov > 0. {
                color = surface::over(color, 0xff0b0c0d, (shadow_cov * 64.).round() as u32);
            }
        }
        let bar_dist = (b_along.abs() - bar_straight).max(0.).hypot(b_across) - bar_r;
        let bar_cov = coverage(bar_dist);
        if bar_cov > 0. {
            color = surface::over(color, handle, (bar_cov * bar_alpha as f32).round() as u32);
        }
        *pixel = surface::over(0, color, (outer * 255.).round() as u32);
    }
}

// Keep every pixel at alpha >= 1 (0x01000000) so WS_EX_LAYERED hit-testing
// continues receiving mouse hover, clicks, and file drag-over while remaining
// visually invisible on the desktop.
const GHOST_HIT_PIXEL: u32 = 0x0100_0000;

pub(super) fn paint_ghost(
    bitmap: &mut Bitmap,
    width: i32,
    height: i32,
    edge: DockEdge,
    high_contrast: bool,
    focused: bool,
    hover: f32,
) {
    let hover = hover.clamp(0., 1.);
    if !high_contrast && !focused && hover <= 0.001 {
        bitmap.pixels().fill(GHOST_HIT_PIXEL);
        return;
    }
    let vertical = edge.vertical();
    let long = if vertical { height } else { width } as f32;
    let bar_len = (long * 0.56).clamp(48., 96.);
    let bar_r = if high_contrast || focused { 1.5 } else { 1.8 };
    let bar_straight = (bar_len / 2. - bar_r).max(0.);
    let cx = width as f32 / 2.;
    let cy = height as f32 / 2.;
    let (tint, peak) = if high_contrast {
        let [r, g, b, _] = unsafe { GetSysColor(COLOR_WINDOWTEXT) }.to_le_bytes();
        (u32::from_be_bytes([255, r, g, b]), 255.)
    } else if focused {
        (ink_pixel(ACCENT, 255), 240.)
    } else {
        (0xffe8eef5, hover * 165.)
    };
    let coverage = |distance: f32| (0.5 - distance).clamp(0., 1.);

    for (i, pixel) in bitmap.pixels().iter_mut().enumerate() {
        let px = (i % width as usize) as f32 + 0.5 - cx;
        let py = (i / width as usize) as f32 + 0.5 - cy;
        let (along, across) = if vertical { (py, px) } else { (px, py) };
        let dist = (along.abs() - bar_straight).max(0.).hypot(across) - bar_r;
        let cov = coverage(dist);
        if cov > 0. {
            let alpha = (cov * peak).round() as u32;
            *pixel = if alpha > 1 {
                surface::over(0, tint, alpha)
            } else {
                GHOST_HIT_PIXEL
            };
        } else {
            *pixel = GHOST_HIT_PIXEL;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tucked_edges_keep_the_arc_and_halo_of_the_capsule() {
        for edge in [
            DockEdge::Bottom,
            DockEdge::Top,
            DockEdge::Left,
            DockEdge::Right,
        ] {
            let (w, h) = if edge.vertical() {
                (STYLE.side_depth, STYLE.side_length)
            } else {
                (STYLE.length, STYLE.depth)
            };
            let mut full = Bitmap::new(w, h).unwrap();
            let render = |surface: &mut Bitmap, w, h| {
                paint(
                    surface,
                    w,
                    Outline::sliced(edge, w, h),
                    edge.vertical(),
                    50,
                    false,
                    false,
                );
            };
            render(&mut full, w, h);
            let full = full.pixels();
            let at = |x, y| full[(y * w + x) as usize];
            assert_eq!(at(0, 0), 0);
            assert!(at(w / 2, 0) >> 24 > at(w / 2, h / 2) >> 24);
            let (vw, vh) = STYLE.tucked_size(edge);
            let mut frame = Bitmap::new(vw, vh).unwrap();
            render(&mut frame, vw, vh);
            let x0 = if edge == DockEdge::Left { w - vw } else { 0 };
            let y0 = if edge == DockEdge::Top { h - vh } else { 0 };
            for (y, line) in frame.pixels().chunks_exact(vw as usize).enumerate() {
                let offset = (y0 as usize + y) * w as usize + x0 as usize;
                assert_eq!(line, &full[offset..offset + vw as usize]);
            }
        }
    }

    #[test]
    fn notch_stays_flush_to_the_dock_edge_with_inner_corners_and_handle() {
        for edge in [
            DockEdge::Bottom,
            DockEdge::Top,
            DockEdge::Left,
            DockEdge::Right,
        ] {
            let (w, h) = notch_tucked_size(edge);
            let mut frame = Bitmap::new(w, h).unwrap();
            paint_notch(
                &mut frame,
                w,
                h,
                edge,
                Outline::notch(edge, w, h),
                45,
                true,
                false,
                false,
                0.,
                false,
            );
            let pixels = frame.pixels();
            let at = |x: i32, y: i32| pixels[(y * w + x) as usize];
            let (inner_corner, flush_corner) = match edge {
                DockEdge::Bottom => ((0, 0), (0, h - 1)),
                DockEdge::Top => ((0, h - 1), (0, 0)),
                DockEdge::Left => ((w - 1, 0), (0, 0)),
                DockEdge::Right => ((0, 0), (w - 1, 0)),
            };
            assert_eq!(at(inner_corner.0, inner_corner.1), 0);
            assert_ne!(at(flush_corner.0, flush_corner.1) >> 24, 0);
            let center_alpha = at(w / 2, h / 2) >> 24;
            let flush_mid = match edge {
                DockEdge::Bottom => at(w / 2, h - 1),
                DockEdge::Top => at(w / 2, 0),
                DockEdge::Left => at(0, h / 2),
                DockEdge::Right => at(w - 1, h / 2),
            };
            assert!(center_alpha > flush_mid >> 24);
        }
    }

    #[test]
    fn ghost_keeps_invisible_hit_testable_pixels_until_focused_or_hovered() {
        let (w, h) = ghost_tucked_size(DockEdge::Bottom);
        let mut frame = Bitmap::new(w, h).unwrap();
        paint_ghost(&mut frame, w, h, DockEdge::Bottom, false, false, 0.);
        assert!(frame.pixels().iter().all(|&p| p == GHOST_HIT_PIXEL));

        paint_ghost(&mut frame, w, h, DockEdge::Bottom, false, false, 1.);
        assert!(frame.pixels()[(h / 2 * w + w / 2) as usize] >> 24 > 100);
        assert_eq!(frame.pixels()[0], GHOST_HIT_PIXEL);

        paint_ghost(&mut frame, w, h, DockEdge::Bottom, false, true, 0.);
        assert!(frame.pixels()[(h / 2 * w + w / 2) as usize] >> 24 > 200);
    }
}
