import React, { useCallback, useEffect, useMemo, useState } from "react";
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

// 5-page information architecture (see .agents/notes/ui-redesign.md).
const pages = {
  collection: {
    title: ["概览与收纳", "Overview & Collection"],
    description: ["查看已收纳内容、执行一键整理并按分类浏览条目。", "Review collected items, organize your desktop, and browse by category."],
  },
  bar: {
    title: ["快捷栏与分组", "Shortcut Bar & Folders"],
    description: ["拖拽调整主栏入口顺序，管理自定义收纳文件夹与本地直达路径。", "Drag to reorder main bar entries, and manage custom folders and local paths."],
  },
  rules: {
    title: ["整理规则", "Sorting Rules"],
    description: ["自定义规则按从上到下优先匹配，手动指定的分类始终优先。", "Custom rules match top to bottom. Manually assigned categories always win."],
  },
  appearance: {
    title: ["外观与停靠", "Appearance & Dock"],
    description: ["配置停靠边缘、玻璃材质与展开面板的视觉参数。", "Configure dock edge, glass surface presets, and expanded layout spacing."],
  },
  general: {
    title: ["通用", "General"],
    description: ["设置界面语言与 Windows 开机后台自启动。", "Choose display language and background startup behavior."],
  },
};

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

function Collection({ state, run }) {
  const t = useText();
  const [selectedKey, setSelectedKey] = useState(null);
  const [filter, setFilter] = useState("");
  const items = state.items ?? [];
  const totalItems = items.length;
  const activeGroups = state.groups.filter(g => g.count > 0).length;

  const selectedGroup = useMemo(
    () => state.groups.find(g => JSON.stringify(g.key) === selectedKey) ?? null,
    [state.groups, selectedKey]
  );

  const visibleItems = useMemo(() => {
    if (!selectedGroup) return [];
    const keyStr = JSON.stringify(selectedGroup.key);
    const q = filter.trim().toLowerCase();
    return items.filter(it =>
      JSON.stringify(it.group) === keyStr && (!q || it.name.toLowerCase().includes(q))
    );
  }, [items, selectedGroup, filter]);

  const groupOptions = useMemo(
    () => state.groups.map(g => [JSON.stringify(g.key), g.name]),
    [state.groups]
  );

  return (
    <>
      <section className="hero-card">
        <div className="hero-stats">
          <div className="stat">
            <span className="stat-value">{totalItems}</span>
            <span className="stat-label">{t("已收纳条目", "Collected items")}</span>
          </div>
          <div className="stat-divider" aria-hidden="true" />
          <div className="stat">
            <span className="stat-value">{activeGroups}</span>
            <span className="stat-label">{t("活跃分类", "Active groups")}</span>
          </div>
        </div>
        <div className="actions wrap">
          <button className="primary" onClick={() => run({ type: "organize" })}>
            {t("立即整理桌面", "Organize desktop")}
          </button>
          <button onClick={() => run({ type: "restoreDesktop" })}>
            {t("恢复桌面图标", "Restore desktop icons")}
          </button>
        </div>
      </section>

      <section className="sheet">
        <label className="setting-row switch-row">
          <div>
            <span>{t("自动整理新收藏", "Sort new items automatically")}</span>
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
        <p className="desktop-hint">
          {t("整理仅收纳索引并收起桌面图标（含回收站），文件始终保留在原磁盘路径，不会移动或删除。", "Organizing indexes desktop shortcuts and hides desktop icons (including Recycle Bin). Original files stay untouched on disk.")}
        </p>
      </section>

      <div className="section-title">
        <h2>{t("分类与文件夹", "Categories & folders")}</h2>
        <button onClick={() => run({ type: "showGroup", group: { builtin: "other" } })}>
          {t("在岛上查看「其他」", "Open Other on island")}
        </button>
      </div>

      <div className="groups">
        {state.groups.map(({ key, name, count }) => {
          const id = JSON.stringify(key);
          const active = selectedKey === id;
          return (
            <button
              key={id}
              className="group"
              data-hue={groupHue(key)}
              data-empty={count === 0 ? "true" : undefined}
              aria-pressed={active}
              onClick={() => {
                setSelectedKey(active ? null : id);
                setFilter("");
              }}
            >
              <span className="group-icon"><Icon name={groupIconName(key)} /></span>
              <span className="group-name">{name}</span>
              <small>{count}</small>
            </button>
          );
        })}
      </div>

      {selectedGroup && (
        <section className="sheet browser-card" aria-label={selectedGroup.name}>
          <div className="browser-head">
            <div className="browser-title" data-hue={groupHue(selectedGroup.key)}>
              <Icon name={groupIconName(selectedGroup.key)} />
              <strong>{selectedGroup.name}</strong>
              <span className="pill-count">{selectedGroup.count}</span>
            </div>
            <div className="actions">
              <div className="search-field">
                <Icon name="search" />
                <input
                  value={filter}
                  onChange={e => setFilter(e.target.value)}
                  placeholder={t("筛选本组条目…", "Filter items…")}
                  aria-label={t("筛选本组条目", "Filter group items")}
                />
              </div>
              <ToolButton
                icon="external"
                label={t("在灵动岛打开此分类", "Open this group on the island")}
                onClick={() => run({ type: "showGroup", group: selectedGroup.key })}
              />
            </div>
          </div>

          {visibleItems.length ? (
            <div className="browser-list">
              {visibleItems.map(item => (
                <div className="browser-row" key={item.path}>
                  <Icon name={item.directory ? "directory" : "file"} />
                  <div className="browser-item-info">
                    <span className="browser-item-name">{item.name}</span>
                    <small className="browser-item-path" title={item.path}>{item.path}</small>
                  </div>
                  <div className="actions">
                    <Choice
                      id={`move-${item.path}`}
                      label={t("移至分类", "Move to group")}
                      value={JSON.stringify(item.group)}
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
              ))}
            </div>
          ) : (
            <p className="browser-empty">
              {filter.trim()
                ? t("没有匹配的条目。", "No matching items.")
                : t("该分类目前为空，可将桌面文件直接拖入灵动岛。", "This category is empty. Drag files onto the island to collect them.")}
            </p>
          )}
        </section>
      )}
    </>
  );
}

function General({ state, run }) {
  const t = useText();
  return (
    <>
      <div className="section-title"><h2>{t("界面语言", "Display language")}</h2></div>
      <div className="sheet" role="radiogroup" aria-label={t("界面语言", "Language")}>
        {[
          ["system", t("跟随系统", "Follow system")],
          ["zh-CN", "简体中文"],
          ["en", "English"],
        ].map(([value, name]) => (
          <label className="setting-row language-row" key={value}>
            <input
              type="radio"
              name="language"
              value={value}
              checked={state.language === value}
              onChange={() => run({ type: "language", language: value })}
            />
            <span>{name}</span>
            {value === "system" && <small>{state.systemLanguage}</small>}
          </label>
        ))}
      </div>

      <div className="section-title"><h2>{t("开机启动", "Startup")}</h2></div>
      <section className="sheet">
        <label className="setting-row switch-row">
          <div>
            <span>{t("登录 Windows 后自动启动", "Start automatically when you sign in")}</span>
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
          <div className="brand" data-tauri-drag-region>
            <img src={logo} alt="" draggable="false" />
            <strong>GuiyuX</strong>
          </div>
          <nav aria-label={t("设置页面", "Settings pages")}>
            {Object.entries(pages).map(([id, { title }]) => (
              <button
                key={id}
                aria-current={page === id ? "page" : undefined}
                onClick={() => navigate(id)}
              >
                <Icon name={id} />
                <span>{t(...title)}</span>
              </button>
            ))}
          </nav>
        </aside>
        <main>
          <header className="page-heading" data-tauri-drag-region>
            <div className="heading-copy">
              <h1>{t(...pages[page].title)}</h1>
              <p>{t(...pages[page].description)}</p>
            </div>
            <WindowControls windowHandle={windowHandle} failed={failed} />
          </header>
          <div className="page-content" key={page}>
            <div className="content-column">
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
