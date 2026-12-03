import React, { useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { Icon, ShortcutIcon, ToolButton, shortcutHue, useText } from "./components";

export default function Shortcuts({ state, run, failed }) {
  const t = useText();
  const [newFolder, setNewFolder] = useState("");
  const [editingFolder, setEditingFolder] = useState(null); // { id, name }
  const [deleteTarget, setDeleteTarget] = useState(null); // { id, name }
  const [dragIndex, setDragIndex] = useState(null);
  const [dropIndex, setDropIndex] = useState(null);
  const confirmDialog = useRef(null);

  const pinnedRows = state.bar.filter(r => r.pinned);
  const unpinnedRows = state.bar.filter(r => !r.pinned);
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
      <div className="section-title">
        <h2>{t("主栏固定入口", "Pinned to main bar")}</h2>
        <span className="pill-count">
          {Math.min(pinnedRows.length, state.barCapacity)} / {state.barCapacity}
        </span>
      </div>
      <div className="sheet list-card" aria-label={t("主栏固定入口", "Pinned shortcuts")}>
        {pinnedRows.length ? (
          pinnedRows.map((row, idx) => {
            const overflow = idx >= state.barCapacity;
            const keyStr = JSON.stringify(row.key);
            return (
              <div
                key={keyStr}
                className={
                  "bar-row" +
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
                <span className="row-icon"><ShortcutIcon row={row} /></span>
                <div className="row-copy">
                  <div className="row-title-line">
                    <span>{row.title}</span>
                    {overflow && (
                      <span className="tag-muted">{t("更多抽屉", "In More")}</span>
                    )}
                  </div>
                  {row.key.item && <small title={row.key.item}>{row.key.item}</small>}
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
          <p className="browser-empty">{t("主栏暂无固定入口，可从下方选择固定。", "No pinned shortcuts yet. Pin any group below.")}</p>
        )}
      </div>

      {unpinnedRows.length > 0 && (
        <>
          <div className="section-title">
            <h2>{t("未固定分类（显示在「更多」）", "Available in More")}</h2>
            <small>{t("点击图钉固定到主栏", "Pin to add to main bar")}</small>
          </div>
          <div className="sheet list-card">
            {unpinnedRows.map(row => (
              <div className="bar-row" key={JSON.stringify(row.key)} data-hue={shortcutHue(row)}>
                <span className="row-icon"><ShortcutIcon row={row} /></span>
                <div className="row-copy">
                  <span>{row.title}</span>
                </div>
                <button
                  type="button"
                  className="ghost-btn"
                  onClick={() => run({ type: "pin", key: row.key, pinned: true }, saved)}
                >
                  <Icon name="pin" />
                  <span>{t("固定", "Pin")}</span>
                </button>
              </div>
            ))}
          </div>
        </>
      )}

      <div className="section-title">
        <h2>{t("自定义收纳文件夹", "Collection folders")}</h2>
      </div>
      <section className="sheet folder-card">
        <form className="folder-create" onSubmit={handleCreateFolder}>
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
          <div className="folder-list">
            {customFolders.map(folder => {
              const id = folder.key.folder;
              const isEditing = editingFolder?.id === id;
              return (
                <div className="bar-row" key={id} data-hue="customFolder">
                  <span className="row-icon"><Icon name="customFolder" /></span>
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
                        <span>{folder.name}</span>
                        <small>{folder.count} {t("项收藏", "items")}</small>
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
          <p className="browser-empty">
            {t("还没有自定义收纳文件夹，适合按项目或工作流归档常用内容。", "No custom folders yet. Create one to group project-specific files and apps.")}
          </p>
        )}
      </section>

      <div className="section-title">
        <h2>{t("本地直达路径", "Local shortcuts")}</h2>
        <div className="actions">
          <button type="button" onClick={() => pick(false)}>{t("固定文件…", "Pin file…")}</button>
          <button type="button" onClick={() => pick(true)}>{t("固定目录…", "Pin directory…")}</button>
        </div>
      </div>
      <section className="sheet list-card">
        {localPaths.length ? (
          localPaths.map(row => (
            <div className="bar-row" key={row.key.item} data-hue={shortcutHue(row)}>
              <span className="row-icon"><ShortcutIcon row={row} /></span>
              <div className="row-copy">
                <span>{row.title}</span>
                <small title={row.key.item}>{row.key.item}</small>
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
          ))
        ) : (
          <p className="browser-empty">
            {t("尚未固定本地文件或目录，点击右上角按钮添加一键直达入口。", "No pinned local files or directories yet.")}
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
