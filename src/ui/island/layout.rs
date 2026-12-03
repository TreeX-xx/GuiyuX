// Single-drawer island layout. See .agents/notes/ui-redesign.md.
use super::*;

pub(super) use tiles::BAR_CELL as CELL;
use tiles::BAR_DEPTH;
pub(super) const SETTINGS_LEN: i32 = 28;
pub(super) const COLLAPSE_LEN: i32 = 30;
pub(super) const CONTROLS_LEN: i32 = SETTINGS_LEN + COLLAPSE_LEN + 2;

pub(super) fn work_area() -> RECT {
    let mut work = RECT::default();
    unsafe {
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0) == 0 {
            work = area(
                0,
                0,
                GetSystemMetrics(SM_CXSCREEN),
                GetSystemMetrics(SM_CYSCREEN),
            );
        }
    }
    work
}

impl Dock {
    pub(super) fn idle_size(self, hover: f32, feedback: bool) -> (i32, i32) {
        if feedback {
            return (196, 36);
        }
        match APPEARANCE_STYLE.get().collapsed {
            CollapsedStyle::Arc => {
                if self.mode == DockMode::AutoHide {
                    capsule::STYLE.tucked_size(self.edge)
                } else {
                    self.edge.orient(
                        100 + (hover * 15.).round() as i32,
                        18 + (hover * 2.).round() as i32,
                    )
                }
            }
            CollapsedStyle::Notch => {
                if self.mode == DockMode::AutoHide {
                    capsule::notch_tucked_size(self.edge)
                } else {
                    let base_len = if self.edge.vertical() { 92 } else { 104 };
                    self.edge.orient(
                        base_len + (hover * 12.).round() as i32,
                        18 + (hover * 2.).round() as i32,
                    )
                }
            }
            CollapsedStyle::Ghost => {
                if self.mode == DockMode::AutoHide {
                    capsule::ghost_tucked_size(self.edge)
                } else {
                    let base_len = if self.edge.vertical() { 120 } else { 140 };
                    self.edge.orient(base_len, 8)
                }
            }
        }
    }

    pub(super) fn idle_margin(self) -> i32 {
        match APPEARANCE_STYLE.get().collapsed {
            CollapsedStyle::Arc => {
                if self.mode == DockMode::AutoHide {
                    0
                } else {
                    8
                }
            }
            CollapsedStyle::Notch | CollapsedStyle::Ghost => 0,
        }
    }

    pub(super) fn frame(self, work: RECT, w: i32, h: i32, gap: i32) -> RECT {
        let gap = gap.clamp(
            0,
            ((work.right - work.left).min(work.bottom - work.top) - 1).max(0) / 2,
        );
        let w = w.clamp(1, (work.right - work.left - 2 * gap).max(1));
        let h = h.clamp(1, (work.bottom - work.top - 2 * gap).max(1));
        let center_x = work.left + (work.right - work.left - w) / 2;
        let center_y = work.top + (work.bottom - work.top - h) / 2;
        let (x, y) = match self.edge {
            DockEdge::Top => (center_x, work.top + gap),
            DockEdge::Bottom => (center_x, work.bottom - gap - h),
            DockEdge::Left => (work.left + gap, center_y),
            DockEdge::Right => (work.right - gap - w, center_y),
        };
        area(x, y, x + w, y + h)
    }
}

impl DockEdge {
    pub(super) fn margin(self, work: RECT, frame: RECT) -> i32 {
        match self {
            Self::Top => frame.top - work.top,
            Self::Bottom => work.bottom - frame.bottom,
            Self::Left => frame.left - work.left,
            Self::Right => work.right - frame.right,
        }
    }
    pub(super) fn vertical(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }

    fn orient(self, length: i32, depth: i32) -> (i32, i32) {
        if self.vertical() {
            (depth, length)
        } else {
            (length, depth)
        }
    }

    // The toolbar stays against its dock edge. The single drawer grows inward
    // in normal reading orientation on every edge.
    pub(super) fn split(self, w: i32, h: i32) -> (RECT, RECT) {
        let dx = w.min(BAR_DEPTH);
        let dy = h.min(BAR_DEPTH);
        match self {
            Self::Top => (area(0, 0, w, dy), area(0, dy, w, h)),
            Self::Bottom => (area(0, h - dy, w, h), area(0, 0, w, h - dy)),
            Self::Left => (area(0, 0, dx, h), area(dx, 0, w, h)),
            Self::Right => (area(w - dx, 0, w, h), area(0, 0, w - dx, h)),
        }
    }

    pub(super) fn tip(self, button: RECT, w: i32, h: i32, work: RECT) -> POINT {
        let center_x = (button.left + button.right - w) / 2;
        let center_y = (button.top + button.bottom - h) / 2;
        let (x, y) = match self {
            Self::Top => (center_x, button.bottom + 6),
            Self::Bottom => (center_x, button.top - h - 6),
            Self::Left => (button.right + 6, center_y),
            Self::Right => (button.left - w - 6, center_y),
        };
        POINT {
            x: x.clamp(work.left, (work.right - w).max(work.left)),
            y: y.clamp(work.top, (work.bottom - h).max(work.top)),
        }
    }
}

pub(super) struct Toolbar {
    edge: DockEdge,
    pub length: i32,
    pub padding: i32,
    pub gap: i32,
}

impl Toolbar {
    pub(super) fn new(edge: DockEdge, slots: usize) -> Self {
        let style = APPEARANCE_STYLE.get();
        let padding = i32::from(style.bar_padding);
        let gap = i32::from(style.item_gap);
        Self {
            edge,
            length: 2 * padding + (CELL + gap) * slots as i32 + CONTROLS_LEN,
            padding,
            gap,
        }
    }

    pub(super) fn size(&self, drawer: bool, count: usize, footer: bool) -> (i32, i32) {
        if drawer {
            let grid_height = tiles::height(count, true, footer);
            let grid_width = tiles::width(count);
            if self.edge.vertical() {
                (BAR_DEPTH + grid_width, self.length.max(grid_height))
            } else {
                (self.length.max(grid_width), BAR_DEPTH + grid_height)
            }
        } else {
            let extra = if !footer {
                0
            } else if self.edge.vertical() {
                196
            } else {
                28
            };
            self.edge.orient(self.length, BAR_DEPTH + extra)
        }
    }

    pub(super) fn panels(&self, w: i32, h: i32) -> (RECT, RECT) {
        self.edge.split(w, h)
    }

    pub(super) fn slot(&self, strip: RECT, at: i32, len: i32) -> [i32; 4] {
        let (w, h) = (strip.right - strip.left, strip.bottom - strip.top);
        let (along, depth) = self.edge.orient(w, h);
        let span = along.min(self.length);
        let pos = |n| (along - span) / 2 + (n * span + self.length / 2) / self.length;
        let inset = (depth + 7) / 12;
        let (x, y) = self.edge.orient(pos(at), inset);
        let (w, h) = self.edge.orient(pos(at + len) - pos(at), depth - 2 * inset);
        [strip.left + x, strip.top + y, w, h]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_and_toolbar_share_the_dock_edge_while_single_drawer_opens_inward() {
        let work = area(60, 30, 1260, 830);
        for edge in [
            DockEdge::Top,
            DockEdge::Bottom,
            DockEdge::Left,
            DockEdge::Right,
        ] {
            for mode in [DockMode::AlwaysVisible, DockMode::AutoHide] {
                let dock = Dock { edge, mode };
                let idle = match (mode, edge.vertical()) {
                    (DockMode::AutoHide, true) => (5, 96),
                    (DockMode::AutoHide, false) => (120, 5),
                    (DockMode::AlwaysVisible, true) => (18, 100),
                    (DockMode::AlwaysVisible, false) => (100, 18),
                };
                assert_eq!(dock.idle_size(0., false), idle);
                let bar = Toolbar::new(edge, BAR_SLOTS);
                let frames = [
                    idle,
                    bar.size(false, 0, false),
                    bar.size(true, GRID_PAGE, true),
                ];
                for (w, h) in frames {
                    let frame = dock.frame(work, w, h, dock.idle_margin());
                    let gap = match edge {
                        DockEdge::Top => frame.top - work.top,
                        DockEdge::Bottom => work.bottom - frame.bottom,
                        DockEdge::Left => frame.left - work.left,
                        DockEdge::Right => work.right - frame.right,
                    };
                    assert_eq!(gap, if mode == DockMode::AutoHide { 0 } else { 8 });
                }
                let slot = |(w, h), at| {
                    let frame = dock.frame(work, w, h, dock.idle_margin());
                    let (strip, _) = bar.panels(w, h);
                    let [x, y, w, h] = bar.slot(strip, at, CELL);
                    (frame.left + x, frame.top + y, w, h)
                };
                for i in 0..BAR_SLOTS {
                    let at = bar.padding + i as i32 * (CELL + bar.gap);
                    assert_eq!(slot(frames[1], at), slot(frames[2], at));
                }
                let (_, drawer) = bar.panels(frames[2].0, frames[2].1);
                assert!(drawer.right - drawer.left >= tiles::width(GRID_PAGE));
                assert!(drawer.bottom - drawer.top >= tiles::height(GRID_PAGE, true, true));
            }
        }
    }

    #[test]
    fn notch_and_ghost_collapsed_styles_stay_flush_to_every_dock_edge() {
        let saved = APPEARANCE_STYLE.get();
        let work = area(60, 30, 1260, 830);
        for (collapsed, auto_h, auto_v, vis_h, vis_v) in [
            (CollapsedStyle::Notch, (88, 14), (14, 76), (104, 18), (18, 92)),
            (CollapsedStyle::Ghost, (160, 5), (5, 140), (140, 8), (8, 120)),
        ] {
            APPEARANCE_STYLE.set(crate::config::Appearance {
                collapsed,
                ..saved
            });
            for edge in [
                DockEdge::Top,
                DockEdge::Bottom,
                DockEdge::Left,
                DockEdge::Right,
            ] {
                for mode in [DockMode::AutoHide, DockMode::AlwaysVisible] {
                    let dock = Dock { edge, mode };
                    let expected = match (mode, edge.vertical()) {
                        (DockMode::AutoHide, false) => auto_h,
                        (DockMode::AutoHide, true) => auto_v,
                        (DockMode::AlwaysVisible, false) => vis_h,
                        (DockMode::AlwaysVisible, true) => vis_v,
                    };
                    assert_eq!(dock.idle_size(0., false), expected);
                    assert_eq!(dock.idle_margin(), 0);
                    let frame = dock.frame(work, expected.0, expected.1, dock.idle_margin());
                    assert_eq!(edge.margin(work, frame), 0);
                }
            }
        }
        APPEARANCE_STYLE.set(saved);
    }
}
