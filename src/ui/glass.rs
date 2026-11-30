// 灵动岛与右键菜单的材质见 .agents/notes/module.md「灵动岛与菜单外观」。
use super::*;

// Sample only this popup's bounds, before its first layered surface is presented.
// The small, averaged image stays in memory for the lifetime of the open menu.
pub(super) struct Backdrop {
    samples: Vec<u32>,
    cols: i32,
    rows: i32,
}

impl Backdrop {
    pub(super) fn capture(bounds: RECT) -> Option<Self> {
        let w = bounds.right - bounds.left;
        let h = bounds.bottom - bounds.top;
        let cols = (w + 15) / 16;
        let rows = (h + 15) / 16;
        let mut small = Bitmap::new(cols, rows).ok()?;
        unsafe {
            let screen = GetDC(null_mut());
            if screen.is_null() {
                return None;
            }
            SetStretchBltMode(small.dc, HALFTONE);
            SetBrushOrgEx(small.dc, 0, 0, null_mut());
            let ok = StretchBlt(
                small.dc,
                0,
                0,
                cols,
                rows,
                screen,
                bounds.left,
                bounds.top,
                w,
                h,
                SRCCOPY | CAPTUREBLT,
            );
            ReleaseDC(null_mut(), screen);
            if ok == 0 {
                return None;
            }
        }
        Some(Self {
            samples: small.pixels().to_vec(),
            cols,
            rows,
        })
    }

    fn color(&self, x: i32, y: i32, w: i32, h: i32) -> u32 {
        // Reconstruct between sample centres so the blurred surface has no tile edges.
        let axis = |p: i32, count: i32, size: i32| {
            let fixed = (((2 * p + 1) as i64 * count as i64 * 128 / size as i64) as i32 - 128)
                .clamp(0, (count - 1) * 256);
            (
                fixed / 256,
                (fixed / 256 + 1).min(count - 1),
                (fixed % 256) as u32,
            )
        };
        let (x0, x1, fx) = axis(x, self.cols, w);
        let (y0, y1, fy) = axis(y, self.rows, h);
        let sample = |x, y| self.samples[(y * self.cols + x) as usize];
        let mix = |a: u32, b: u32, f: u32| (a * (256 - f) + b * f + 128) >> 8;
        let channel = |shift: u32| {
            let line = |y| {
                mix(
                    (sample(x0, y) >> shift) & 255,
                    (sample(x1, y) >> shift) & 255,
                    fx,
                )
            };
            mix(line(y0), line(y1), fy)
        };
        channel(16) << 16 | channel(8) << 8 | channel(0)
    }
}

pub(super) fn blend(
    bitmap: &mut Bitmap,
    w: i32,
    h: i32,
    tint: u32,
    percent: u8,
    backdrop: Option<&Backdrop>,
) {
    if percent == 0 {
        return;
    }
    for (i, pixel) in bitmap.pixels().iter_mut().enumerate() {
        *pixel = blend_pixel(*pixel, tint, percent, || {
            backdrop.map(|b| b.color(i as i32 % w, i as i32 / w, w, h))
        });
    }
}

// Split the light coming through the glass between blurred and live background.
// At the midpoint they contribute equally. Clearer glass retains a softer blur.
pub(super) fn blur_alpha(transparency: u8) -> u8 {
    191 - (127 * u16::from(transparency.min(100)) / 100) as u8
}

pub(super) fn blend_pixel(
    pixel: u32,
    tint: u32,
    percent: u8,
    backdrop: impl FnOnce() -> Option<u32>,
) -> u32 {
    let base = [tint & 255, (tint >> 8) & 255, (tint >> 16) & 255];
    let a = pixel >> 24;
    if a == 0 || percent == 0 {
        return pixel;
    }
    let rgb = [(pixel >> 16) & 255, (pixel >> 8) & 255, pixel & 255];
    // Measure toward black or white from the tint. This also protects black
    // app icons on graphite and white details on a pale surface.
    let contrast = rgb
        .iter()
        .zip(base)
        .map(|(c, b)| {
            let value = if a == 255 { *c } else { c * 255 / a };
            let range = if value < b { b } else { 255 - b };
            value.abs_diff(b) * 255 / range.max(1)
        })
        .max()
        .unwrap();
    // Nearby fills transmit equally so hover remains distinct over any backdrop.
    // Gradually remove the original matte at antialiased symbol edges.
    // A short cutoff leaves an opaque dark fringe on a light backdrop.
    let ink = contrast.saturating_sub(32).min(192);
    let transmission = a * u32::from(percent) * (192 - ink) / 19200;
    if transmission == 0 {
        return pixel;
    }
    let background = backdrop();
    let scattered = if background.is_some() {
        (transmission * u32::from(blur_alpha(percent)) + 127) / 255
    } else {
        0
    };
    // The sample supplies only the blurred part. The remaining alpha lets the
    // live desktop through, even if the sample is flat or the background moves.
    // Alpha 1 keeps the interior of a fully clear layered window clickable.
    let alpha = (a - transmission + scattered).max(1);
    let channel = |index: usize, shift: u32| {
        let light = (background.unwrap_or(0) >> shift) & 255;
        (rgb[index] + (light * scattered + 127) / 255)
            .saturating_sub(base[index] * transmission / 255)
            .min(alpha)
    };
    alpha << 24 | channel(0, 16) << 16 | channel(1, 8) << 8 | channel(2, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transparency_changes_the_surface_and_preserves_text_and_corners() {
        // BGRA values on either side of a high-contrast backdrop.
        let backdrop = Backdrop {
            samples: vec![0, 0xffffff],
            cols: 2,
            rows: 1,
        };
        let surface = 0xff000000 | (POPUP_BG & 255) << 16 | (POPUP_BG & 0xff00) | POPUP_BG >> 16;
        let original = [surface, surface, surface, 0xffffffff, 0];
        let mut bmp = Bitmap::new(5, 1).unwrap();
        bmp.pixels().copy_from_slice(&original);
        blend(&mut bmp, 5, 1, POPUP_BG, 0, Some(&backdrop));
        assert_eq!(bmp.pixels(), original);
        blend(&mut bmp, 5, 1, POPUP_BG, 30, None);
        assert_eq!(bmp.pixels()[0] >> 24, 179);
        assert_eq!(&bmp.pixels()[3..], &original[3..]);
        bmp.pixels().copy_from_slice(&original);
        blend(&mut bmp, 5, 1, POPUP_BG, 60, Some(&backdrop));
        let pixels = bmp.pixels();
        assert!(pixels[0] < pixels[1] && pixels[1] < pixels[2]);
        assert_eq!(&pixels[3..], &original[3..]);

        // A window can move behind the popup after its blur was sampled.
        // Increasing transparency must still reveal more of the live colors.
        let mut delta = 0;
        for percent in [0, 25, 50, 75, 100] {
            let pixel = blend_pixel(surface, POPUP_BG, percent, || Some(0x808080));
            let mut coating = Bitmap::new(2, 1).unwrap();
            coating.pixels().fill(pixel);
            let mut scene = Bitmap::new(2, 1).unwrap();
            scene.pixels().copy_from_slice(&[0xfff02030, 0xff2040e0]);
            composite(scene.dc, area(0, 0, 2, 1), &coating);
            let colors = scene.pixels();
            let red = |i: usize| (colors[i] >> 16) & 255;
            let difference = red(0) - red(1);
            if percent == 0 {
                assert_eq!(difference, 0);
            } else {
                assert!(difference > delta);
            }
            delta = difference;
        }
        assert!(delta >= 150);
    }

    #[test]
    fn hover_contrast_and_foreground_survive_an_opposite_background() {
        let gray = |v: u32| v * 0x010101;
        for (tint, hover, behind) in [(55, 73, 255), (244, 228, 0)] {
            let backdrop = Backdrop {
                samples: vec![gray(behind)],
                cols: 1,
                rows: 1,
            };
            let original = [gray(tint), gray(hover), 0, 0xffffff].map(|rgb| 0xff000000 | rgb);
            let mut bmp = Bitmap::new(4, 1).unwrap();
            bmp.pixels().copy_from_slice(&original);
            blend(&mut bmp, 4, 1, gray(tint), 30, Some(&backdrop));
            let pixels = bmp.pixels();
            assert_eq!(
                (pixels[1] & 255) as i32 - (pixels[0] & 255) as i32,
                hover as i32 - tint as i32
            );
            assert_eq!(&pixels[2..], &original[2..]);
        }
    }
}
