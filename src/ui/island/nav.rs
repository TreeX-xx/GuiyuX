// Island navigation state, single-drawer stack, and live Type-to-Filter search.
// See .agents/notes/ui-redesign.md.
use super::*;
use crate::collection::{self, Category, Group, OTHER, Shortcut};
use crate::config::Settings;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum View {
    #[default]
    Home,
    More,
    Group(Group),
    Search,
}
#[derive(Clone, PartialEq, Eq)]
pub(super) enum Action {
    Open(Shortcut),
    More,
}
#[derive(Clone)]
pub(super) struct Row {
    pub title: String,
    pub detail: String,
    pub symbol: art::Symbol,
    pub accent: u32,
    pub count: Option<usize>,
    pub pinned_badge: bool,
    pub empty: bool,
    pub action: Action,
}

impl Row {
    pub(super) fn full_name(&self) -> std::borrow::Cow<'_, str> {
        if let Action::Open(Shortcut::Item(p)) = &self.action {
            return p.file_name().unwrap_or(p.as_os_str()).to_string_lossy();
        }
        (&self.title).into()
    }
}

fn shortcut_title(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((stem, ext))
            if !stem.is_empty()
                && (ext.eq_ignore_ascii_case("lnk") || ext.eq_ignore_ascii_case("url")) =>
        {
            stem
        }
        _ => name,
    }
}

thread_local! {
    static DATA: RefCell<Settings> = RefCell::default();
    pub(super) static VIEW: Cell<View> = const { Cell::new(View::Home) };
    static PARENT: Cell<View> = const { Cell::new(View::Home) };
    static BAR_DATA: RefCell<Vec<Row>> = const { RefCell::new(Vec::new()) };
    pub(super) static MORE_PAGE: Cell<usize> = const { Cell::new(0) };
    static MORE_DATA: RefCell<Vec<Row>> = const { RefCell::new(Vec::new()) };
    static ROW_DATA: RefCell<Vec<Row>> = const { RefCell::new(Vec::new()) };
    static SEARCH_QUERY: RefCell<String> = const { RefCell::new(String::new()) };
}

pub(super) fn len() -> usize {
    ROW_DATA.with_borrow(Vec::len)
}
pub(super) fn row(index: usize) -> Option<Row> {
    ROW_DATA.with_borrow(|r| r.get(index).cloned())
}
pub(super) fn drawer_open() -> bool {
    VIEW.get() != View::Home
}
pub(super) fn more_open() -> bool {
    VIEW.get() == View::More
}
pub(super) fn more_len() -> usize {
    MORE_DATA.with_borrow(Vec::len)
}
pub(super) fn bar_len() -> usize {
    BAR_DATA.with_borrow(Vec::len)
}
pub(super) fn bar_slot(id: i32) -> bool {
    (FIRST..MORE_FIRST).contains(&id)
}
pub(super) fn search_query() -> String {
    SEARCH_QUERY.with_borrow(String::clone)
}
pub(super) fn search_clear() {
    SEARCH_QUERY.with_borrow_mut(String::clear);
}

pub(super) fn drawer_header() -> Option<(art::Symbol, u32, String, usize)> {
    let lang = crate::language();
    match VIEW.get() {
        View::Home => None,
        View::More => Some((
            art::Symbol::More,
            SILVER,
            lang.pick("更多分类与入口", "More categories & shortcuts").into(),
            more_len(),
        )),
        View::Group(group) => DATA.with_borrow(|data| {
            let (symbol, accent) = match group {
                Group::Builtin(cat) => (art::Symbol::Category(cat), hue(cat)),
                Group::Folder(_) => (art::Symbol::CustomFolder, CUSTOM_FOLDER_HUE),
            };
            let name = data.group_name(group, lang);
            let heading = if PARENT.get() == View::More {
                format!("{} / {name}", lang.pick("更多", "More"))
            } else {
                name
            };
            Some((symbol, accent, heading, len()))
        }),
        View::Search => Some((
            art::Symbol::Search,
            ACCENT,
            SEARCH_QUERY.with_borrow(String::clone),
            len(),
        )),
    }
}

pub(super) fn button_row(id: i32) -> Option<Row> {
    if bar_slot(id) {
        return BAR_DATA.with_borrow(|r| r.get((id - FIRST) as usize).cloned());
    }
    if VIEW.get() == View::More && (MORE_FIRST..GROUP_FIRST).contains(&id) {
        return MORE_DATA.with_borrow(|r| {
            r.get(MORE_PAGE.get() * GRID_PAGE + (id - MORE_FIRST) as usize)
                .cloned()
        });
    }
    if matches!(VIEW.get(), View::Group(_) | View::Search)
        && (GROUP_FIRST..GROUP_FIRST + GRID_PAGE as i32).contains(&id)
    {
        return row(PAGE.get() * GRID_PAGE + (id - GROUP_FIRST) as usize);
    }
    None
}
pub(super) fn auto_sort() -> bool {
    DATA.with_borrow(|s| s.auto_sort)
}
pub(super) fn dock() -> Dock {
    DATA.with_borrow(|s| s.dock)
}
pub(super) fn reload() -> io::Result<()> {
    set_data(collection::current()?);
    Ok(())
}
pub(super) fn set_data(settings: Settings) {
    DATA.replace(settings);
    rebuild();
}
pub(super) fn rebuild() {
    let lang = crate::language();
    DATA.with_borrow(|data| {
        let is_pinned_on_bar = |entry: &Shortcut| {
            data.bar
                .iter()
                .take(BAR_CAPACITY)
                .any(|slot| slot == entry)
        };
        let make_row = |entry: Shortcut, item: Option<&collection::Item>, in_drawer: bool| {
            let mut title = data.title(&entry, lang);
            match &entry {
                Shortcut::Group(g) => {
                    let (symbol, accent) = match g {
                        Group::Builtin(cat) => (art::Symbol::Category(*cat), hue(*cat)),
                        Group::Folder(_) => (art::Symbol::CustomFolder, CUSTOM_FOLDER_HUE),
                    };
                    let n = data.count(*g);
                    Row {
                        title,
                        detail: format!("{n} {}", lang.pick("项收藏", "items")),
                        symbol,
                        accent,
                        count: Some(n),
                        pinned_badge: false,
                        empty: n == 0,
                        action: Action::Open(entry),
                    }
                }
                Shortcut::Item(p) => {
                    let item = item.or_else(|| data.items.iter().find(|i| &i.path == p));
                    let is_dir = item.is_some_and(|i| i.directory);
                    if !is_dir {
                        title.truncate(shortcut_title(&title).len());
                    }
                    let (symbol, accent) = if is_dir {
                        (art::Symbol::Directory, hue(Category::Folders))
                    } else {
                        (
                            art::Symbol::File,
                            match item.map(|i| i.group) {
                                Some(Group::Builtin(c)) => hue(c),
                                Some(Group::Folder(_)) => CUSTOM_FOLDER_HUE,
                                None => SILVER,
                            },
                        )
                    };
                    let detail = p.parent().unwrap_or(p).to_string_lossy().into_owned();
                    let pinned_badge = in_drawer && is_pinned_on_bar(&entry);
                    Row {
                        title,
                        detail,
                        symbol,
                        accent,
                        count: None,
                        pinned_badge,
                        empty: false,
                        action: Action::Open(entry),
                    }
                }
                Shortcut::System(sys) => Row {
                    title,
                    detail: sys.detail(lang).into(),
                    symbol: art::Symbol::System(*sys),
                    accent: SYSTEM_HUE,
                    count: None,
                    pinned_badge: in_drawer && is_pinned_on_bar(&entry),
                    empty: false,
                    action: Action::Open(entry),
                },
            }
        };
        {
            let mut bar: Vec<_> = data
                .bar
                .iter()
                .take(BAR_CAPACITY)
                .cloned()
                .map(|entry| make_row(entry, None, false))
                .collect();
            bar.push(Row {
                title: if more_open() {
                    lang.pick("折叠更多", "Show less")
                } else {
                    lang.pick("更多", "More")
                }
                .into(),
                detail: String::new(),
                symbol: if more_open() {
                    art::Symbol::Less
                } else {
                    art::Symbol::More
                },
                accent: ACCENT,
                count: None,
                pinned_badge: false,
                empty: false,
                action: Action::More,
            });
            BAR_DATA.replace(bar);
        }
        let more: Vec<_> = if VIEW.get() == View::More {
            let mut entries = Vec::new();
            let other = Shortcut::Group(OTHER);
            entries.extend(
                data.bar
                    .iter()
                    .skip(BAR_CAPACITY)
                    .filter(|s| **s != other)
                    .cloned(),
            );
            for g in data.groups() {
                let key = Shortcut::Group(g);
                if g != OTHER && !data.bar.contains(&key) {
                    entries.push(key);
                }
            }
            if !data.bar.iter().take(BAR_CAPACITY).any(|key| key == &other) {
                entries.push(other);
            }
            entries
                .into_iter()
                .map(|entry| make_row(entry, None, true))
                .collect()
        } else {
            Vec::new()
        };
        if VIEW.get() == View::More {
            MORE_PAGE.set(
                MORE_PAGE
                    .get()
                    .min(more.len().saturating_sub(1) / GRID_PAGE),
            );
        }
        MORE_DATA.replace(more);
        let rows = match VIEW.get() {
            View::Group(g) => data
                .items
                .iter()
                .filter(|it| it.group == g)
                .map(|it| make_row(Shortcut::Item(it.path.clone()), Some(it), true))
                .collect::<Vec<_>>(),
            View::Search => {
                let needle = SEARCH_QUERY.with_borrow(|q| q.trim().to_lowercase());
                if needle.is_empty() {
                    Vec::new()
                } else {
                    let mut matches: Vec<Row> = data
                        .items
                        .iter()
                        .filter(|it| {
                            collection::file_name(&it.path)
                                .to_lowercase()
                                .contains(&needle)
                        })
                        .map(|it| make_row(Shortcut::Item(it.path.clone()), Some(it), true))
                        .collect();
                    for g in data.groups() {
                        if data.group_name(g, lang).to_lowercase().contains(&needle) {
                            matches.push(make_row(Shortcut::Group(g), None, true));
                        }
                    }
                    for sys in collection::SystemShortcut::ALL {
                        let zh = sys.name(crate::language::Language::Chinese).to_lowercase();
                        let en = sys.name(crate::language::Language::English).to_lowercase();
                        if zh.contains(&needle) || en.contains(&needle) {
                            matches.push(make_row(Shortcut::System(sys), None, true));
                        }
                    }
                    matches
                }
            }
            _ => Vec::new(),
        };
        PAGE.set(PAGE.get().min(rows.len().saturating_sub(1) / GRID_PAGE));
        ROW_DATA.replace(rows);
    });
}

pub(super) fn search_push(ch: char) {
    SEARCH_QUERY.with_borrow_mut(|q| {
        if q.chars().count() < 40 {
            q.push(ch);
        }
    });
    if VIEW.get() != View::Search {
        show(View::Search);
    } else {
        PAGE.set(0);
        rebuild();
        refresh();
    }
}

pub(super) fn search_pop() {
    let empty = SEARCH_QUERY.with_borrow_mut(|q| {
        q.pop();
        q.is_empty()
    });
    if empty {
        if VIEW.get() == View::Search {
            show(View::Home);
        }
    } else {
        PAGE.set(0);
        rebuild();
        refresh();
    }
}

pub(super) fn show(view: View) {
    let opening = !EXPANDED.replace(true) || TRANSITION.get().is_some_and(|m| m.closing);
    motion::clear_hover();
    let old = VIEW.replace(view);
    if !opening && old != view {
        autohide::changing_view();
    }
    if view != View::Search {
        search_clear();
    }
    if matches!(view, View::Group(_)) && !matches!(old, View::Group(_)) {
        PARENT.set(if old == View::Search { View::Home } else { old });
    }
    if view == View::Home || (view == View::More && old == View::Home) {
        MORE_PAGE.set(0);
    }
    PAGE.set(0);
    FEEDBACK.set(None);
    rebuild();
    if opening && view == View::Home && dock().mode == DockMode::AutoHide && drag::active() {
        stop_transition(ISLAND.get());
    } else {
        start_transition(ISLAND.get(), false, !opening);
    }
    refresh();
}
pub(super) fn back() {
    match VIEW.get() {
        View::Home => collapse(ISLAND.get()),
        View::Search => {
            search_clear();
            show(View::Home);
        }
        View::More => {
            show(View::Home);
            unsafe {
                windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(GetDlgItem(
                    ISLAND.get(),
                    FIRST + bar_len() as i32 - 1,
                ));
            }
        }
        View::Group(g) => {
            let parent = PARENT.get();
            show(parent);
            let key = Action::Open(Shortcut::Group(g));
            let bar = BAR_DATA.with_borrow(|r| r.iter().position(|r| r.action == key));
            let id = if let Some(i) = bar {
                Some(FIRST + i as i32)
            } else if parent == View::More {
                MORE_DATA
                    .with_borrow(|r| r.iter().position(|r| r.action == key))
                    .map(|index| {
                        MORE_PAGE.set(index / GRID_PAGE);
                        refresh();
                        MORE_FIRST + (index % GRID_PAGE) as i32
                    })
            } else {
                None
            };
            if let Some(id) = id {
                unsafe {
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(GetDlgItem(
                        ISLAND.get(),
                        id,
                    ));
                }
            }
        }
    }
}
pub(super) fn activate(hwnd: HWND, id: i32) -> io::Result<()> {
    let Some(row) = button_row(id) else {
        return Ok(());
    };
    match row.action {
        Action::More => {
            show(if more_open() { View::Home } else { View::More });
            return Ok(());
        }
        Action::Open(Shortcut::Group(g)) => {
            if VIEW.get() == View::Group(g) {
                back();
                return Ok(());
            }
            show(View::Group(g));
        }
        Action::Open(Shortcut::Item(p)) => {
            open_item(hwnd, &p)?;
            collapse(hwnd);
            return Ok(());
        }
        Action::Open(Shortcut::System(sys)) => {
            open_system(hwnd, sys)?;
            collapse(hwnd);
            return Ok(());
        }
    }
    unsafe {
        windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(GetDlgItem(
            hwnd,
            if len() > 0 { GROUP_FIRST } else { GROUP_BACK },
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shorter_launch_labels_preserve_names_and_paths_for_hover_and_open() {
        let cases = [
            ("团队工具.LNK", false, "团队工具"),
            ("帮助中心.url", false, "帮助中心"),
            ("记录 01.docx", false, "记录 01.docx"),
            ("资料.lnk", true, "资料.lnk"),
        ];
        let mut data = Settings::default();
        let parent = std::path::Path::new("原始位置");
        for (name, directory, _) in cases {
            data.items.push(collection::Item {
                path: parent.join(name),
                group: OTHER,
                manual: true,
                directory,
            });
        }
        VIEW.set(View::Group(OTHER));
        DATA.replace(data);
        rebuild();
        for (i, (name, _, label)) in cases.into_iter().enumerate() {
            let row = button_row(GROUP_FIRST + i as i32).unwrap();
            assert_eq!(row.title, label);
            assert_eq!(row.full_name(), name);
            assert_eq!(row.detail, parent.to_string_lossy());
            assert!(row.action == Action::Open(Shortcut::Item(parent.join(name))));
        }
    }

    #[test]
    fn custom_folders_and_builtin_folders_use_distinct_symbols() {
        let mut data = Settings::default();
        let custom = data.add_folder("项目资料");
        data.bar = vec![
            Shortcut::Group(Group::Builtin(Category::Folders)),
            Shortcut::Group(custom),
        ];
        VIEW.set(View::Home);
        DATA.replace(data);
        rebuild();
        let builtin = button_row(FIRST).unwrap();
        let user = button_row(FIRST + 1).unwrap();
        assert!(builtin.symbol == art::Symbol::Category(Category::Folders));
        assert!(user.symbol == art::Symbol::CustomFolder);
        assert_ne!(builtin.accent, user.accent);
    }

    #[test]
    fn search_filters_collected_items_by_name() {
        let mut data = Settings::default();
        data.items.push(collection::Item {
            path: PathBuf::from("C:/Work/Architecture.pdf"),
            group: Group::Builtin(Category::Documents),
            manual: true,
            directory: false,
        });
        data.items.push(collection::Item {
            path: PathBuf::from("C:/Work/Notes.txt"),
            group: Group::Builtin(Category::Documents),
            manual: true,
            directory: false,
        });
        DATA.replace(data);
        SEARCH_QUERY.replace("arch".into());
        VIEW.set(View::Search);
        rebuild();
        assert_eq!(len(), 1);
        assert_eq!(button_row(GROUP_FIRST).unwrap().title, "Architecture.pdf");
        search_clear();
        VIEW.set(View::Home);
    }

    #[test]
    fn system_shortcuts_appear_on_bar_and_in_bilingual_search() {
        let mut data = Settings::default();
        data.bar = vec![
            Shortcut::System(collection::SystemShortcut::ThisPc),
            Shortcut::System(collection::SystemShortcut::RecycleBin),
        ];
        VIEW.set(View::Home);
        DATA.replace(data);
        rebuild();
        let pc = button_row(FIRST).unwrap();
        let bin = button_row(FIRST + 1).unwrap();
        assert!(pc.symbol == art::Symbol::System(collection::SystemShortcut::ThisPc));
        assert!(bin.symbol == art::Symbol::System(collection::SystemShortcut::RecycleBin));
        assert_eq!(pc.accent, SYSTEM_HUE);
        assert!(pc.count.is_none());

        SEARCH_QUERY.replace("recycle".into());
        VIEW.set(View::Search);
        rebuild();
        assert_eq!(len(), 1);
        let found = button_row(GROUP_FIRST).unwrap();
        assert!(found.action == Action::Open(Shortcut::System(collection::SystemShortcut::RecycleBin)));
        assert!(found.pinned_badge);
        search_clear();
        VIEW.set(View::Home);
    }
}
