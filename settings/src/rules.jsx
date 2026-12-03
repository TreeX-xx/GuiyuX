import React, { useRef, useState } from "react";
import { Choice, Icon, ToolButton, useText } from "./components";

const emptyRule = { kind: "extension", pattern: "", category: "documents" };

const builtinSummary = [
  { key: "documents", zh: "文档", en: "Documents", examples: ".pdf .docx .xlsx .pptx .md .txt .csv" },
  { key: "images", zh: "图片", en: "Images", examples: ".png .jpg .webp .svg .gif .psd" },
  { key: "media", zh: "影音", en: "Media", examples: ".mp4 .mkv .mp3 .wav .flac .mov" },
  { key: "archives", zh: "压缩包", en: "Archives", examples: ".zip .7z .rar .tar .gz" },
  { key: "folders", zh: "文件夹", en: "Folders", examples: "本地目录 / Directories" },
  { key: "developer", zh: "开发工具", en: "Developer", examples: "IDE、终端、Git、代码编辑器" },
  { key: "office", zh: "办公协同", en: "Office", examples: "Office、即时通讯、会议与笔记" },
  { key: "design", zh: "设计创作", en: "Design", examples: "Figma、Photoshop、Blender、CAD" },
  { key: "assistant", zh: "AI 与助手", en: "Assistant", examples: "AI 客户端与知识工具" },
  { key: "utilities", zh: "实用工具", en: "Utilities", examples: "系统工具、下载器、截图与效率插件" },
];

export default function Rules({ state, run }) {
  const t = useText();
  const [index, setIndex] = useState(state.rules.length ? 0 : null);
  const [draft, setDraft] = useState(state.rules[0] ?? emptyRule);
  const [changes, setChanges] = useState([]);
  const [showBuiltins, setShowBuiltins] = useState(false);
  const preview = useRef(null);
  const pattern = useRef(null);

  const kinds = [
    ["extension", t("扩展名", "Extension")],
    ["name", t("完整文件名", "File name")],
    ["application", t("应用标识", "Application ID")],
  ];
  const kindTitle = Object.fromEntries(kinds);
  const categories = state.groups.filter(g => g.key.builtin).map(g => [g.key.builtin, g.name]);
  const categoryTitle = Object.fromEntries(categories);

  function select(i, rules = state.rules) {
    setIndex(i);
    setDraft(i == null ? emptyRule : rules[i]);
  }
  function change(part) {
    setDraft(previous => ({ ...previous, ...part }));
  }
  async function move(i, down) {
    const r = await run({ type: "moveRule", index: i, down });
    if (r) setIndex(r.index);
  }
  async function remove(i) {
    const r = await run({ type: "deleteRule", index: i }, t("已删除规则", "Rule deleted"));
    if (r) {
      const next = r.state.rules.length ? Math.min(i, r.state.rules.length - 1) : null;
      select(next, r.state.rules);
    }
  }
  async function save(organize) {
    const r = await run(
      { type: "saveRule", index, rule: draft, organize },
      t("规则已保存", "Rule saved")
    );
    if (r) select(r.index, r.state.rules);
  }
  async function showPreview() {
    const r = await run({ type: "previewRule", index, rule: draft });
    if (r && preview.current) {
      setChanges(r.changes);
      preview.current.showModal();
    }
  }

  return (
    <>
      <section className="section-block first-block">
        <div className="section-head">
          <div className="section-heading">
            <h2>{t("自定义规则优先顺序", "Custom rule priority")}</h2>
            <span className="heading-meta">{state.rules.length}</span>
          </div>
          <button
            type="button"
            className="ghost-btn"
            onClick={() => {
              select(null);
              pattern.current?.focus();
            }}
          >
            <Icon name="plus" />
            <span>{t("新建规则", "New rule")}</span>
          </button>
        </div>

        {state.rules.length ? (
          <div className="editorial-list">
            {state.rules.map((rule, i) => (
              <div
                key={`${rule.kind}-${rule.pattern}-${i}`}
                className={"editorial-row rule-row" + (i === index ? " is-selected" : "")}
                data-hue={rule.category}
                onClick={() => select(i)}
              >
                <span className="rule-position">{String(i + 1).padStart(2, "0")}</span>
                <span className="tag-muted">{kindTitle[rule.kind]}</span>
                <code className="rule-pattern">{rule.pattern}</code>
                <span className="rule-target">
                  <Icon name={rule.category} />
                  <span>{categoryTitle[rule.category]}</span>
                </span>
                <div className="actions" onClick={e => e.stopPropagation()}>
                  <ToolButton
                    icon="up"
                    label={t("上移", "Move up")}
                    disabled={i === 0}
                    onClick={() => move(i, false)}
                  />
                  <ToolButton
                    icon="lower"
                    label={t("下移", "Move down")}
                    disabled={i >= state.rules.length - 1}
                    onClick={() => move(i, true)}
                  />
                  <ToolButton
                    icon="remove"
                    className="subtle-danger"
                    label={t("删除规则", "Delete rule")}
                    onClick={() => remove(i)}
                  />
                </div>
              </div>
            ))}
          </div>
        ) : (
          <p className="empty-inline">
            {t("尚未添加自定义规则，目前全部按内置分类规则自动归档。", "No custom rules yet. Built-in classification rules handle everything automatically.")}
          </p>
        )}
      </section>

      <section className="section-block">
        <div className="section-head">
          <div className="section-heading">
            <h2>{index == null ? t("新建规则", "New rule") : t(`编辑第 ${index + 1} 条规则`, `Edit rule #${index + 1}`)}</h2>
          </div>
          {index != null && (
            <button type="button" className="ghost-btn" onClick={() => select(null)}>
              {t("切换到新建", "Switch to new")}
            </button>
          )}
        </div>

        <form
          className="rule-form"
          onSubmit={e => {
            e.preventDefault();
            if (draft.pattern.trim()) save(false);
          }}
        >
          <div className="rule-fields">
            <div className="field">
              <label htmlFor="kind">{t("匹配方式", "Match by")}</label>
              <Choice
                id="kind"
                label={t("匹配方式", "Match by")}
                value={draft.kind}
                options={kinds}
                onChange={kind => change({ kind })}
              />
            </div>
            <div className="field">
              <label htmlFor="pattern">{t("匹配值", "Match value")}</label>
              <input
                id="pattern"
                ref={pattern}
                value={draft.pattern}
                onChange={e => change({ pattern: e.target.value })}
                placeholder={{ extension: ".drawio", name: "README.md", application: "Code.exe" }[draft.kind]}
              />
            </div>
            <div className="field">
              <label htmlFor="target">{t("目标分类", "Target category")}</label>
              <Choice
                id="target"
                label={t("目标分类", "Target category")}
                value={draft.category}
                options={categories}
                onChange={category => change({ category })}
              />
            </div>
          </div>
          <div className="actions wrap rule-actions">
            <button type="button" disabled={!draft.pattern.trim()} onClick={showPreview}>
              {t("预览桌面变化", "Preview changes")}
            </button>
            <button disabled={!draft.pattern.trim()}>
              {t("保存规则", "Save rule")}
            </button>
            <button
              className="primary"
              type="button"
              disabled={!draft.pattern.trim()}
              onClick={() => save(true)}
            >
              {t("保存并立即整理", "Save & organize")}
            </button>
          </div>
        </form>
      </section>

      <section className="section-block">
        <div className="section-head">
          <div className="section-heading">
            <h2>{t("内置分类规则参考", "Built-in rules reference")}</h2>
          </div>
          <button
            type="button"
            className="ghost-btn"
            aria-expanded={showBuiltins}
            onClick={() => setShowBuiltins(v => !v)}
          >
            <span>{showBuiltins ? t("收起", "Hide") : t("展开参考", "Show reference")}</span>
            <Icon name={showBuiltins ? "up" : "down"} />
          </button>
        </div>
        {showBuiltins && (
          <div className="builtin-grid">
            {builtinSummary.map(row => (
              <div className="builtin-row" key={row.key} data-hue={row.key}>
                <span className="builtin-name">
                  <Icon name={row.key} />
                  <span>{t(row.zh, row.en)}</span>
                </span>
                <small>{row.examples}</small>
              </div>
            ))}
          </div>
        )}
      </section>

      <dialog ref={preview} aria-labelledby="preview-title">
        <h2 id="preview-title">{t("预览变化", "Preview changes")}</h2>
        <p>{t("「保存并立即整理」会按以下结果归类并收起桌面图标。", "Save & organize applies these classifications and hides desktop icons.")}</p>
        {changes.length ? (
          <ul className="changes">
            {changes.map(row => (
              <li key={row.path}>
                <span>{row.path}</span>
                <small>{row.from} → {row.to}</small>
              </li>
            ))}
          </ul>
        ) : (
          <p>{t("没有待收纳或调整的项目。", "No new items or category changes.")}</p>
        )}
        <form method="dialog" className="actions dialog-actions">
          <button autoFocus>{t("返回编辑", "Back to editing")}</button>
        </form>
      </dialog>
    </>
  );
}
