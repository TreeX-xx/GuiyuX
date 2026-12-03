use super::*;
use std::time::Instant;

const HOVER_SECONDS: f32 = 0.14;

#[derive(Clone, Copy)]
struct Hover {
    target: i32,
    from: [f32; BUTTONS.len()],
    started: Option<Instant>,
}
impl Hover {
    fn value(self, slot: usize, now: Instant) -> f32 {
        let target = if self.target == BUTTONS[slot] {
            1.0
        } else {
            0.0
        };
        let Some(start) = self.started else {
            return target;
        };
        let t = (now.duration_since(start).as_secs_f32() / HOVER_SECONDS).min(1.);
        let eased = t * t * (3. - 2. * t);
        self.from[slot] + (target - self.from[slot]) * eased
    }
}
thread_local! {
    static HOVER: Cell<Hover> = const { Cell::new(Hover {
        target:0, from:[0.0; BUTTONS.len()], started:None
    }) };
}

pub(super) fn clear_hover() {
    HOVER.set(Hover {
        target: 0,
        from: [0.0; BUTTONS.len()],
        started: None,
    });
    unsafe {
        KillTimer(ISLAND.get(), HOVER_TIMER);
    }
}

pub(in crate::ui) fn animation_enabled() -> bool {
    let mut enabled = 1i32;
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        );
    }
    enabled != 0
}

// Smooth upward micro-lift on hover (replaces the old 9-degree wobble tilt).
// See .agents/notes/ui-redesign.md.
const LIFT_PX: f32 = 2.0;
pub(super) fn icon_lift(id: i32) -> f32 {
    if (FIRST..FIRST + SLOTS as i32).contains(&id) {
        -LIFT_PX * strength(id)
    } else {
        0.
    }
}

pub(super) fn restore_pointer() {
    let mut p = POINT::default();
    unsafe {
        if GetCursorPos(&mut p) == 0 {
            return;
        }
        let hit = WindowFromPoint(p);
        if GetParent(hit) == ISLAND.get() {
            let id = GetDlgCtrlID(hit);
            if BUTTONS.contains(&id) && HOVER.get().target != id {
                track(hit, id);
            }
        } else if HOVER.get().target != 0 {
            target(0);
        }
    }
}
fn track(hwnd: HWND, id: i32) {
    if track_leave(hwnd) {
        target(id);
    }
}

pub(super) fn track_leave(hwnd: HWND) -> bool {
    let mut tracking = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    unsafe { TrackMouseEvent(&mut tracking) != 0 }
}

pub(super) fn strength(id: i32) -> f32 {
    BUTTONS
        .iter()
        .position(|button| *button == id)
        .map_or(0.0, |slot| HOVER.get().value(slot, Instant::now()))
}

fn redraw(hwnd: HWND) {
    if EXPANDED.get() || FEEDBACK.get().is_some() {
        schedule_frame(hwnd);
    } else {
        refresh();
    }
}

pub(super) fn target(id: i32) {
    let hwnd = ISLAND.get();
    let now = Instant::now();
    let old = HOVER.get();
    if old.target == id {
        return;
    }
    let from = std::array::from_fn(|slot| old.value(slot, now));
    let animate = animation_enabled() && unsafe { SetTimer(hwnd, HOVER_TIMER, 15, None) } != 0;
    HOVER.set(Hover {
        target: id,
        from,
        started: animate.then_some(now),
    });
    if !animate {
        unsafe {
            KillTimer(hwnd, HOVER_TIMER);
        }
    }
    redraw(hwnd);
}

pub(super) fn tick(hwnd: HWND) {
    let mut hover = HOVER.get();
    if hover
        .started
        .is_none_or(|t| t.elapsed().as_secs_f32() >= HOVER_SECONDS)
    {
        hover.started = None;
        HOVER.set(hover);
        unsafe {
            KillTimer(hwnd, HOVER_TIMER);
        }
    }
    redraw(hwnd);
}

pub(super) unsafe extern "system" fn input(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    let id = id as i32;
    if drag::button_input(hwnd, id, msg, wp, lp) {
        return 0;
    }
    match msg {
        WM_MOUSEWHEEL => {
            unsafe { SendMessageW(ISLAND.get(), msg, wp, lp) };
            return 0;
        }
        WM_CHAR => {
            if EXPANDED.get() {
                unsafe { SendMessageW(ISLAND.get(), msg, wp, lp) };
                return 0;
            }
        }
        WM_KEYDOWN if wp as u16 == windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_BACK => {
            if EXPANDED.get() && !nav::search_query().is_empty() {
                unsafe { SendMessageW(ISLAND.get(), msg, wp, lp) };
                return 0;
            }
        }
        WM_MOUSEMOVE => {
            if !capsule::active() && HOVER.get().target != id {
                track(hwnd, id);
            }
            autohide::pointer_move(hwnd, wp);
        }
        WM_MOUSELEAVE => {
            if !capsule::active() && HOVER.get().target == id {
                target(0);
            }
            autohide::pointer_left();
        }
        _ => {}
    }
    unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hover_lift_is_smooth_and_clamped_to_bar_and_grid_slots() {
        clear_hover();
        assert_eq!(icon_lift(FIRST), 0.);
        assert_eq!(icon_lift(HEADER), 0.);
        HOVER.set(Hover {
            target: FIRST,
            from: [0.0; BUTTONS.len()],
            started: None,
        });
        assert_eq!(icon_lift(FIRST), -LIFT_PX);
        assert_eq!(icon_lift(FIRST + 1), 0.);
        clear_hover();
    }
}
