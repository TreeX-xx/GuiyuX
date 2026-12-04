import React, { useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Icon, ShortcutIcon, ToolButton, shortcutHue, useText } from "./components";

export default function Shortcuts({ state, run, failed }) {
  const t = useText();
  const [newFolder, setNewFolder] = useState("");
  const [editingFolder, setEditingFolder] = useState(null);
  const [deleteTarget, setDeleteTarget] = useState(null);
  const [dragIndex, setDragIndex] = useState(null);
  const [dropIndex, setDropIndex] = useState(null);
  const confirmDialog = useRef(null);

  const pinnedRows = state.bar.filter(r => r.pinned);
  const unpinnedRows = state.bar.filter(r => !r.pinned);
  const systemShortcuts = state.systemShortcuts ?? [];
  const pinnedSystemCount = systemShortcuts.filter(r => r.pinned).length;
  const customFolders = state.groups.filter(g => g.key.folder != null);
  const localPaths = state.bar.filter(r => r.key.item != null);
  const saved = t("快捷栏已保存", "Shortcuts saved");

  async function pick(directory, replace = null) {
    try {
      const path = await open({ directory, multiple: false });
      if (typeof path === "string") {
        await run({ type: "pinPath", path, replace }, saved);
      }
    } catch (e) {
      failed(e);
    }
  }

  async function handleCreateFolder(e) {
    e.preventDefault();
    const trimmed = newFolder.trim();
    if (!trimmed) return;
    const res = await run({ type: "createFolder", name: trimmed }, t("已新建文件夹", "Folder created"));
    if (res) setNewFolder("");
  }

  async function handleRenameFolder(e) {
    e.preventDefault();
    if (!editingFolder) return;
    const trimmed = editingFolder.name.trim();
    if (!trimmed) return;
    const res = await run(
      { type: "renameFolder", id: editingFolder.id, name: trimmed },
      t("已重命名文件夹", "Folder renamed")
    );
    if (res) setEditingFolder(null);
  }

  function askDeleteFolder(folder) {
    setDeleteTarget({ id: folder.key.folder, name: folder.name });
    confirmDialog.current?.showModal();
  }

  function handleDrop(targetIdx) {
    if (dragIndex == null || dragIndex === targetIdx) {
      setDragIndex(null);
      setDropIndex(null);
      return;
    }
    const dragged = pinnedRows[dragIndex];
    setDragIndex(null);
    setDropIndex(null);
    if (dragged) {
      void run({ type: "reorderShortcut", key: dragged.key, to: targetIdx }, saved);
    }
  }

  return (
    <>
      <section className="section-block first-block">
        <div className="section-head">
          <div className="section-heading">
            <h2>{t("主栏固定入口", "Pinned to main bar")}</h2>
            <span className="heading-meta">
              {Math.min(pinnedRows.length, state.barCapacity)} / {state.barCapacity}
            </span>
          </div>
          <small>{t("可拖拽排序，超出槽位将收入「更多」", "Drag to reorder; overflow appears in More")}</small>
        </div>

        <div className="editorial-list" aria-label={t("主栏固定入口", "Pinned shortcuts")}>
          {pinnedRows.length ? (
            pinnedRows.map((row, idx) => {
              const overflow = idx >= state.barCapacity;
              const keyStr = JSON.stringify(row.key);
              return (
                <div
                  key={keyStr}
                  className={
                    "editorial-row bar-row" +
                    (dragIndex === idx ? " is-dragging" : "") +
                    (dropIndex === idx && dragIndex !== idx ? " is-drop-target" : "")
                  }
                  data-hue={shortcutHue(row)}
                  draggable
                  onDragStart={e => {
                    setDragIndex(idx);
                    e.dataTransfer.effectAllowed = "move";
                    e.dataTransfer.setData("text/plain", String(idx));
                  }}
                  onDragOver={e => {
                    e.preventDefault();
                    e.dataTransfer.dropEffect = "move";
                    if (dropIndex !== idx) setDropIndex(idx);
                  }}
                  onDragLeave={() => {
                    if (dropIndex === idx) setDropIndex(null);
                  }}
                  onDrop={e => {
                    e.preventDefault();
                    handleDrop(idx);
                  }}
                  onDragEnd={() => {
                    setDragIndex(null);
                    setDropIndex(null);
                  }}
                >
                  <span className="drag-handle" aria-hidden="true"><Icon name="grip" /></span>
                  <span className="row-glyph tinted"><ShortcutIcon row={row} /></span>
                  <div className="row-copy">
                    <div className="row-title-line">
                      <span className="row-primary">{row.title}</span>
                      {overflow && (
                        <span className="tag-muted">{t("更多抽屉", "In More")}</span>
                      )}
                    </div>
                    {row.key.item && <small className="row-sub" title={row.key.item}>{row.key.item}</small>}
                    {row.key.system && row.detail && <small className="row-sub">{row.detail}</small>}
                  </div>
                  <div className="actions">
                    <ToolButton
                      icon="up"
                      label={t("上移", "Move up")}
                      disabled={idx === 0}
                      onClick={() => run({ type: "moveShortcut", key: row.key, down: false }, saved)}
                    />
                    <ToolButton
                      icon="lower"
                      label={t("下移", "Move down")}
                      disabled={idx + 1 >= pinnedRows.length}
                      onClick={() => run({ type: "moveShortcut", key: row.key, down: true }, saved)}
                    />
                    <ToolButton
                      icon="unpin"
                      label={t("取消固定", "Unpin")}
                      onClick={() => run({ type: "pin", key: row.key, pinned: false }, saved)}
                    />
                  </div>
                </div>
              );
            })
          ) : (
            <p className="empty-inline">{t("主栏暂无固定入口，可从下方选择固定。", "No pinned shortcuts yet. Pin any group below.")}</p>
          )}
        </div>
      </section>

      {unpinnedRows.length > 0 && (
        <section className="section-block">
          <div className="section-head">
            <div className="section-heading">
              <h2>{t("未固定分类", "Available in More")}</h2>
              <span className="heading-meta">{unpinnedRows.length}</span>
            </div>
            <small>{t("点击固定到主栏", "Click to pin to main bar")}</small>
          </div>
          <div className="filter-pills">
            {unpinnedRows.map(row => (
              <button
                key={JSON.stringify(row.key)}
                type="button"
                className="filter-pill pin-chip"
                data-hue={shortcutHue(row)}
                onClick={() => run({ type: "pin", key: row.key, pinned: true }, saved)}
              >
                <ShortcutIcon row={row} />
                <span>{row.title}</span>
                <Icon name="plus" className="chip-plus" />
              </button>
            ))}
          </div>
        </section>
      )}

      {systemShortcuts.length > 0 && (
        <section className="section-block">
          <div className="section-head">
            <div className="section-heading">
              <h2>{t("系统快捷入口", "System shortcuts")}</h2>
              <span className="heading-meta">
                {pinnedSystemCount} / {systemShortcuts.length}
              </span>
            </div>
            <small>
              {t(
                "收起桌面图标后仍可一键打开此电脑、回收站等系统位置",
                "Open This PC, Recycle Bin, and other Windows locations even when desktop icons are hidden"
              )}
            </small>
          </div>
          <div className="filter-pills" role="group" aria-label={t("系统快捷入口", "System shortcuts")}>
            {systemShortcuts.map(row => (
              <button
                key={row.id}
                type="button"
                className="filter-pill pin-chip"
                data-hue="system"
                aria-pressed={row.pinned}
                title={row.detail}
                onClick={() => run({ type: "pin", key: row.key, pinned: !row.pinned }, saved)}
              >
                <ShortcutIcon row={row} />
                <span>{row.title}</span>
                <Icon name={row.pinned ? "check" : "plus"} className={row.pinned ? "chip-check" : "chip-plus"} />
              </button>
            ))}
          </div>
        </section>
      )}

      <section className="section-block">
        <div className="section-head">
          <div className="section-heading">
            <h2>{t("自定义收纳文件夹", "Collection folders")}</h2>
            <span className="heading-meta">{customFolders.length}</span>
          </div>
        </div>
        <form className="inline-create" onSubmit={handleCreateFolder}>
          <input
            className="grow"
            aria-label={t("新建文件夹名称", "New folder name")}
            placeholder={t("输入新文件夹名称…", "New folder name…")}
            value={newFolder}
            onChange={e => setNewFolder(e.target.value)}
          />
          <button className="primary" disabled={!newFolder.trim()}>
            <Icon name="plus" />
            <span>{t("新建文件夹", "Create folder")}</span>
          </button>
        </form>
        {customFolders.length ? (
          <div className="editorial-list">
            {customFolders.map(folder => {
              const id = folder.key.folder;
              const isEditing = editingFolder?.id === id;
              return (
                <div className="editorial-row" key={id} data-hue="customFolder">
                  <span className="row-glyph tinted"><Icon name="customFolder" /></span>
                  {isEditing ? (
                    <form className="inline-rename" onSubmit={handleRenameFolder}>
                      <input
                        autoFocus
                        value={editingFolder.name}
                        onChange={e => setEditingFolder({ id, name: e.target.value })}
                        aria-label={t("重命名文件夹", "Rename folder")}
                      />
                      <button className="primary" disabled={!editingFolder.name.trim()}>
                        {t("保存", "Save")}
                      </button>
                      <button type="button" onClick={() => setEditingFolder(null)}>
                        {t("取消", "Cancel")}
                      </button>
                    </form>
                  ) : (
                    <>
                      <div className="row-copy">
                        <span className="row-primary">{folder.name}</span>
                        <small className="row-sub">{folder.count} {t("项收藏", "items")}</small>
                      </div>
                      <div className="actions">
                        <ToolButton
                          icon="edit"
                          label={t("重命名", "Rename")}
                          onClick={() => setEditingFolder({ id, name: folder.name })}
                        />
                        <ToolButton
                          icon="remove"
                          className="subtle-danger"
                          label={t("删除文件夹", "Delete folder")}
                          onClick={() => askDeleteFolder(folder)}
                        />
                      </div>
                    </>
                  )}
                </div>
              );
            })}
          </div>
        ) : (
          <p className="empty-inline">
            {t("还没有自定义收纳文件夹，适合按项目或工作流归档常用内容。", "No custom folders yet. Create one to group project-specific files and apps.")}
          </p>
        )}
      </section>

      <section className="section-block">
        <div className="section-head">
          <div className="section-heading">
            <h2>{t("本地直达路径", "Local shortcuts")}</h2>
            <span className="heading-meta">{localPaths.length}</span>
          </div>
          <div className="actions">
            <button type="button" onClick={() => pick(false)}>{t("固定文件…", "Pin file…")}</button>
            <button type="button" onClick={() => pick(true)}>{t("固定目录…", "Pin directory…")}</button>
          </div>
        </div>
        {localPaths.length ? (
          <div className="editorial-list">
            {localPaths.map(row => (
              <div className="editorial-row" key={row.key.item} data-hue={shortcutHue(row)}>
                <span className="row-glyph tinted"><ShortcutIcon row={row} /></span>
                <div className="row-copy">
                  <span className="row-primary">{row.title}</span>
                  <small className="row-sub" title={row.key.item}>{row.key.item}</small>
                </div>
                <div className="actions">
                  {row.directory && (
                    <button type="button" onClick={() => pick(true, row.key)}>
                      {t("更换目录…", "Change…")}
                    </button>
                  )}
                  <ToolButton
                    icon="unpin"
                    label={t("从快捷栏移除", "Unpin")}
                    onClick={() => run({ type: "pin", key: row.key, pinned: false }, saved)}
                  />
                </div>
              </div>
            ))}
          </div>
        ) : (
          <p className="empty-inline">
            {t("尚未固定本地文件或目录，点击右侧按钮添加一键直达入口。", "No pinned local files or directories yet.")}
          </p>
        )}
      </section>

      <dialog ref={confirmDialog} aria-labelledby="delete-folder-title">
        <h2 id="delete-folder-title">
          {t(`删除「${deleteTarget?.name ?? ""}」？`, `Delete "${deleteTarget?.name ?? ""}"?`)}
        </h2>
        <p>{t("其中的收藏不会被删除，将自动移至「其他」分类。", "Its collected items will be preserved and moved to Other.")}</p>
        <form method="dialog" className="actions dialog-actions">
          <button autoFocus>{t("取消", "Cancel")}</button>
          <button
            className="danger"
            onClick={() => {
              if (deleteTarget) {
                void run({ type: "deleteFolder", id: deleteTarget.id }, t("文件夹已删除", "Folder deleted"));
              }
            }}
          >
            {t("确认删除", "Delete")}
          </button>
        </form>
      </dialog>
    </>
  );
}
