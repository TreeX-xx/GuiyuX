use super::*;

fn channels() -> (Loader, Receiver<PathBuf>, Sender<Loaded>) {
    let (requests, jobs) = mpsc::channel();
    let (done, results) = mpsc::channel();
    (
        Loader {
            requests,
            results,
            visible: vec![],
            busy: false,
            icons: VecDeque::new(),
        },
        jobs,
        done,
    )
}

#[test]
fn a_pending_lookup_cannot_block_or_repopulate_a_new_page() {
    let (mut loader, jobs, done) = channels();
    let [slow, skipped, current, missing] =
        ["slow", "skipped", "current", "missing"].map(PathBuf::from);
    loader.set_visible(vec![slow.clone(), skipped.clone()]);
    assert_eq!(jobs.try_recv().unwrap(), slow);
    loader.set_visible(vec![skipped]);
    loader.set_visible(vec![current.clone(), missing.clone(), current.clone()]);
    assert!(jobs.try_recv().is_err());
    let icon = || {
        Some(Pixels {
            side: 1,
            bgra: vec![0xff123456],
        })
    };
    done.send((slow.clone(), icon())).unwrap();
    assert!(!loader.receive());
    assert_eq!(jobs.try_recv().unwrap(), current);
    done.send((current.clone(), icon())).unwrap();
    assert!(loader.receive());
    assert_eq!(jobs.try_recv().unwrap(), missing);
    done.send((missing.clone(), None)).unwrap();
    assert!(!loader.receive());
    loader.set_visible(vec![]);
    loader.set_visible(vec![slow, current, missing]);
    assert!(jobs.try_recv().is_err());
}

#[test]
fn shell_worker_delivers_a_page_of_icons_to_the_window() {
    use std::time::{Duration, Instant};
    let _desktop = crate::test_desktop::TestDesktop::enter().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let mut paths = Vec::new();
    for index in 0..GRID_PAGE {
        let path = temp.path().join(format!("folder-{index}"));
        std::fs::create_dir(&path).unwrap();
        paths.push(path);
    }
    let hwnd = window("STATIC", "", WS_POPUP, 0, HWND_MESSAGE, 0).unwrap();
    let mut frame = Bitmap::new(34, 34).unwrap();
    let rect = area(0, 0, 34, 34);
    set_visible(hwnd, paths.clone());
    assert!(!draw(frame.dc, &paths[0], rect, 0.));
    let deadline = Instant::now() + Duration::from_secs(10);
    for _ in &paths {
        let mut msg = MSG::default();
        while unsafe { PeekMessageW(&mut msg, hwnd, READY, READY, PM_REMOVE) } == 0 {
            assert!(Instant::now() < deadline, "timed out waiting for the Shell");
            std::thread::sleep(Duration::from_millis(2));
        }
        receive(hwnd);
    }
    for path in paths {
        frame.pixels().fill(0);
        assert!(draw(frame.dc, &path, rect, 0.));
        assert!(frame.pixels().iter().any(|pixel| pixel >> 24 == 255));
    }
    clear_paint_timer(hwnd);
    reset();
    unsafe { DestroyWindow(hwnd) };
}

#[test]
fn shell_icon_colors_and_alpha_survive_the_glass_on_a_real_tile() {
    let _desktop = crate::test_desktop::TestDesktop::enter().unwrap();
    const DARK: u32 = 0xff222329;
    const BLUE: u32 = 0xff307ac2;
    const TRANSLUCENT: u32 = 0x80302010;
    let mut image = Bitmap::new(32, 32).unwrap();
    for (i, pixel) in image.pixels().iter_mut().enumerate() {
        *pixel = match (i % 32, i / 32) {
            (3..=11, 3..=28) => DARK,
            (12..=21, 3..=28) => BLUE,
            // CreateIconIndirect takes straight BGRA. The tile stores premultiplied BGRA.
            (22..=28, 3..=28) => 0x80604020,
            _ => 0,
        };
    }
    let icon = unsafe {
        let mask = CreateBitmap(32, 32, 1, 1, [0u8; 128].as_ptr().cast());
        assert!(!mask.is_null());
        let icon = CreateIconIndirect(&ICONINFO {
            fIcon: 1,
            hbmMask: mask,
            hbmColor: GetCurrentObject(image.dc, OBJ_BITMAP as u32),
            ..Default::default()
        });
        DeleteObject(mask);
        assert!(!icon.is_null());
        Icon(icon)
    };
    let source = Pixels::from_icon(&icon, 32).unwrap();
    assert_eq!(
        [
            source.sample(0, 0),
            source.sample(7, 16),
            source.sample(16, 16),
            source.sample(26, 16)
        ],
        [0, DARK, BLUE, TRANSLUCENT]
    );
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("example.exe");
    let (mut loader, _, _) = channels();
    loader.icons.push_back((
        path.clone(),
        Some(FileIcon {
            pixels: source,
            upright: None,
        }),
    ));
    LOADER.replace(Some(loader));
    let group = collection::OTHER;
    EXPANDED.set(true);
    VIEW.set(View::Group(group));
    let mut settings = Settings::default();
    settings.bar = vec![Shortcut::Item(path.clone())];
    settings.items.push(collection::Item {
        path,
        group,
        manual: true,
        directory: false,
    });
    nav::set_data(settings);
    let (w, h) = (64, 60);
    let r = area(0, 0, w, h);
    for id in [FIRST, GROUP_FIRST] {
        for frosted in [false, true] {
            for transparency in [0, 50, 100] {
                let style = crate::config::Appearance {
                    frosted,
                    transparency,
                    ..Default::default()
                };
                let mut face = Bitmap::new(w, h).unwrap();
                let mut ink = Bitmap::new(w, h).unwrap();
                ink.pixels().fill(0);
                super::super::draw(
                    &DRAWITEMSTRUCT {
                        CtlID: id as u32,
                        hDC: face.dc,
                        rcItem: r,
                        ..Default::default()
                    },
                    ink.dc,
                );
                let foreground = ink.pixels()[..(w * 36) as usize].to_vec();
                for color in [DARK, BLUE, TRANSLUCENT] {
                    assert!(foreground.contains(&color));
                }
                let mut material = Bitmap::new(w, h).unwrap();
                fill(material.dc, &r, if id == FIRST { BG } else { DRAWER_BG });
                let mut empty = Bitmap::new(w, h).unwrap();
                empty.pixels().fill(0);
                surface::finish(&mut material, &mut empty, w, h, style, 255);
                surface::finish(&mut face, &mut ink, w, h, style, 255);
                let background = material.pixels();
                let actual = face.pixels();
                for (i, pixel) in foreground.into_iter().enumerate() {
                    if pixel >> 24 == 255 || transparency <= 50 {
                        assert_eq!(actual[i], surface::over(background[i], pixel, 255));
                    }
                }
            }
        }
    }
    reset();
}

#[test]
fn png_rgba_encoder_produces_valid_png_and_base64() {
    let png = encode_png_rgba(2, &[0xff112233, 0x80402010, 0x00000000, 0xffffffff]);
    assert_eq!(&png[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    assert_eq!(&png[12..16], b"IHDR");
    assert!(png.windows(4).any(|w| w == b"IDAT"));
    assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
    let b64 = base64_encode(&png);
    assert!(b64.starts_with("iVBORw0KGgo"));
}
