import React, { useEffect, useRef, useState } from "react";
import * as Slider from "@radix-ui/react-slider";
import { Icon, ShortcutIcon, shortcutHue, useText } from "./components";
import { previewAppearance, commitAppearance } from "./bridge";
import capsule from "../../assets/dock-capsule.json";

const capsuleStyle = {
  "--cap-length": `${capsule.length}px`,
  "--cap-depth": `${capsule.depth}px`,
  "--cap-side-length": `${capsule.sideLength}px`,
  "--cap-side-depth": `${capsule.sideDepth}px`,
  "--cap-peek": `${capsule.peek}px`,
  "--cap-dot": `${capsule.dot}px`,
  "--cap-gap": `${capsule.gap}px`,
  "--cap-fill": capsule.fill.join(" "),
  "--cap-ink": capsule.ink.join(" "),
  "--cap-rim-alpha": capsule.rimAlpha / 255,
  "--cap-rim-width": capsule.rimWidth + "px",
};

const PRESETS = [
  {
    id: "frosted",
    zh: "默认磨砂",
    en: "Default Frosted",
    descZh: "克制半透玻璃，明暗壁纸都清晰",
    descEn: "Balanced frosted glass for any wallpaper",
    style: { frosted: true, transparency: 45, edgeMargin: 6, barPadding: 6, itemGap: 4, cornerRadius: 18 },
  },
  {
    id: "ink",
    zh: "极简深墨",
    en: "Minimal Ink",
    descZh: "低透明纯石墨底，最高对比度",
    descEn: "Solid graphite surface with highest legibility",
    style: { frosted: false, transparency: 12, edgeMargin: 8, barPadding: 8, itemGap: 4, cornerRadius: 14 },
  },
  {
    id: "crystal",
    zh: "晶透玻璃",
    en: "Crystal Glass",
    descZh: "高通透磨砂与轻盈悬浮圆角",
    descEn: "Airy high-transmission glass with soft corners",
    style: { frosted: true, transparency: 72, edgeMargin: 10, barPadding: 8, itemGap: 6, cornerRadius: 22 },
  },
];

const COLLAPSED_STYLES = [
  {
    id: "arc",
    zh: "边缘圆弧",
    en: "Edge Arc",
    descZh: "经典胶囊微露屏幕边缘",
    descEn: "Classic tucked capsule arc",
  },
  {
    id: "notch",
    zh: "磨砂拉手",
    en: "Frosted Notch",
    descZh: "贴边磨砂小舌与拉手横条",
    descEn: "Flush frosted tab with pull handle",
  },
  {
    id: "ghost",
    zh: "隐身热区",
    en: "Ghost Zone",
    descZh: "零视觉占位，触边即唤出",
    descEn: "Invisible edge trigger until hovered",
  },
];

const WALLPAPERS = [
  { id: "space", zh: "深空", en: "Space" },
  { id: "daylight", zh: "浅昼", en: "Daylight" },
  { id: "aurora", zh: "极光", en: "Aurora" },
];

function sameAppearance(a, b) {
  return Boolean(a && b)
    && a.frosted === b.frosted
    && a.transparency === b.transparency
    && a.edgeMargin === b.edgeMargin
    && a.barPadding === b.barPadding
    && a.itemGap === b.itemGap
    && a.cornerRadius === b.cornerRadius
    && (a.collapsed || "arc") === (b.collapsed || "arc");
}

function DockPreview({ state, style, expanded, dragging, wallpaper, onToggleExpanded, onWallpaper }) {
  const t = useText();
  const { edge, mode } = state.dock;
  const collapsed = style.collapsed || "arc";
  const pins = state.bar.filter(row => row.pinned).slice(0, state.barCapacity);
  const collapse = {
    top: "collapseTop",
    bottom: "collapseBottom",
    left: "collapseLeft",
    right: "collapseRight",
  }[edge];
  const margin = style.edgeMargin ?? (mode === "autoHide" ? 0 : 8);

  return (
    <div className="preview-stage" data-wallpaper={wallpaper}>
      <div className="stage-controls">
        <div className="wallpaper-swatches" role="group" aria-label={t("预览壁纸", "Preview wallpaper")}>
          {WALLPAPERS.map(w => (
            <button
              key={w.id}
              type="button"
              className="swatch-btn"
              data-swatch={w.id}
              aria-pressed={wallpaper === w.id}
              title={t(w.zh, w.en)}
              onClick={() => onWallpaper(w.id)}
            >
              <span className="swatch-dot" aria-hidden="true" />
              <span>{t(w.zh, w.en)}</span>
            </button>
          ))}
        </div>
        <div className="segmented compact" role="group" aria-label={t("预览状态", "Preview state")}>
          <button type="button" aria-pressed={!expanded} onClick={() => onToggleExpanded(false)}>
            {t("收起形态", "Collapsed")}
          </button>
          <button type="button" aria-pressed={expanded} onClick={() => onToggleExpanded(true)}>
            {t("展开主栏", "Expanded")}
          </button>
        </div>
      </div>

      <div
        className="material-preview"
        aria-hidden="true"
        data-edge={edge}
        data-mode={mode}
        data-collapsed={collapsed}
        data-open={expanded}
        data-dragging={dragging || undefined}
        style={{
          ...capsuleStyle,
          "--opacity": 1 - style.transparency / 100,
          "--bar-length": 2 * style.barPadding + 60 + (64 + style.itemGap) * (pins.length + 1),
          "--bar-depth": 64 + margin + 12,
          "--bar-padding": style.barPadding + "em",
          "--item-gap": style.itemGap + "em",
          "--corner-radius": style.cornerRadius + "em",
          "--edge-margin": margin + "em",
        }}
      >
        <div className={"sample-island" + (style.frosted ? " frosted" : "")}>
          <i /><i /><i />
          <span className="sample-handle" />
          <span className="sample-ghost-zone">
            <span className="sample-ghost-band" />
            <span className="sample-ghost-tag">
              {mode === "autoHide"
                ? t("隐身热区 · 触边唤出", "Ghost zone · hover edge")
                : t("隐身热区 · 悬停显露", "Ghost zone · hover to reveal")}
            </span>
          </span>
          <div className="sample-shortcuts">
            {pins.map(row => (
              <span className="sample-shortcut" key={JSON.stringify(row.key)} data-hue={shortcutHue(row)}>
                <span className="sample-emblem"><ShortcutIcon row={row} /></span>
                <span className="sample-label">
                  {row.key.item && !row.directory
                    ? row.title.replace(/\.(lnk|url)$/i, "")
                    : row.title}
                </span>
              </span>
            ))}
            <span className="sample-shortcut">
              <span className="sample-emblem"><Icon name="more" /></span>
              <span className="sample-label">{t("更多", "More")}</span>
            </span>
            <span className="sample-control"><Icon name="general" /></span>
            <span className="sample-control"><Icon name={collapse} /></span>
          </div>
        </div>
      </div>
    </div>
  );
}

export default function Appearance({ state, run, saved, failed }) {
  const t = useText();
  const [style, setStyle] = useState(state.appearance);
  const [number, setNumber] = useState(String(style.transparency));
  const [showExpanded, setShowExpanded] = useState(true);
  const [wallpaper, setWallpaper] = useState("space");
  const [showAdvanced, setShowAdvanced] = useState(false);

  const latest = useRef(style);
  const dragging = useRef(null);
  const [isDragging, setIsDragging] = useState(false);
  const previousCommit = useRef(state.appearance);
  const submitted = useRef(state.appearance);
  const revision = useRef(0);
  const advancedRef = useRef(null);
  const vertical = state.dock.edge === "left" || state.dock.edge === "right";

  function display(next, normalize = true) {
    latest.current = next;
    setStyle(next);
    if (normalize) setNumber(String(next.transparency));
  }
  useEffect(() => {
    if (!dragging.current && !revision.current) {
      previousCommit.current = state.appearance;
      submitted.current = state.appearance;
      display(state.appearance);
    }
  }, [state.appearance]);

  function startDrag(field) {
    dragging.current = field;
    setIsDragging(true);
    setShowExpanded(true);
  }
  function preview(field, value) {
    if (dragging.current !== field) return;
    const next = { ...latest.current, [field]: value };
    display(next);
    previewAppearance(next, failed);
  }
  async function commit(next, normalize = true) {
    dragging.current = null;
    setIsDragging(false);
    display(next, normalize);
    if (sameAppearance(next, revision.current ? submitted.current : previousCommit.current)) return;
    submitted.current = next;
    const token = ++revision.current;
    try {
      await commitAppearance(next);
      previousCommit.current = next;
      if (token === revision.current) saved(next);
    } catch (e) {
      if (token === revision.current) {
        submitted.current = previousCommit.current;
        display(previousCommit.current);
      }
      failed(e);
    } finally {
      if (token === revision.current) revision.current = 0;
    }
  }
  function finishNumber() {
    if (!number.trim()) {
      setNumber(String(latest.current.transparency));
      return;
    }
    const percent = Math.max(0, Math.min(100, Math.round(Number(number))));
    if (Number.isFinite(percent) && percent !== latest.current.transparency) {
      setShowExpanded(true);
      void commit({ ...latest.current, transparency: percent });
    } else {
      setNumber(String(latest.current.transparency));
    }
  }
  function editNumber(event) {
    const raw = event.target.value;
    if (!/^\d{0,3}$/.test(raw)) return;
    setNumber(raw);
    const percent = Number(raw);
    if (raw && percent <= 100 && percent !== latest.current.transparency) {
      setShowExpanded(true);
      void commit({ ...latest.current, transparency: percent }, false);
    }
  }
  function endPointer(field) {
    if (dragging.current !== field) return;
    dragging.current = null;
    setIsDragging(false);
    if (!sameAppearance(latest.current, previousCommit.current)) {
      void commit(latest.current);
    }
  }

  function isPresetActive(preset) {
    const s = preset.style;
    return (
      style.frosted === s.frosted &&
      style.transparency === s.transparency &&
      style.cornerRadius === s.cornerRadius
    );
  }

  return (
    <div className="appearance-page" data-orientation={vertical ? "vertical" : "horizontal"}>
      <div className="appearance-stage">
        <DockPreview
          state={state}
          style={style}
          expanded={showExpanded}
          dragging={isDragging}
          wallpaper={wallpaper}
          onToggleExpanded={setShowExpanded}
          onWallpaper={setWallpaper}
        />
      </div>

      <div className="appearance-controls">
      <section className="section-block first-block">
        <div className="section-head">
          <div className="section-heading">
            <h2>{t("停靠与唤出", "Dock & trigger")}</h2>
          </div>
        </div>
        <div className="editorial-list">
          <div className="setting-row dock-picker-row">
            <div>
              <span className="row-label">{t("停靠边缘", "Dock edge")}</span>
              <small className="row-hint">{t("选择灵动岛吸附在屏幕工作区的哪一侧。", "Choose which screen edge the island docks to.")}</small>
            </div>
            <div className="edge-picker" role="group" aria-label={t("停靠边缘", "Dock edge")}>
              {[
                ["top", t("顶", "T"), t("顶部", "Top")],
                ["left", t("左", "L"), t("左侧", "Left")],
                ["right", t("右", "R"), t("右侧", "Right")],
                ["bottom", t("底", "B"), t("底部", "Bottom")],
              ].map(([edge, shortLabel, fullLabel]) => (
                <button
                  key={edge}
                  type="button"
                  className={`edge-btn edge-${edge}`}
                  aria-pressed={state.dock.edge === edge}
                  title={fullLabel}
                  aria-label={fullLabel}
                  onClick={() => run({ type: "dockEdge", edge })}
                >
                  {shortLabel}
                </button>
              ))}
              <span className="edge-screen" aria-hidden="true" />
            </div>
          </div>

          <div className="setting-row">
            <div>
              <span className="row-label">{t("显示方式", "Display mode")}</span>
              <small className="row-hint">
                {(() => {
                  const collapsed = style.collapsed || "arc";
                  if (state.dock.mode === "autoHide") {
                    if (collapsed === "notch") {
                      return t("鼠标移至边缘拉手即可展开，移开自动收起。", "Hover the edge handle to open, move away to tuck back.");
                    }
                    if (collapsed === "ghost") {
                      return t("鼠标触碰边缘隐身热区即可展开，平时完全零占位。", "Touch the invisible edge hot zone to open with zero clutter.");
                    }
                    return t("鼠标移至边缘圆弧即可展开，移开自动收起。", "Hover the edge arc to open, move away to tuck back.");
                  }
                  if (collapsed === "notch") {
                    return t("屏幕边缘常驻磨砂拉手，点击后展开快捷栏。", "Keep a frosted pull-tab docked at the edge and click to open.");
                  }
                  if (collapsed === "ghost") {
                    return t("平时完全隐身，悬停边缘显露微光提示，点击展开。", "Stay invisible until hovered at the edge, then click to open.");
                  }
                  return t("桌面始终保留胶囊，点击后展开快捷栏。", "Keep a slim capsule visible and click to open.");
                })()}
              </small>
            </div>
            <div className="segmented" role="group" aria-label={t("显示方式", "Display mode")}>
              <button
                type="button"
                aria-pressed={state.dock.mode === "autoHide"}
                onClick={() => {
                  setShowExpanded(false);
                  run({ type: "dockMode", mode: "autoHide" });
                }}
              >
                {t("自动隐藏", "Auto-hide")}
              </button>
              <button
                type="button"
                aria-pressed={state.dock.mode === "alwaysVisible"}
                onClick={() => {
                  setShowExpanded(false);
                  run({ type: "dockMode", mode: "alwaysVisible" });
                }}
              >
                {t("常驻显示", "Always visible")}
              </button>
            </div>
          </div>

          <div className="collapsed-setting">
            <div className="collapsed-setting-head">
              <span className="row-label">{t("收起样式", "Collapsed style")}</span>
              <small className="row-hint">
                {t("决定灵动岛贴边待机时的外观与触达方式。", "Choose how the island rests at the screen edge while collapsed.")}
              </small>
            </div>
            <div className="collapsed-grid" role="group" aria-label={t("收起样式", "Collapsed style")}>
              {COLLAPSED_STYLES.map(item => {
                const active = (style.collapsed || "arc") === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    className="preset-card collapsed-card"
                    aria-pressed={active}
                    onClick={() => {
                      setShowExpanded(false);
                      void commit({ ...latest.current, collapsed: item.id });
                    }}
                  >
                    <div className="collapsed-thumb" data-kind={item.id} aria-hidden="true">
                      <span className="collapsed-glyph" />
                    </div>
                    <div className="preset-head">
                      <strong>{t(item.zh, item.en)}</strong>
                      {active && <i className="live-dot" aria-hidden="true" />}
                    </div>
                    <small>{t(item.descZh, item.descEn)}</small>
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      </section>

      <section className="section-block">
        <div className="section-head">
          <div className="section-heading">
            <h2>{t("材质预设与透明度", "Surface presets & glass")}</h2>
          </div>
        </div>
        <div className="preset-grid">
          {PRESETS.map(p => {
            const active = isPresetActive(p);
            return (
              <button
                key={p.id}
                type="button"
                className="preset-card"
                aria-pressed={active}
                onClick={() => {
                  setShowExpanded(true);
                  void commit({ ...latest.current, ...p.style });
                }}
              >
                <div className="preset-head">
                  <strong>{t(p.zh, p.en)}</strong>
                  {active && <i className="live-dot" aria-hidden="true" />}
                </div>
                <small>{t(p.descZh, p.descEn)}</small>
              </button>
            );
          })}
        </div>

        <div className="editorial-list">
          <div className="setting-row">
            <span className="row-label">{t("背景材质", "Material")}</span>
            <div className="segmented" role="group" aria-label={t("背景材质", "Material")}>
              <button
                type="button"
                aria-pressed={style.frosted}
                onClick={() => {
                  setShowExpanded(true);
                  void commit({ ...latest.current, frosted: true });
                }}
              >
                {t("毛玻璃", "Frosted")}
              </button>
              <button
                type="button"
                aria-pressed={!style.frosted}
                onClick={() => {
                  setShowExpanded(true);
                  void commit({ ...latest.current, frosted: false });
                }}
              >
                {t("通透", "Clear")}
              </button>
            </div>
          </div>

          <div className="slider-setting">
            <div className="setting-row">
              <label htmlFor="percent" className="row-label">{t("背景透明度", "Transparency")}</label>
              <div className="percent">
                <input
                  id="percent"
                  type="text"
                  inputMode="numeric"
                  autoComplete="off"
                  maxLength={3}
                  value={number}
                  onFocus={e => e.target.select()}
                  onChange={editNumber}
                  onBlur={finishNumber}
                  onKeyDown={e => {
                    if (e.key === "Enter") {
                      finishNumber();
                      e.currentTarget.select();
                    }
                  }}
                />
                <span>%</span>
              </div>
            </div>
            <Slider.Root
              className="slider"
              min={0}
              max={100}
              step={1}
              value={[style.transparency]}
              onPointerDownCapture={() => startDrag("transparency")}
              onValueChange={([percent]) => preview("transparency", percent)}
              onValueCommit={([percent]) => {
                setShowExpanded(true);
                void commit({ ...latest.current, transparency: percent });
              }}
              onPointerCancel={() => endPointer("transparency")}
              onLostPointerCapture={() => endPointer("transparency")}
              onBlur={() => endPointer("transparency")}
            >
              <Slider.Track className="slider-track">
                <Slider.Range className="slider-range" />
              </Slider.Track>
              <Slider.Thumb
                className="slider-thumb"
                aria-label={t("背景透明度", "Transparency")}
                aria-valuetext={style.transparency + "%"}
              />
            </Slider.Root>
            <div className="scale"><span>0%</span><span>100%</span></div>
          </div>
        </div>
      </section>

      <section className="section-block" ref={advancedRef}>
        <div className="section-head">
          <div className="section-heading">
            <h2>{t("高级尺寸与圆角", "Advanced spacing & radius")}</h2>
          </div>
          <button
            type="button"
            className="ghost-btn"
            aria-expanded={showAdvanced}
            onClick={() => {
              const next = !showAdvanced;
              setShowAdvanced(next);
              if (next) {
                setShowExpanded(true);
                requestAnimationFrame(() => advancedRef.current?.scrollIntoView({ behavior: "smooth", block: "nearest" }));
              }
            }}
          >
            <span>{showAdvanced ? t("收起微调", "Hide") : t("展开微调", "Customize")}</span>
            <Icon name={showAdvanced ? "up" : "down"} />
          </button>
        </div>

        {showAdvanced && (
          <div className="editorial-list">
            {[
              ["edgeMargin", t("距屏幕工作区边缘", "Edge margin"), 48],
              ["barPadding", t("快捷栏两端留白", "Bar end padding"), 24],
              ["itemGap", t("快捷入口间距", "Shortcut spacing"), 24],
              ["cornerRadius", t("面板圆角", "Panel corner radius"), 32],
            ].map(([field, label, max]) => {
              const value = style[field] ?? (state.dock.mode === "autoHide" ? 0 : 8);
              return (
                <div className="slider-setting" key={field}>
                  <div className="setting-row">
                    <span id={field + "-label"} className="row-label">{label}</span>
                    <span className="mono-value">{value} px</span>
                  </div>
                  <Slider.Root
                    className="slider"
                    min={0}
                    max={max}
                    step={1}
                    value={[value]}
                    onPointerDownCapture={() => startDrag(field)}
                    onValueChange={([v]) => preview(field, v)}
                    onValueCommit={([v]) => {
                      setShowExpanded(true);
                      void commit({ ...latest.current, [field]: v });
                    }}
                    onPointerCancel={() => endPointer(field)}
                    onLostPointerCapture={() => endPointer(field)}
                    onBlur={() => endPointer(field)}
                  >
                    <Slider.Track className="slider-track">
                      <Slider.Range className="slider-range" />
                    </Slider.Track>
                    <Slider.Thumb
                      className="slider-thumb"
                      aria-labelledby={field + "-label"}
                      aria-valuetext={value + " px"}
                    />
                  </Slider.Root>
                </div>
              );
            })}
          </div>
        )}
      </section>
      </div>
    </div>
  );
}
