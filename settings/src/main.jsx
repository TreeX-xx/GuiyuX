import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import logo from "../../assets/guiyuX.ico";
import { Choice, Icon, LanguageContext, ToolButton, groupHue, groupIconName, useText } from "./components";
import { finishRequests, request } from "./bridge";
import Appearance from "./appearance";
import Shortcuts from "./shortcuts";
import Rules from "./rules";
import "./styles.css";

// 5-page information architecture grouped in an obsidian-editorial sidebar.
const pages = {
  collection: {
    title: ["概览与收纳", "Overview & Collection"],
    description: ["查看收藏分布、一键整理桌面并按分类检索条目", "Track collection distribution, organize your desktop, and browse items"],
  },
  rules: {
    title: ["整理规则", "Sorting Rules"],
    description: ["按从上到下优先匹配规则，手动指定的分类始终优先", "Rules match top to bottom; manually assigned categories always win"],
  },
  bar: {
    title: ["快捷栏与分组", "Shortcut Bar & Folders"],
    description: ["拖拽排列主栏入口顺序，管理自建文件夹与本地直达路径", "Drag to reorder main bar shortcuts and manage custom folders or local paths"],
  },
  appearance: {
    title: ["外观与停靠", "Appearance & Dock"],
    description: ["调整屏幕停靠边缘、玻璃材质与展开面板视觉参数", "Configure screen dock edge, glass presets, and expanded panel spacing"],
  },
  general: {
    title: ["通用", "General"],
    description: ["设置界面显示语言与 Windows 开机后台自启动", "Choose display language and background startup behavior"],
  },
};

const navGroups = [
  {
    label: ["收纳与整理", "Collection & Sorting"],
    items: ["collection", "rules"],
  },
  {
    label: ["工作台与视觉", "Island & Appearance"],
    items: ["bar", "appearance"],
  },
  {
    label: ["应用设置", "Application"],
    items: ["general"],
  },
];

function WindowControls({ windowHandle, failed }) {
  const t = useText();
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    let active = true;
    function refresh() {
      if (active) {
        windowHandle.isMaximized().then(v => { if (active) setMaximized(v); }).catch(failed);
      }
    }
    const subscription = windowHandle.onResized(refresh);
    subscription.then(refresh, failed);
    return () => { active = false; subscription.then(stop => stop(), () => {}); };
  }, [windowHandle, failed]);

  return (
    <div className="window-controls" role="group" aria-label={t("窗口操作", "Window controls")}>
      <ToolButton icon="minimize" label={t("最小化", "Minimize")} onClick={() => windowHandle.minimize().catch(failed)} />
      <ToolButton
        icon={maximized ? "restore" : "maximize"}
        label={maximized ? t("还原", "Restore") : t("最大化", "Maximize")}
        onClick={() => windowHandle.toggleMaximize().catch(failed)}
      />
      <ToolButton icon="close" label={t("关闭", "Close")} onClick={() => windowHandle.close().catch(failed)} />
    </div>
  );
}

const PAGE_SIZE = 10;

function displayTitle(item) {
  if (item.directory) return item.name;
  return item.name.replace(/\.(lnk|url)$/i, "") || item.name;
}

function parentFolderName(path) {
  const parts = String(path).replace(/[\\/]+$/, "").split(/[\\/]/);
  return parts.length >= 2 ? parts[parts.length - 2] : path;
}

function pageButtons(current, total) {
  if (total <= 7) return Array.from({ length: total }, (_, i) => i);
  const pages = [0];
  const start = Math.max(1, current - 1);
  const end = Math.min(total - 2, current + 1);
  if (start > 1) pages.push("…");
  for (let i = start; i <= end; i++) pages.push(i);
  if (end < total - 2) pages.push("…");
  pages.push(total - 1);
  return pages;
}

function Collection({ state, run }) {
  const t = useText();
  const [selectedKey, setSelectedKey] = useState("all");
  const [showEmpty, setShowEmpty] = useState(false);
  const [pageIndex, setPageIndex] = useState(0);
  const [filter, setFilter] = useState("");
  const [iconMap, setIconMap] = useState({});
  const requestedPaths = useRef(new Set());

  function selectCategory(nextKey) {
    setSelectedKey(nextKey);
    setPageIndex(0);
  }

  const items = state.items ?? [];
  const totalItems = items.length;
  const nonEmptyGroups = useMemo(
    () => state.groups.filter(g => g.count > 0).sort((a, b) => b.count - a.count),
    [state.groups]
  );
  const emptyCount = state.groups.length - nonEmptyGroups.length;
  const activeGroups = nonEmptyGroups.length;
  const customFolders = state.groups.filter(g => g.key.folder != null).length;
  const pinnedOnBar = Math.min(state.bar.filter(r => r.pinned).length, state.barCapacity);

  const groupMap = useMemo(
    () => new Map(state.groups.map(g => [JSON.stringify(g.key), g])),
    [state.groups]
  );

  const selectedGroup = useMemo(
    () => (selectedKey === "all" ? null : groupMap.get(selectedKey) ?? null),
    [groupMap, selectedKey]
  );

  const pillGroups = useMemo(
    () => (showEmpty ? state.groups : nonEmptyGroups),
    [showEmpty, state.groups, nonEmptyGroups]
  );

  const visibleItems = useMemo(() => {
    const q = filter.trim().toLowerCase();
    return items.filter(it => {
      if (selectedGroup && JSON.stringify(it.group) !== JSON.stringify(selectedGroup.key)) {
        return false;
      }
      return !q || it.name.toLowerCase().includes(q) || it.path.toLowerCase().includes(q);
    });
  }, [items, selectedGroup, filter]);

  const totalPages = Math.max(1, Math.ceil(visibleItems.length / PAGE_SIZE));
  const safePage = Math.min(pageIndex, totalPages - 1);

  const displayedItems = useMemo(() => {
    const start = safePage * PAGE_SIZE;
    return visibleItems.slice(start, start + PAGE_SIZE);
  }, [visibleItems, safePage]);

  // Lazily fetch real Windows Shell icons for only the currently visible page.
  useEffect(() => {
    const missing = displayedItems
      .map(it => it.path)
      .filter(p => !requestedPaths.current.has(p));
    if (!missing.length) return;
    missing.forEach(p => requestedPaths.current.add(p));
    let cancelled = false;
    request({ type: "itemIcons", paths: missing })
      .then(res => {
        if (!cancelled && res?.icons && Object.keys(res.icons).length) {
          setIconMap(prev => ({ ...prev, ...res.icons }));
        }
      })
      .catch(() => {
        missing.forEach(p => requestedPaths.current.delete(p));
      });
    return () => { cancelled = true; };
  }, [displayedItems]);

  const groupOptions = useMemo(
    () => state.groups.map(g => [JSON.stringify(g.key), g.name]),
    [state.groups]
  );

  const legendSegments = useMemo(() => {
    if (!totalItems) return [];
    return nonEmptyGroups.slice(0, 6).map(g => ({
      ...g,
      id: JSON.stringify(g.key),
      pct: Math.max(1, Math.round((g.count / totalItems) * 100)),
    }));
  }, [nonEmptyGroups, totalItems]);

  return (
    <>
      {/* Top action strip */}
      <div className="toolbar-strip">
        <div className="actions wrap">
          <button className="primary" onClick={() => run({ type: "organize" })}>
            {t("立即整理桌面", "Organize desktop")}
          </button>
          <button onClick={() => run({ type: "restoreDesktop" })}>
            {t("恢复桌面图标", "Restore desktop icons")}
          </button>
        </div>
        <div className="strip-meta">
          <span>{t("快捷栏", "Main bar")} <strong>{pinnedOnBar}/{state.barCapacity}</strong></span>
          <span>{t("活跃分类", "Active groups")} <strong>{activeGroups}</strong></span>
        </div>
      </div>

      {/* Borderless editorial KPI metrics row */}
      <section className="metrics-row" aria-label={t("收纳概览指标", "Collection metrics")}>
        <div className="metric">
          <span className="metric-label">{t("已收纳合计", "Total collected")}</span>
          <div className="metric-value">
            <strong>{totalItems}</strong>
            <span className="metric-unit">{t("项", "items")}</span>
          </div>
        </div>
        <div className="metric">
          <span className="metric-label">{t("活跃分类", "Active groups")}</span>
          <div className="metric-value">
            <strong>{activeGroups}</strong>
            <span className="metric-unit">/ {state.groups.length}</span>
          </div>
        </div>
        <div className="metric">
          <span className="metric-label">{t("自定义分组", "Custom folders")}</span>
          <div className="metric-value">
            <strong>{customFolders}</strong>
          </div>
        </div>
        <div className="metric">
          <span className="metric-label">{t("快捷栏占位", "Main bar slots")}</span>
          <div className="metric-value">
            <strong>{pinnedOnBar}</strong>
            <span className="metric-unit">/ {state.barCapacity}</span>
          </div>
        </div>
        <div className="metric">
          <span className="metric-label">{t("自动整理", "Auto-sort")}</span>
          <div className="metric-value">
            <strong className={state.autoSort ? "is-live" : "is-off"}>
              {state.autoSort ? t("已开启", "On") : t("已关闭", "Off")}
            </strong>
          </div>
        </div>
      </section>

      {/* Stacked proportion bar + clickable legend */}
      <div className="distribution-block">
        <div className="distribution-bar" aria-hidden="true">
          {totalItems > 0 ? (
            nonEmptyGroups.map(g => (
              <span
                key={JSON.stringify(g.key)}
                className="distribution-seg"
                data-hue={groupHue(g.key)}
                style={{ flexGrow: g.count }}
                title={`${g.name}: ${g.count}`}
              />
            ))
          ) : (
            <span className="distribution-empty" />
          )}
        </div>
        {legendSegments.length > 0 && (
          <div className="distribution-legend">
            {legendSegments.map(seg => (
              <button
                key={seg.id}
                type="button"
                className="legend-item"
                data-hue={groupHue(seg.key)}
                aria-pressed={selectedKey === seg.id}
                onClick={() => selectCategory(selectedKey === seg.id ? "all" : seg.id)}
              >
                <i className="legend-swatch" aria-hidden="true" />
                <span className="legend-name">{seg.name}</span>
                <strong>{seg.pct}%</strong>
              </button>
            ))}
          </div>
        )}
      </div>

      {/* Fast category switcher + visual 2-column paginated item browser */}
      <section className="section-block" aria-label={t("收纳条目列表", "Collected items")}>
        <div className="section-head">
          <div className="section-heading" data-hue={selectedGroup ? groupHue(selectedGroup.key) : undefined}>
            {selectedGroup && (
              <span className="section-heading-icon">
                <Icon name={groupIconName(selectedGroup.key)} />
              </span>
            )}
            <h2>{selectedGroup ? selectedGroup.name : t("全部收藏", "All collected items")}</h2>
            <span className="heading-meta">{visibleItems.length} {t("项", "items")}</span>
          </div>
          <div className="actions">
            <div className="search-field">
              <Icon name="search" />
              <input
                value={filter}
                onChange={e => {
                  setFilter(e.target.value);
                  setPageIndex(0);
                }}
                placeholder={t("筛选文件名或路径…", "Filter by name or path…")}
                aria-label={t("筛选收纳条目", "Filter collected items")}
              />
            </div>
            {selectedGroup && (
              <button
                type="button"
                className="ghost-btn"
                onClick={() => run({ type: "showGroup", group: selectedGroup.key })}
              >
                <Icon name="external" />
                <span>{t("在岛上打开", "Open on island")}</span>
              </button>
            )}
          </div>
        </div>

        {/* Quick category pills right above the grid */}
        <div className="filter-pills quick-categories" role="group" aria-label={t("按分类快速切换", "Quick category switch")}>
          <button
            type="button"
            className="filter-pill"
            aria-pressed={selectedKey === "all"}
            onClick={() => selectCategory("all")}
          >
            <span>{t("全部", "All")}</span>
            <span className="pill-num">{totalItems}</span>
          </button>
          {pillGroups.map(({ key, name, count }) => {
            const id = JSON.stringify(key);
            const active = selectedKey === id;
            return (
              <button
                key={id}
                type="button"
                className="filter-pill"
                data-hue={groupHue(key)}
                data-empty={count === 0 ? "true" : undefined}
                aria-pressed={active}
                onClick={() => selectCategory(active ? "all" : id)}
              >
                <Icon name={groupIconName(key)} />
                <span>{name}</span>
                <span className="pill-num">{count}</span>
              </button>
            );
          })}
          {emptyCount > 0 && (
            <button
              type="button"
              className="filter-pill subtle-toggle"
              onClick={() => setShowEmpty(v => !v)}
            >
              <span>
                {showEmpty
                  ? t("隐藏空分类", "Hide empty")
                  : t(`+${emptyCount} 空分类`, `+${emptyCount} empty`)}
              </span>
            </button>
          )}
        </div>

        {visibleItems.length ? (
          <>
            <div className="collection-grid">
              {displayedItems.map(item => {
                const gKeyStr = JSON.stringify(item.group);
                const grp = groupMap.get(gKeyStr);
                const hue = groupHue(item.group);
                const nativeIcon = iconMap[item.path];
                return (
                  <div className="item-tile" key={item.path} data-hue={hue}>
                    <div className={"item-icon-box" + (nativeIcon ? " has-native" : "")}>
                      {nativeIcon ? (
                        <img className="item-native-icon" src={nativeIcon} alt="" draggable="false" />
                      ) : (
                        <Icon name={item.directory ? "directory" : groupIconName(item.group)} />
                      )}
                    </div>
                    <div className="item-meta">
                      <span className="item-name" title={item.path}>{displayTitle(item)}</span>
                      <div className="item-subline">
                        {!selectedGroup && grp && (
                          <button
                            type="button"
                            className="item-cat-tag"
                            title={t(`仅查看「${grp.name}」`, `Filter by ${grp.name}`)}
                            onClick={() => selectCategory(gKeyStr)}
                          >
                            <i aria-hidden="true" />
                            <span>{grp.name}</span>
                          </button>
                        )}
                        <small className="item-parent" title={item.path}>{parentFolderName(item.path)}</small>
                      </div>
                    </div>
                    <div className="item-actions">
                      <Choice
                        id={`move-${item.path}`}
                        label={t("移至分类", "Move to group")}
                        value={gKeyStr}
                        options={groupOptions}
                        onChange={next => run({ type: "moveItem", path: item.path, group: JSON.parse(next) }, t("已移动条目", "Item moved"))}
                      />
                      <ToolButton
                        icon="remove"
                        className="subtle-danger"
                        label={t("从收纳中移除", "Remove from collection")}
                        onClick={() => run({ type: "removeItem", path: item.path }, t("已从收纳移除", "Removed from collection"))}
                      />
                    </div>
                  </div>
                );
              })}
            </div>

            {totalPages > 1 && (
              <div className="pager" role="navigation" aria-label={t("分页导航", "Pagination")}>
                <span className="pager-info">
                  {t(
                    `第 ${safePage + 1} / ${totalPages} 页 · 共 ${visibleItems.length} 项`,
                    `Page ${safePage + 1} of ${totalPages} · ${visibleItems.length} items`
                  )}
                </span>
                <div className="pager-controls">
                  <button
                    type="button"
                    className="pager-btn"
                    disabled={safePage === 0}
                    aria-label={t("上一页", "Previous page")}
                    onClick={() => setPageIndex(Math.max(0, safePage - 1))}
                  >
                    <Icon name="left" />
                  </button>
                  {pageButtons(safePage, totalPages).map((entry, idx) =>
                    entry === "…" ? (
                      <span className="pager-ellipsis" key={`e-${idx}`}>…</span>
                    ) : (
                      <button
                        key={entry}
                        type="button"
                        className="pager-btn"
                        aria-current={entry === safePage ? "page" : undefined}
                        onClick={() => setPageIndex(entry)}
                      >
                        {entry + 1}
                      </button>
                    )
                  )}
                  <button
                    type="button"
                    className="pager-btn"
                    disabled={safePage + 1 >= totalPages}
                    aria-label={t("下一页", "Next page")}
                    onClick={() => setPageIndex(Math.min(totalPages - 1, safePage + 1))}
                  >
                    <Icon name="right" />
                  </button>
                </div>
              </div>
            )}
          </>
        ) : (
          <p className="empty-inline">
            {filter.trim()
              ? t("没有匹配的条目。", "No matching items.")
              : t("当前范围尚无收藏，可直接将桌面文件拖入灵动岛或点击上方「立即整理桌面」。", "No items here yet. Drag files onto the island or click Organize desktop above.")}
          </p>
        )}
      </section>

      {/* Auto-sort behavior */}
      <section className="section-block">
        <label className="setting-row switch-row">
          <div>
            <span className="row-label">{t("自动整理新收藏", "Sort new items automatically")}</span>
            <small className="row-hint">
              {t("拖入桌面文件或快捷方式时，自动匹配整理规则归入对应分类。", "Automatically classify newly dropped files and shortcuts using your sorting rules.")}
            </small>
          </div>
          <input
            type="checkbox"
            role="switch"
            checked={state.autoSort}
            onChange={e => run({ type: "autoSort", enabled: e.target.checked })}
          />
          <span className="switch" aria-hidden="true" />
        </label>
        <p className="footnote">
          {t("整理仅收纳索引并收起桌面图标（含回收站），文件始终保留在原磁盘路径，不会移动或删除。", "Organizing indexes desktop shortcuts and hides desktop icons (including Recycle Bin). Original files remain untouched on disk.")}
        </p>
      </section>
    </>
  );
}

function General({ state, run }) {
  const t = useText();
  return (
    <>
      <section className="section-block first-block">
        <div className="section-head">
          <div className="section-heading">
            <h2>{t("界面语言", "Display language")}</h2>
          </div>
        </div>
        <div className="editorial-list" role="radiogroup" aria-label={t("界面语言", "Language")}>
          {[
            ["system", t("跟随系统", "Follow system"), state.systemLanguage],
            ["zh-CN", "简体中文", "zh-CN"],
            ["en", "English", "en"],
          ].map(([value, name, meta]) => {
            const checked = state.language === value;
            return (
              <label className={"editorial-row language-row" + (checked ? " is-checked" : "")} key={value}>
                <input
                  type="radio"
                  name="language"
                  value={value}
                  checked={checked}
                  onChange={() => run({ type: "language", language: value })}
                />
                <span className="row-primary">{name}</span>
                <small className="lang-meta">{meta}</small>
                <span className="lang-check" aria-hidden="true">
                  {checked && <Icon name="check" />}
                </span>
              </label>
            );
          })}
        </div>
      </section>

      <section className="section-block">
        <div className="section-head">
          <div className="section-heading">
            <h2>{t("开机启动", "Startup")}</h2>
          </div>
        </div>
        <label className="setting-row switch-row">
          <div>
            <span className="row-label">{t("登录 Windows 后自动启动", "Start automatically when you sign in")}</span>
            <small className="row-hint">
              {t("仅在后台常驻灵动岛，不会自动弹出设置窗口；只对当前 Windows 用户生效。", "Launches the island quietly in the background without opening Settings. Current Windows user only.")}
            </small>
          </div>
          <input
            type="checkbox"
            role="switch"
            checked={state.autoStart}
            onChange={e => run({ type: "autoStart", enabled: e.target.checked })}
          />
          <span className="switch" aria-hidden="true" />
        </label>
      </section>
    </>
  );
}

function Settings() {
  const [windowHandle] = useState(getCurrentWindow);
  const [state, setState] = useState(null);
  const [page, setPage] = useState("collection");
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");
  const [attempt, setAttempt] = useState(0);
  const locale = state?.locale ?? (navigator.language.startsWith("zh") ? "zh-CN" : "en");
  const t = (zh, en) => (locale === "zh-CN" ? zh : en);
  const failed = useCallback(e => setError(String(e)), []);

  useEffect(() => {
    let active = true, unsubscribe;
    async function start() {
      const stop = await listen("core-change", async ({ payload }) => {
        try {
          const { state } = await request({ type: "snapshot" });
          if (!active) return;
          setState(state);
          if (payload.event === "organized" || payload.event === "desktopRestored") {
            setPage("collection");
            setStatus(payload.message);
          }
        } catch (e) { if (active) failed(e); }
      });
      if (!active) { stop(); return; }
      unsubscribe = stop;
      const result = await request({ type: "initial" });
      if (active) {
        setState(result.state);
        setStatus(result.notice || "");
      }
    }
    start().catch(e => { if (active) failed(e); });
    return () => { active = false; unsubscribe?.(); };
  }, [attempt, failed]);

  const ready = Boolean(state || error);
  useEffect(() => {
    if (!ready) return;
    const title = locale === "zh-CN" ? "GuiyuX 设置" : "GuiyuX Settings";
    document.documentElement.lang = locale;
    document.title = title;
    const frame = requestAnimationFrame(() => invoke("present", { title }).catch(failed));
    return () => cancelAnimationFrame(frame);
  }, [ready, locale, failed]);

  useEffect(() => {
    const close = windowHandle.onCloseRequested(finishRequests);
    close.catch(failed);
    function escape(event) {
      if (event.key === "Escape" && !event.defaultPrevented && !document.querySelector('[role="listbox"][data-state="open"],dialog[open]')) {
        windowHandle.close().catch(failed);
      }
    }
    window.addEventListener("keydown", escape);
    return () => {
      window.removeEventListener("keydown", escape);
      close.then(unlisten => unlisten()).catch(failed);
    };
  }, [windowHandle, failed]);

  async function run(action, notice = "") {
    try {
      setError("");
      const result = await request(action);
      if (result?.state) setState(result.state);
      setStatus(result?.message || notice);
      return result;
    } catch (e) { failed(e); return null; }
  }

  function navigate(id) {
    setPage(id);
    setError("");
    setStatus("");
  }

  return (
    <LanguageContext.Provider value={locale}>
      <div className="layout">
        <aside>
          <div className="sidebar-head" data-tauri-drag-region>
            <div className="brand">
              <img src={logo} alt="" draggable="false" />
              <span>GuiyuX</span>
            </div>
            <strong className="sidebar-title">{t("设置", "Settings")}</strong>
          </div>
          <nav aria-label={t("设置页面", "Settings pages")}>
            {navGroups.map(group => (
              <div className="nav-group" key={group.label[1]}>
                <div className="nav-group-label">{t(...group.label)}</div>
                {group.items.map(id => (
                  <button
                    key={id}
                    aria-current={page === id ? "page" : undefined}
                    onClick={() => navigate(id)}
                  >
                    <Icon name={id} />
                    <span>{t(...pages[id].title)}</span>
                  </button>
                ))}
              </div>
            ))}
          </nav>
          <div className="sidebar-foot">
            <button
              type="button"
              className="sidebar-foot-btn"
              onClick={() => run({ type: "showGroup", group: { builtin: "other" } })}
            >
              <Icon name="other" />
              <span>{t("在岛上查看「其他」", "Open Other on island")}</span>
              <Icon name="right" className="foot-chevron" />
            </button>
          </div>
        </aside>
        <main>
          <div className="window-bar" data-tauri-drag-region>
            <WindowControls windowHandle={windowHandle} failed={failed} />
          </div>
          <div className="page-content" key={page}>
            <div className="content-column">
              <header className="editorial-header">
                <h1>{t(...pages[page].title)}</h1>
                <div className="editorial-intro">
                  <p>{t(...pages[page].description)}</p>
                </div>
              </header>

              {state && page === "collection" && <Collection state={state} run={run} />}
              {state && page === "bar" && <Shortcuts state={state} run={run} failed={failed} />}
              {state && page === "rules" && <Rules state={state} run={run} />}
              {state && page === "appearance" && (
                <Appearance
                  state={state}
                  run={run}
                  failed={failed}
                  saved={appearance => setState(s => ({ ...s, appearance }))}
                />
              )}
              {state && page === "general" && <General state={state} run={run} />}

              <div role="status" className="notice">{status}</div>
              {error && <div role="alert" className="error">{error}</div>}
              {!state && error && (
                <button onClick={() => { setError(""); setAttempt(n => n + 1); }}>
                  {t("重试", "Retry")}
                </button>
              )}
            </div>
          </div>
        </main>
      </div>
    </LanguageContext.Provider>
  );
}

createRoot(document.getElementById("root")).render(<Settings />);
