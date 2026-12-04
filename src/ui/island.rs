// Expanded island window, single-drawer layout, wheel paging, and type-to-filter.
// See .agents/notes/ui-redesign.md.
use super::*;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    ffi::OsString,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::PathBuf,
};
use windows_sys::Win32::UI::Shell::*;

use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED, WM_MOUSELEAVE};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_BACK, VK_RETURN,
};

mod actions;
pub(super) mod art;
mod autohide;
mod backdrop;
mod capsule;
mod drag;
pub(super) mod item_icon;
mod layout;
mod nav;
use crate::collection::{self, Group, Placement, Shortcut};
use crate::config::{CollapsedStyle, Dock, DockEdge, DockMode, Settings};
use collection::BAR_CAPACITY;
use nav::{VIEW, View};
pub(super) mod motion;
mod surface;
mod tiles;
mod tips;

const PRESENT: u32 = WM_APP + 1;
const ISLAND_RADIUS: i32 = 12;

fn frame_radius() -> i32 {
    if EXPANDED.get() {
        i32::from(APPEARANCE_STYLE.get().corner_radius)
    } else {
        ISLAND_RADIUS
    }
}
const RESIZE_TIMER: usize = 3;
const HOVER_TIMER: usize = 2;
const HEADER: i32 = 101;
const GROUP_BACK: i32 = 102;
const SETTINGS_BTN: i32 = 103;
const FIRST: i32 = 200;
const BAR_SLOTS: usize = BAR_CAPACITY + 1;
use tiles::PAGE_SIZE as GRID_PAGE;
const MORE_FIRST: i32 = FIRST + BAR_SLOTS as i32;
const GROUP_FIRST: i32 = MORE_FIRST + GRID_PAGE as i32;
const SLOTS: usize = BAR_SLOTS + 2 * GRID_PAGE;
const PREV: i32 = 300;
const NEXT: i32 = 301;
const MORE_PREV: i32 = 302;
const MORE_NEXT: i32 = 303;
const BUTTONS: [i32; SLOTS + 7] = {
    let mut ids = [0; SLOTS + 7];
    ids[0] = HEADER;
    ids[1] = SETTINGS_BTN;
    ids[2] = PREV;
    ids[3] = NEXT;
    ids[4] = GROUP_BACK;
    ids[5] = MORE_PREV;
    ids[6] = MORE_NEXT;
    let mut slot = 0;
    while slot < SLOTS {
        ids[slot + 7] = FIRST + slot as i32;
        slot += 1;
    }
    ids
};
#[derive(Clone, Copy)]
struct Resize {
    started: std::time::Instant,
    from: (i32, i32),
    from_margin: i32,
    alpha: f32,
    closing: bool,
}

#[derive(Default)]
struct ChildLayout {
    name: String,
    rect: [i32; 4],
    visible: bool,
}

thread_local! {
    static CHILD_LAYOUT: RefCell<BTreeMap<i32, ChildLayout>> = const { RefCell::new(BTreeMap::new()) };
    static KEYBOARD:Cell<bool>=const{Cell::new(false)};
    static TRANSITION: Cell<Option<Resize>> = const { Cell::new(None) };
    static CONTENT_ALPHA: Cell<u32> = const { Cell::new(255) };
    static FRAME_RECT: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }) };
    static DRAWER_RECT: Cell<RECT> = const { Cell::new(RECT { left: 0, top: 0, right: 0, bottom: 0 }) };
    static PENDING: Cell<bool> = const { Cell::new(false) };
    static PAGE: Cell<usize> = const { Cell::new(0) };
    static FEEDBACK: Cell<Option<&'static str>> = const { Cell::new(None) };
}

pub(super) fn input_mode(msg: u32) {
    let keyboard = match msg {
        WM_KEYDOWN | WM_SYSKEYDOWN => true,
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_POINTERDOWN => false,
        _ => return,
    };
    if KEYBOARD.replace(keyboard) != keyboard {
        schedule_frame(ISLAND.get());
    }
}

pub(super) fn grid_key(msg: &MSG) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SetFocus, VK_DOWN, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RIGHT, VK_UP,
    };
    if msg.message != WM_KEYDOWN || !EXPANDED.get() || VIEW.get() == View::Home {
        return false;
    }
    let id = unsafe { GetDlgCtrlID(msg.hwnd) };
    let (first, count, page) = if (MORE_FIRST..GROUP_FIRST).contains(&id) {
        (MORE_FIRST, nav::more_len(), &nav::MORE_PAGE)
    } else {
        (GROUP_FIRST, nav::len(), &PAGE)
    };
    if !(first..first + GRID_PAGE as i32).contains(&id) || count == 0 {
        return false;
    }
    let index = page.get() * GRID_PAGE + (id - first) as usize;
    let next = match msg.wParam as u16 {
        VK_LEFT => index.saturating_sub(1),
        VK_RIGHT => (index + 1).min(count - 1),
        VK_UP => index.checked_sub(tiles::COLUMNS).unwrap_or(index),
        VK_DOWN if index / tiles::COLUMNS < (count - 1) / tiles::COLUMNS => {
            (index + tiles::COLUMNS).min(count - 1)
        }
        VK_DOWN => index,
        VK_PRIOR => {
            if page.get() > 0 {
                index - GRID_PAGE
            } else {
                index
            }
        }
        VK_NEXT => {
            if (page.get() + 1) * GRID_PAGE < count {
                (index + GRID_PAGE).min(count - 1)
            } else {
                index
            }
        }
        _ => return false,
    };
    if page.replace(next / GRID_PAGE) != next / GRID_PAGE {
        tips::dismiss();
        motion::clear_hover();
        refresh();
    }
    unsafe { SetFocus(GetDlgItem(ISLAND.get(), first + (next % GRID_PAGE) as i32)) };
    true
}

pub(super) fn open(settings: Settings) -> io::Result<()> {
    let hwnd = window(
        "GuiyuX.Island",
        "GuiyuX",
        WS_POPUP | WS_CLIPCHILDREN,
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
        null_mut(),
        0,
    )?;
    ISLAND.set(hwnd);
    unsafe {
        DragAcceptFiles(hwnd, 1);
    }
    for id in BUTTONS {
        control(hwnd, "BUTTON", WS_TABSTOP | BS_OWNERDRAW as u32, id, [0; 4])?;
        if unsafe { SetWindowSubclass(GetDlgItem(hwnd, id), Some(motion::input), id as usize, 0) }
            == 0
        {
            return Err(io::Error::other("Could not attach island input handler"));
        }
    }
    tips::install(hwnd)?;
    drag::register(hwnd)?;
    nav::set_data(settings);
    refresh();
    unsafe {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    Ok(())
}

pub(super) fn collection_changed() -> io::Result<()> {
    let old = nav::dock();
    nav::reload()?;
    if nav::dock() != old {
        let hwnd = ISLAND.get();
        tips::dismiss();
        autohide::reset(hwnd);
        stop_transition(hwnd);
        FEEDBACK.set(None);
        finish_collapse();
    }
    refresh();
    Ok(())
}

pub(super) fn show_group(group: Group) -> io::Result<()> {
    nav::reload()?;
    VIEW.set(View::Home);
    nav::show(View::Group(group));
    unsafe {
        SetForegroundWindow(ISLAND.get());
    }
    Ok(())
}

fn finish_collapse() {
    // The trailing arrow and the idle capsule share a native button, not a hover state.
    motion::clear_hover();
    KEYBOARD.set(false);
    EXPANDED.set(false);
    VIEW.set(View::Home);
    nav::search_clear();
    PAGE.set(0);
}

fn expand_home() {
    nav::show(View::Home);
    autohide::check_later();
}

fn stop_transition(hwnd: HWND) {
    TRANSITION.set(None);
    unsafe { KillTimer(hwnd, RESIZE_TIMER) };
}

fn start_transition(hwnd: HWND, closing: bool, keep_content: bool) {
    unsafe {
        if motion::animation_enabled() && SetTimer(hwnd, RESIZE_TIMER, 15, None) != 0 {
            let mut rect = RECT::default();
            GetWindowRect(hwnd, &mut rect);
            TRANSITION.set(Some(Resize {
                started: std::time::Instant::now(),
                from: (rect.right - rect.left, rect.bottom - rect.top),
                from_margin: nav::dock().edge.margin(layout::work_area(), rect),
                alpha: if keep_content {
                    1.0
                } else if closing || TRANSITION.get().is_some_and(|m| m.closing) {
                    CONTENT_ALPHA.get() as f32 / 255.0
                } else {
                    0.0
                },
                closing,
            }));
        } else {
            stop_transition(hwnd);
            if closing {
                finish_collapse();
            }
        }
    }
}

fn collapse(hwnd: HWND) {
    if !EXPANDED.get() || TRANSITION.get().is_some_and(|m| m.closing) {
        return;
    }
    autohide::dismiss(hwnd);
    tips::dismiss();
    start_transition(hwnd, true, false);
    refresh();
}

type ChildMove = (HWND, [i32; 4], u32);

fn place(
    moves: &mut Vec<ChildMove>,
    hwnd: HWND,
    id: i32,
    name: &str,
    rect: [i32; 4],
    visible: bool,
) {
    let (rename, moved, visibility_changed) = CHILD_LAYOUT.with_borrow_mut(|children| {
        let previous = children.entry(id).or_default();
        let rename = visible && previous.name != name;
        let moved = visible && previous.rect != rect;
        if rename {
            name.clone_into(&mut previous.name);
        }
        if moved {
            previous.rect = rect;
        }
        let visibility_changed = previous.visible != visible;
        previous.visible = visible;
        (rename, moved, visibility_changed)
    });
    if !rename && !moved && !visibility_changed {
        return;
    }
    unsafe {
        let child = GetDlgItem(hwnd, id);
        if rename {
            caption(child, name);
        }
        if moved || visibility_changed {
            let mut flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOREDRAW;
            if !moved {
                flags |= SWP_NOSIZE | SWP_NOMOVE;
            }
            if visibility_changed {
                flags |= if visible {
                    SWP_SHOWWINDOW
                } else {
                    SWP_HIDEWINDOW
                };
            }
            moves.push((child, rect, flags));
        }
    }
}

fn position_children(moves: &[ChildMove]) {
    if moves.is_empty() {
        return;
    }
    // The layered frame paints every child at once. Commit the matching hit
    // areas together so opening a grid does not expose or repaint each HWND.
    unsafe {
        let mut batch = BeginDeferWindowPos(moves.len() as i32);
        for &(child, [x, y, w, h], flags) in moves {
            if batch.is_null() {
                break;
            }
            batch = DeferWindowPos(batch, child, null_mut(), x, y, w, h, flags);
        }
        if !batch.is_null() && EndDeferWindowPos(batch) != 0 {
            return;
        }
        for &(child, [x, y, w, h], flags) in moves {
            SetWindowPos(child, null_mut(), x, y, w, h, flags);
        }
    }
}

pub(super) fn refresh() {
    let hwnd = ISLAND.get();
    let transition = TRANSITION.get();
    let progress = transition.map_or(1.0, |m| {
        let duration = if m.closing { 0.16 } else { 0.20 };
        (m.started.elapsed().as_secs_f32() / duration).min(1.0)
    });
    if progress == 1.0
        && let Some(m) = transition
    {
        stop_transition(hwnd);
        if m.closing {
            finish_collapse();
        }
    }
    let hover = motion::strength(HEADER);
    let expanded = EXPANDED.get();
    let text = crate::language().text();
    {
        let view = VIEW.get();
        let count = nav::len();
        let more_count = nav::more_len();
        let drawer_open = nav::drawer_open();
        let dock = nav::dock();
        let bar = layout::Toolbar::new(dock.edge, nav::bar_len());
        let feedback = FEEDBACK.get().is_some();
        let active_count = if view == View::More { more_count } else { count };
        let footer = active_count > GRID_PAGE || feedback;
        let (w, h) = if expanded {
            bar.size(drawer_open, active_count, footer)
        } else {
            dock.idle_size(hover, feedback)
        };
        let idle_margin = dock.idle_margin();
        let open_margin = APPEARANCE_STYLE
            .get()
            .edge_margin
            .map(i32::from)
            .unwrap_or(idle_margin);
        // Switching between two full grids often changes only the contents.
        let same_size = transition.is_some_and(|m| {
            !m.closing && m.alpha == 1.0 && m.from == (w, h) && m.from_margin == open_margin
        });
        if same_size {
            stop_transition(hwnd);
        }
        let (w, h, gap) = if let Some(m) = TRANSITION.get() {
            let t = progress;
            let (w, h, blend, alpha) = if m.closing {
                let eased = t * t * (3.0 - 2.0 * t);
                let (w, h) = dock.idle_size(0., feedback);
                (w, h, eased, m.alpha * (1.0 - t * 1.6).max(0.0))
            } else {
                let blend = if dock.mode == DockMode::AutoHide && view == View::Home {
                    t * t * (3.0 - 2.0 * t)
                } else {
                    1.0 - (1.0 - t).powi(3)
                };
                (
                    w,
                    h,
                    blend,
                    m.alpha + (1.0 - m.alpha) * ((t - 0.18) / 0.82).clamp(0.0, 1.0),
                )
            };
            CONTENT_ALPHA.set((255.0 * alpha).round() as u32);
            let between = |from: i32, to: i32| from + ((to - from) as f32 * blend).round() as i32;
            (
                between(m.from.0, w),
                between(m.from.1, h),
                between(
                    m.from_margin,
                    if m.closing { idle_margin } else { open_margin },
                ),
            )
        } else {
            CONTENT_ALPHA.set(255);
            (w, h, if expanded { open_margin } else { idle_margin })
        };
        // Commit bounds with the finished layered bitmap. Resizing the live
        // window first can expose its previous frame around the moving edge.
        let frame = dock.frame(layout::work_area(), w, h, gap);
        FRAME_RECT.set(frame);
        let (w, h) = (frame.right - frame.left, frame.bottom - frame.top);
        let (strip, drawer) = bar.panels(w, h);
        DRAWER_RECT.set(if expanded && drawer_open {
            drawer
        } else {
            RECT::default()
        });
        let mut moves = Vec::new();
        place(
            &mut moves,
            hwnd,
            SETTINGS_BTN,
            text.settings,
            bar.slot(
                strip,
                bar.length - bar.padding - layout::CONTROLS_LEN,
                layout::SETTINGS_LEN,
            ),
            expanded,
        );
        place(
            &mut moves,
            hwnd,
            HEADER,
            if expanded {
                text.collapse
            } else {
                text.categories
            },
            if expanded {
                bar.slot(
                    strip,
                    bar.length - bar.padding - layout::COLLAPSE_LEN,
                    layout::COLLAPSE_LEN,
                )
            } else {
                [0, 0, w, h]
            },
            true,
        );
        place(
            &mut moves,
            hwnd,
            GROUP_BACK,
            text.back,
            [
                drawer.left + 8,
                drawer.top + 4,
                (drawer.right - drawer.left - 16).clamp(0, 28),
                (drawer.bottom - drawer.top - 8).clamp(0, 26),
            ],
            expanded && drawer_open,
        );
        let body = area(
            drawer.left,
            drawer.top + tiles::HEADER_HEIGHT,
            drawer.right,
            drawer.bottom,
        );
        let mut files = Vec::new();
        for slot in 0..SLOTS {
            let id = FIRST + slot as i32;
            let row = nav::button_row(id);
            let rect = if id < MORE_FIRST {
                bar.slot(
                    strip,
                    bar.padding + slot as i32 * (layout::CELL + bar.gap),
                    layout::CELL,
                )
            } else {
                let (n, first) = if id < GROUP_FIRST {
                    (more_count, MORE_FIRST)
                } else {
                    (count, GROUP_FIRST)
                };
                let mut cell = tiles::cell(body, n, (id - first) as usize);
                // Keep native buttons focusable throughout the reveal, clipped to their panel.
                cell[2] = cell[2].min(body.right - cell[0]).max(0);
                cell[3] = cell[3].min(body.bottom - cell[1]).max(0);
                cell
            };
            place(
                &mut moves,
                hwnd,
                id,
                row.as_ref()
                    .map(nav::Row::full_name)
                    .as_deref()
                    .unwrap_or(""),
                rect,
                expanded && row.is_some(),
            );
            if expanded
                && let Some(nav::Row {
                    action: nav::Action::Open(Shortcut::Item(path)),
                    ..
                }) = row
            {
                files.push(path);
            }
        }
        item_icon::set_visible(hwnd, files);
        let more_paging = expanded
            && view == View::More
            && more_count > GRID_PAGE
            && drawer.bottom - drawer.top >= 40
            && drawer.right - drawer.left >= 120;
        place(
            &mut moves,
            hwnd,
            MORE_PREV,
            "‹",
            [drawer.left + 12, drawer.bottom - 34, 42, 28],
            more_paging && nav::MORE_PAGE.get() > 0,
        );
        place(
            &mut moves,
            hwnd,
            MORE_NEXT,
            "›",
            [drawer.right - 54, drawer.bottom - 34, 42, 28],
            more_paging && (nav::MORE_PAGE.get() + 1) * GRID_PAGE < more_count,
        );
        let group_paging = expanded
            && matches!(view, View::Group(_) | View::Search)
            && count > GRID_PAGE
            && drawer.bottom - drawer.top >= 40
            && drawer.right - drawer.left >= 120;
        place(
            &mut moves,
            hwnd,
            PREV,
            "‹",
            [drawer.left + 12, drawer.bottom - 34, 42, 28],
            group_paging && PAGE.get() > 0,
        );
        place(
            &mut moves,
            hwnd,
            NEXT,
            "›",
            [drawer.right - 54, drawer.bottom - 34, 42, 28],
            group_paging && (PAGE.get() + 1) * GRID_PAGE < count,
        );
        position_children(&moves);
        schedule_frame(hwnd);
        if expanded && (progress == 1.0 || same_size) && transition.is_some_and(|m| !m.closing) {
            motion::restore_pointer();
        }
    }
}

fn draw(d: &DRAWITEMSTRUCT, ink: HDC) {
    let id = d.CtlID as i32;
    let r = d.rcItem;
    let dc = d.hDC;
    let expanded = EXPANDED.get();
    let focused = KEYBOARD.get()
        && (d.itemState & ODS_FOCUS != 0
            || unsafe {
                windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus() == d.hwndItem
            });
    let pressed = d.itemState & ODS_SELECTED != 0;
    let area = |left, top, right, bottom| RECT {
        left,
        top,
        right,
        bottom,
    };
    let hover = if drag::highlighted(id) {
        1.0
    } else {
        motion::strength(id)
    };
    // Plates near an expanded panel's rounded ends follow its rim instead of
    // being sliced by the final edge clip. See .agents/notes/module.md#当前工程.
    let panel = if expanded {
        let mut frame = RECT::default();
        let mut control = RECT::default();
        if unsafe { GetWindowRect(ISLAND.get(), &mut frame) } != 0
            && unsafe { GetWindowRect(d.hwndItem, &mut control) } != 0
        {
            Some(art::Panel {
                left: (frame.left - control.left) as f32,
                top: (frame.top - control.top) as f32,
                right: (frame.right - control.left) as f32,
                bottom: (frame.bottom - control.top) as f32,
                radius: frame_radius() as f32,
            })
        } else {
            None
        }
    } else {
        None
    };
    if id == HEADER && !expanded {
        // The auto-hide capsule is composited as one clipped surface.
        if capsule::active() {
            return;
        }
        let shade = if pressed {
            0x474749
        } else if focused {
            ACCENT
        } else {
            art::mix(BG, HOVER_BG, hover)
        };
        fill(dc, &r, shade);
        if let Some(message) = FEEDBACK.get() {
            island_text(ink, r, message, 16, INK, DT_CENTER);
        }
        return;
    }

    let surface_bg = if nav::bar_slot(id) || id == HEADER || id == SETTINGS_BTN {
        BG
    } else {
        DRAWER_BG
    };
    let lift = motion::icon_lift(id);
    let row = nav::button_row(id);
    let file = match row.as_ref().map(|row| &row.action) {
        Some(nav::Action::Open(Shortcut::Item(path))) => Some(path.as_path()),
        _ => None,
    };
    let symbol = match id {
        HEADER => Some(art::Symbol::Collapse(nav::dock().edge)),
        SETTINGS_BTN => Some(art::Symbol::Settings),
        GROUP_BACK => Some(art::Symbol::Back),
        PREV | MORE_PREV => Some(art::Symbol::Prev),
        NEXT | MORE_NEXT => Some(art::Symbol::Next),
        _ => None,
    };
    if let Some(symbol) = symbol {
        art::draw(
            dc,
            ink,
            r,
            symbol,
            hover,
            focused,
            pressed,
            surface_bg,
            panel,
        );
        return;
    }
    if let Some(row) = row.as_ref() {
        let selected = match (&row.action, VIEW.get()) {
            (nav::Action::Open(Shortcut::Group(group)), View::Group(open)) => *group == open,
            (nav::Action::More, View::More) => true,
            _ => false,
        };
        art::tile_background(
            dc,
            r,
            hover,
            focused,
            pressed,
            selected,
            row.accent,
            surface_bg,
            panel,
        );
        let label_height = 17;
        let icon_side = (r.bottom - label_height - 4).min(32).min(r.right).max(0);
        let x = (r.right - icon_side) / 2;
        let y = (r.bottom - label_height - icon_side) / 2 + 1;
        let icon_color = match row.symbol {
            art::Symbol::Category(_) | art::Symbol::CustomFolder | art::Symbol::System(_) => {
                bright(row.accent, 0.20)
            }
            art::Symbol::More | art::Symbol::Less if selected => bright(ACCENT, 0.25),
            _ => SILVER,
        };
        art::emblem(
            ink,
            area(x, y, x + icon_side, y + icon_side),
            art::Icon {
                symbol: row.symbol,
                file,
            },
            row.accent,
            icon_color,
            lift,
            file.is_none(),
            row.empty,
        );
        if let Some(n) = row.count
            && n > 0
        {
            art::count_chip(ink, r.right, r.top, n);
        }
        if row.pinned_badge {
            art::pinned_dot(ink, (x + icon_side + 1).min(r.right - 8), y.max(4));
        }
        island_text(
            ink,
            area(2, r.bottom - label_height, r.right - 2, r.bottom),
            &row.title,
            12,
            if row.empty { MUTED } else { INK },
            DT_CENTER,
        );
    }
}

fn drop_files(handle: HDROP) -> Vec<PathBuf> {
    let mut items = Vec::new();
    unsafe {
        for i in 0..DragQueryFileW(handle, u32::MAX, null_mut(), 0) {
            let len = DragQueryFileW(handle, i, null_mut(), 0);
            let mut buf = vec![0; len as usize + 1];
            let n = DragQueryFileW(handle, i, buf.as_mut_ptr(), len + 1);
            if n > 0 {
                items.push(PathBuf::from(OsString::from_wide(&buf[..n as usize])));
            }
        }
    }
    items
}
fn receive_drop(handle: HDROP) -> io::Result<()> {
    let items = drop_files(handle);
    let mut at = POINT::default();
    unsafe {
        DragQueryPoint(handle, &mut at);
        ClientToScreen(ISLAND.get(), &mut at);
        DragFinish(handle);
    }
    drag::place_paths(&items, drag::placement(at))
}

fn open_target(hwnd: HWND, target: &std::ffi::OsStr) -> io::Result<()> {
    unsafe {
        let path: Vec<_> = target.encode_wide().chain(Some(0)).collect();
        let result = ShellExecuteW(
            hwnd,
            wide("open").as_ptr(),
            path.as_ptr(),
            null_mut(),
            null_mut(),
            SW_SHOWNORMAL,
        );
        if result as isize <= 32 {
            return Err(io::Error::other(format!(
                "ShellExecuteW ({})",
                result as usize
            )));
        }
    }
    Ok(())
}

fn open_item(hwnd: HWND, item: &std::path::Path) -> io::Result<()> {
    open_target(hwnd, item.as_os_str())
}

fn open_system(hwnd: HWND, system: collection::SystemShortcut) -> io::Result<()> {
    open_target(hwnd, std::ffi::OsStr::new(system.target()))
}

fn schedule_frame(hwnd: HWND) {
    if !PENDING.replace(true) {
        unsafe {
            PostMessageW(hwnd, PRESENT, 0, 0);
        }
    }
}

pub(super) fn appearance_changed() {
    let hwnd = ISLAND.get();
    if !hwnd.is_null() {
        refresh();
    }
}

fn paint_background(dc: HDC, ink: HDC, r: RECT) {
    fill(dc, &r, BG);
    if !EXPANDED.get() {
        return;
    }
    let edge = nav::dock().edge;
    let drawer = DRAWER_RECT.get();
    if nav::drawer_open() && drawer.right > drawer.left && drawer.bottom > drawer.top {
        // Two-level surface elevation: bar stays BG, drawer steps up to DRAWER_BG.
        fill(dc, &drawer, DRAWER_BG);
        let divider = match edge {
            DockEdge::Top => area(drawer.left + 8, drawer.top, drawer.right - 8, drawer.top + 1),
            DockEdge::Bottom => area(
                drawer.left + 8,
                drawer.bottom - 1,
                drawer.right - 8,
                drawer.bottom,
            ),
            DockEdge::Left => area(drawer.left, drawer.top + 8, drawer.left + 1, drawer.bottom - 8),
            DockEdge::Right => area(
                drawer.right - 1,
                drawer.top + 8,
                drawer.right,
                drawer.bottom - 8,
            ),
        };
        fill(dc, &divider, EDGE);

        // Drawer header bar: Back button (left) + icon + title/breadcrumb + count (right).
        if drawer.bottom - drawer.top >= tiles::HEADER_HEIGHT {
            let header_line = area(
                drawer.left + 10,
                drawer.top + tiles::HEADER_HEIGHT - 1,
                drawer.right - 10,
                drawer.top + tiles::HEADER_HEIGHT,
            );
            fill(dc, &header_line, PLATE_BG);
            if let Some((sym, accent, heading, total)) = nav::drawer_header() {
                let icon_rect = area(
                    drawer.left + 40,
                    drawer.top + 9,
                    drawer.left + 56,
                    drawer.top + 25,
                );
                art::header_icon(ink, icon_rect, sym, bright(accent, 0.20));
                let title_rect = area(
                    drawer.left + 60,
                    drawer.top + 4,
                    (drawer.right - 68).max(drawer.left + 64),
                    drawer.top + tiles::HEADER_HEIGHT - 4,
                );
                let display = if VIEW.get() == View::Search {
                    format!("{heading}_")
                } else {
                    heading
                };
                island_text(ink, title_rect, &display, 13, INK, DT_LEFT);
                let lang = crate::language();
                let count_label = format!("{total} {}", lang.pick("项", "items"));
                let count_rect = area(
                    (drawer.right - 66).max(drawer.left + 64),
                    drawer.top + 4,
                    drawer.right - 12,
                    drawer.top + tiles::HEADER_HEIGHT - 4,
                );
                island_text(ink, count_rect, &count_label, 11, MUTED, DT_RIGHT);
            }
        }

        let body = area(
            drawer.left,
            drawer.top + tiles::HEADER_HEIGHT,
            drawer.right,
            drawer.bottom,
        );
        let active_count = if nav::more_open() {
            nav::more_len()
        } else {
            nav::len()
        };
        let active_page = if nav::more_open() {
            nav::MORE_PAGE.get()
        } else {
            PAGE.get()
        };
        if active_count == 0 && body.bottom > body.top {
            let empty_text = if VIEW.get() == View::Search {
                crate::language().pick("没有匹配项，按 Esc 返回", "No matches — press Esc")
            } else {
                crate::language().text().empty
            };
            island_text(ink, body, empty_text, 13, MUTED, DT_CENTER);
        }
        if active_count > GRID_PAGE && drawer.bottom - drawer.top >= 40 {
            let pages = active_count.div_ceil(GRID_PAGE);
            let footer = area(
                drawer.left + 58,
                drawer.bottom - 34,
                (drawer.right - 58).max(drawer.left + 60),
                drawer.bottom - 6,
            );
            art::pagination_dots(ink, footer, active_page, pages);
        }
    }

    if let Some(message) = FEEDBACK.get() {
        let mut target = if nav::drawer_open() && drawer.bottom > drawer.top {
            drawer
        } else {
            r
        };
        target.top = (target.bottom - 34).max(target.top);
        island_text(ink, target, message, 13, SILVER, DT_CENTER);
    }
}

fn scroll_page(delta: i16) {
    if !EXPANDED.get() || !nav::drawer_open() || delta == 0 {
        return;
    }
    let (page, count) = if nav::more_open() {
        (&nav::MORE_PAGE, nav::more_len())
    } else {
        (&PAGE, nav::len())
    };
    if count <= GRID_PAGE {
        return;
    }
    let max_page = count.saturating_sub(1) / GRID_PAGE;
    let next = if delta < 0 {
        (page.get() + 1).min(max_page)
    } else {
        page.get().saturating_sub(1)
    };
    if page.replace(next) != next {
        tips::dismiss();
        motion::clear_hover();
        refresh();
    }
}

pub(super) unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    if drag::internal_move(hwnd, msg, lp) {
        return 0;
    }
    match msg {
        settings::DISPATCH => {
            settings::dispatch(wp);
            0
        }
        WM_NOTIFYFORMAT => NFR_UNICODE as isize,
        WM_NOTIFY => {
            tips::notify(lp).unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, wp, lp) })
        }
        WM_MEASUREITEM if menu::measure(lp) => 1,
        WM_MENUSELECT => {
            menu::select(wp, lp);
            0
        }
        WM_DRAWITEM => {
            let d = unsafe { &*(lp as *const DRAWITEMSTRUCT) };
            if menu::draw(d) {
                return 1;
            }
            if unsafe { GetObjectType(d.hDC) } == OBJ_MEMDC as u32 {
                draw(d, d.hDC);
            } else {
                schedule_frame(hwnd);
            }
            1
        }
        PRESENT => {
            PENDING.set(false);
            item_icon::clear_paint_timer(hwnd);
            if let Err(error) = surface::present(hwnd) {
                report(&error);
                unsafe {
                    DestroyWindow(hwnd);
                }
            }
            0
        }
        item_icon::READY => {
            item_icon::receive(hwnd);
            0
        }
        WM_MOUSEWHEEL => {
            let delta = (wp >> 16) as i16;
            scroll_page(delta);
            0
        }
        WM_CHAR if EXPANDED.get() => {
            let code = wp as u32;
            if code == 8 {
                nav::search_pop();
            } else if code == 27 {
                nav::back();
            } else if code >= 32
                && let Some(ch) = char::from_u32(code)
            {
                nav::search_push(ch);
            }
            0
        }
        WM_KEYDOWN if EXPANDED.get() => {
            let key = wp as u16;
            if key == VK_BACK && !nav::search_query().is_empty() {
                nav::search_pop();
                return 0;
            }
            if key == VK_RETURN && VIEW.get() == View::Search && nav::len() > 0 {
                if let Err(e) = nav::activate(hwnd, GROUP_FIRST) {
                    report(&e);
                }
                return 0;
            }
            unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
        }
        WM_WINDOWPOSCHANGED => {
            let result = unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
            let pos = unsafe { &*(lp as *const WINDOWPOS) };
            if pos.flags & (SWP_HIDEWINDOW | SWP_SHOWWINDOW) != 0 || pos.flags & SWP_NOZORDER == 0 {
                surface::sync_backdrop(hwnd);
            }
            result
        }
        WM_DISPLAYCHANGE
        | WM_SETTINGCHANGE
        | WM_FONTCHANGE
        | WM_THEMECHANGED
        | WM_DWMCOMPOSITIONCHANGED => {
            if matches!(msg, WM_FONTCHANGE | WM_SETTINGCHANGE) {
                clear_labels();
            }
            if msg == WM_DWMCOMPOSITIONCHANGED {
                backdrop::reset();
            }
            if matches!(msg, WM_DISPLAYCHANGE | WM_SETTINGCHANGE) && !ISLAND.get().is_null() {
                refresh();
            } else {
                appearance_changed();
            }
            unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => unsafe {
            let mut ps = PAINTSTRUCT::default();
            BeginPaint(hwnd, &mut ps);
            schedule_frame(hwnd);
            EndPaint(hwnd, &ps);
            0
        },
        WM_CONTEXTMENU => {
            tips::dismiss();
            if let Err(error) = actions::context(hwnd, wp, lp) {
                report(&error);
            }
            0
        }
        WM_ENTERMENULOOP | WM_EXITMENULOOP => {
            autohide::IN_MENU.set(msg == WM_ENTERMENULOOP);
            if msg == WM_EXITMENULOOP {
                autohide::check_later();
            }
            unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
        }
        WM_MOUSEMOVE if nav::dock().mode == DockMode::AutoHide => {
            autohide::pointer_move(hwnd, wp);
            0
        }
        WM_MOUSELEAVE => {
            autohide::pointer_left();
            0
        }
        WM_DROPFILES => {
            if let Err(e) = receive_drop(wp as HDROP) {
                report(&e);
            }
            0
        }
        WM_TIMER if wp == drag::HOVER_OPEN => {
            drag::hover_open();
            0
        }
        WM_TIMER if wp == RESIZE_TIMER => {
            refresh();
            0
        }
        WM_TIMER if wp == item_icon::PAINT_TIMER => {
            item_icon::clear_paint_timer(hwnd);
            schedule_frame(hwnd);
            0
        }
        WM_TIMER if wp == autohide::LEAVE_TIMER => {
            autohide::check(hwnd);
            0
        }
        WM_TIMER if wp == HOVER_TIMER => {
            motion::tick(hwnd);
            0
        }
        WM_TIMER if wp == 1 => {
            unsafe {
                KillTimer(hwnd, 1);
            }
            FEEDBACK.set(None);
            refresh();
            0
        }
        WM_ACTIVATE if wp & 0xffff == 0 => {
            if !drag::active() && !autohide::IN_MENU.get() {
                collapse(hwnd);
            }
            0
        }
        WM_COMMAND => {
            tips::dismiss();
            let id = (wp & 0xffff) as i32;
            if lp == 0
                && let Some(result) = menu::command(hwnd, id as u32)
            {
                if let Err(error) = result {
                    report(&error);
                }
                return 0;
            }
            if TRANSITION.get().is_some_and(|m| m.closing) {
                if id != IDCANCEL {
                    expand_home();
                }
                return 0;
            }
            match id {
                HEADER => {
                    if EXPANDED.get() {
                        collapse(hwnd);
                        return 0;
                    }
                    if let Err(e) = nav::reload() {
                        report(&e);
                        return 0;
                    }
                    unsafe { SetForegroundWindow(hwnd) };
                    expand_home();
                }
                SETTINGS_BTN => {
                    if let Err(e) = settings::open() {
                        report(&e);
                    }
                }
                GROUP_BACK => nav::back(),
                PREV | NEXT | MORE_PREV | MORE_NEXT => {
                    let (page, count, first) = if matches!(id, MORE_PREV | MORE_NEXT) {
                        (&nav::MORE_PAGE, nav::more_len(), MORE_FIRST)
                    } else {
                        (&PAGE, nav::len(), GROUP_FIRST)
                    };
                    page.set(if matches!(id, PREV | MORE_PREV) {
                        page.get().saturating_sub(1)
                    } else {
                        (page.get() + 1).min(count.saturating_sub(1) / GRID_PAGE)
                    });
                    refresh();
                    unsafe {
                        windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(GetDlgItem(
                            hwnd, first,
                        ));
                    }
                }
                IDCANCEL if drag::active() => drag::cancel(),
                IDCANCEL => nav::back(),
                id if (FIRST..FIRST + SLOTS as i32).contains(&id) => {
                    if let Err(e) = nav::activate(hwnd, id) {
                        report(&e);
                    }
                }
                _ => {}
            }
            0
        }
        WM_DESTROY => {
            settings::shutdown();
            ISLAND.set(null_mut());
            item_icon::clear_paint_timer(hwnd);
            item_icon::reset();
            CHILD_LAYOUT.take();
            backdrop::reset();
            drag::unregister(hwnd);
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mouse_focus_does_not_light_the_collapse_button() {
        EXPANDED.set(true);
        VIEW.set(View::Home);
        let mut bitmap = Bitmap::new(32, 40).unwrap();
        let d = DRAWITEMSTRUCT {
            CtlID: HEADER as u32,
            itemState: ODS_FOCUS,
            hDC: bitmap.dc,
            rcItem: area(0, 0, 32, 40),
            ..Default::default()
        };
        KEYBOARD.set(false);
        draw(&d, d.hDC);
        let idle = bitmap.pixels().to_vec();
        assert_eq!(idle[20 * 32 + 4], idle[0]);
        assert_eq!(idle[12 * 32 + 8], idle[0]); // no enclosing tile under the chevron
        KEYBOARD.set(true);
        draw(&d, d.hDC);
        assert_ne!(bitmap.pixels()[20 * 32 + 4], idle[0]);
        KEYBOARD.set(false);
        draw(&d, d.hDC);
        assert_eq!(bitmap.pixels(), idle.as_slice());
    }
}
