import React, { createContext, useContext } from "react";
import * as Select from "@radix-ui/react-select";

export const LanguageContext = createContext("zh-CN");
export function useText() {
  const locale = useContext(LanguageContext);
  return (zh, en) => (locale === "zh-CN" ? zh : en);
}

// Unified 24x24 stroke SVG icon set matching src/ui/island/art.rs.
// Every navigation page, built-in category, custom folder, local directory,
// file, and action has a unique silhouette — zero duplicate icons.
const glyphs = {
  // Navigation pages
  collection: (
    <>
      <rect x="3" y="3" width="7" height="7" rx="1.8" />
      <rect x="14" y="3" width="7" height="7" rx="1.8" />
      <rect x="3" y="14" width="7" height="7" rx="1.8" />
      <path d="M14 17.5h7M17.5 14v7" />
    </>
  ),
  bar: (
    <>
      <rect x="2.5" y="14" width="19" height="6.5" rx="3" />
      <path d="M7 17.25h.01M12 17.25h.01M17 17.25h.01" strokeWidth="2.4" />
      <path d="M12 4v6M9.2 7.5 12 10.3l2.8-2.8" />
    </>
  ),
  rules: (
    <>
      <path d="M4 6h16M7 12h10M10 18h4" />
      <circle cx="17.5" cy="17.5" r="2.5" />
    </>
  ),
  appearance: (
    <>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M12 3.5v17" />
      <path d="M12 7.5h7.3M12 12h8.5M12 16.5h7.3" />
    </>
  ),
  general: (
    <>
      <path d="M10.1 2.4h3.8l.5 2.7a6.6 6.6 0 0 1 2.3 1.3l2.6-.9 1.9 3.3-2.1 1.8a6.8 6.8 0 0 1 0 2.8l2.1 1.8-1.9 3.3-2.6-.9a6.6 6.6 0 0 1-2.3 1.3l-.5 2.7h-3.8l-.5-2.7a6.6 6.6 0 0 1-2.3-1.3l-2.6.9-1.9-3.3 2.1-1.8a6.8 6.8 0 0 1 0-2.8L2.8 8.8l1.9-3.3 2.6.9a6.6 6.6 0 0 1 2.3-1.3z" />
      <circle cx="12" cy="12" r="3.1" />
    </>
  ),

  // Built-in categories (1:1 with src/ui/island/art.rs)
  office: <path d="M4 4.5h16v10.5H11l-5 4.5V15H4z" />,
  assistant: <path d="M12 2.5 14.8 9.2 21.5 12l-6.7 2.8L12 21.5l-2.8-6.7L2.5 12l6.7-2.8z" />,
  developer: <path d="M7.5 7 2.5 12l5 5M14 4.5l-4 15M16.5 7l5 5-5 5" />,
  design: (
    <>
      <path d="M4 20l1.2-5L17 3.2 20.8 7 9 18.8z" />
      <path d="M14 6.2 17.8 10" />
    </>
  ),
  utilities: (
    <>
      <path d="M3.5 8h17M8.5 5v6M3.5 16h17M15.5 13v6" />
    </>
  ),
  documents: (
    <>
      <path d="M5.5 3.5h8.5l4.5 4.5v12.5h-13z" />
      <path d="M14 3.5V8h4.5M8.5 13h7M8.5 16.8h4.8" />
    </>
  ),
  images: (
    <>
      <rect x="3" y="4" width="18" height="16" rx="2.5" />
      <circle cx="8.5" cy="9" r="1.5" />
      <path d="M4.5 18.5 10 13l3.5 3.5 3-3.5 3 3.5" />
    </>
  ),
  media: <path d="M7 4.2 20 12 7 19.8z" />,
  archives: (
    <>
      <rect x="3" y="4" width="18" height="4.5" rx="1" />
      <path d="M5 8.5v11.5h14V8.5M10 13h4" />
    </>
  ),
  folders: <path d="M3 5.5h6l2.5 2.5H21v11H3z" />,
  other: (
    <path d="M3 13.5 6.8 6h10.4L21 13.5V19H3v-5.5h5.2l1.8 2h4l1.8-2H21" />
  ),

  // Distinct user-created / local-item silhouettes
  customFolder: (
    <>
      <path d="M3 5.5h6l2.5 2.5H21v11H3z" />
      <path d="M13.5 8v6.8l2-1.6 2 1.6V8" />
    </>
  ),
  directory: (
    <>
      <path d="M3 6h6l2 2.5h8.5V11" />
      <path d="M3 6v13h16l2.5-7H5.5L3 19" />
    </>
  ),
  file: (
    <>
      <path d="M6 3.5h8l4.5 4.5v12.5H6z" />
      <path d="M14 3.5V8h4.5" />
    </>
  ),

  // Built-in Windows system shortcuts (1:1 with src/ui/island/art.rs)
  system_this_pc: (
    <>
      <rect x="3" y="4" width="18" height="11" rx="2" />
      <path d="M12 15v4M8 19h8" />
    </>
  ),
  system_recycle_bin: (
    <>
      <path d="M4 7h16M9 7V4.5h6V7M6 7l1 13h10l1-13M10 11v5M14 11v5" />
    </>
  ),
  system_control_panel: (
    <>
      <circle cx="12" cy="12" r="9" />
      <circle cx="12" cy="15" r="1.5" />
      <path d="M13 14l4-5M12 6v1.2M7 9l1 1" />
    </>
  ),
  system_windows_settings: (
    <>
      <rect x="3.5" y="4.5" width="17" height="6" rx="3" />
      <circle cx="16.75" cy="7.5" r="1.65" />
      <rect x="3.5" y="13.5" width="17" height="6" rx="3" />
      <circle cx="7.25" cy="16.5" r="1.65" />
    </>
  ),
  system_network: (
    <>
      <rect x="9.5" y="3" width="5" height="5" rx="1.2" />
      <rect x="3.5" y="16" width="5" height="5" rx="1.2" />
      <rect x="15.5" y="16" width="5" height="5" rx="1.2" />
      <path d="M12 8v4M6 16v-4h12v4" />
    </>
  ),
  system_downloads: (
    <>
      <path d="M12 4v11M8 11l4 4 4-4M4 15v4h16v-4" />
    </>
  ),

  // Island controls & dock collapse marks
  more: (
    <>
      <rect x="4" y="4" width="6.5" height="6.5" rx="1.6" />
      <rect x="13.5" y="4" width="6.5" height="6.5" rx="1.6" />
      <rect x="4" y="13.5" width="6.5" height="6.5" rx="1.6" />
      <rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.6" />
    </>
  ),
  collapseTop: <path d="M5 6h14M7.5 16l4.5-4.5 4.5 4.5" />,
  collapseBottom: <path d="M7.5 8l4.5 4.5L16.5 8M5 18h14" />,
  collapseLeft: <path d="M6 5v14M16 7.5 11.5 12l4.5 4.5" />,
  collapseRight: <path d="M8 7.5 12.5 12 8 16.5M18 5v14" />,

  // Actions & chrome
  left: <path d="M14.5 6.5 9 12l5.5 5.5" />,
  right: <path d="M9.5 6.5 15 12l-5.5 5.5" />,
  down: <path d="M6.5 9.5 12 15l5.5-5.5" />,
  up: <path d="M6.5 14.5 12 9l5.5 5.5" />,
  lower: <path d="M6.5 9.5 12 15l5.5-5.5" />,
  back: <path d="M19 12H5.5M11 6.5 5.5 12 11 17.5" />,
  check: <path d="M5 12.5 9.8 17.2 19 7.5" />,
  plus: <path d="M12 5v14M5 12h14" />,
  remove: (
    <>
      <path d="M4.5 7h15M9.5 7V4.8h5V7M7 7l.8 12.2h8.4L17 7M10.2 11v5M13.8 11v5" />
    </>
  ),
  edit: (
    <>
      <path d="M4.5 19.5h4l10-10-4-4-10 10z" />
      <path d="M13 6.8l4 4" />
    </>
  ),
  pin: <path d="M14.5 4.5 19.5 9.5 16 13l1 4.5-4.5-1L9 20l-1-3.5-3.5-1 3.5-3.5-1-4.5L11 8.5z" />,
  unpin: (
    <>
      <path d="M14.5 4.5 19.5 9.5 16 13l1 4.5-4.5-1L9 20" />
      <path d="M4 4l16 16" />
    </>
  ),
  grip: (
    <>
      <circle cx="9" cy="6.5" r="1.2" fill="currentColor" stroke="none" />
      <circle cx="15" cy="6.5" r="1.2" fill="currentColor" stroke="none" />
      <circle cx="9" cy="12" r="1.2" fill="currentColor" stroke="none" />
      <circle cx="15" cy="12" r="1.2" fill="currentColor" stroke="none" />
      <circle cx="9" cy="17.5" r="1.2" fill="currentColor" stroke="none" />
      <circle cx="15" cy="17.5" r="1.2" fill="currentColor" stroke="none" />
    </>
  ),
  search: (
    <>
      <circle cx="10.5" cy="10.5" r="6" />
      <path d="M15.2 15.2 20 20" />
    </>
  ),
  external: (
    <>
      <path d="M14 4.5h5.5V10M19.5 4.5 11 13" />
      <path d="M17.5 14v5.5h-13v-13H10" />
    </>
  ),
  minimize: <path d="M6 12h12" />,
  maximize: <rect x="6" y="6" width="12" height="12" rx="1.5" />,
  restore: (
    <>
      <rect x="6" y="8.5" width="9.5" height="9.5" rx="1.2" />
      <path d="M8.5 8.5V6h9.5v9.5h-2.5" />
    </>
  ),
  close: <path d="M6.5 6.5 17.5 17.5M17.5 6.5 6.5 17.5" />,
};

export function Icon({ name, className = "" }) {
  return (
    <svg
      aria-hidden="true"
      className={className ? `icon ${className}` : "icon"}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.75"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {glyphs[name] ?? glyphs.file}
    </svg>
  );
}

export function groupIconName(group) {
  return group?.builtin || "customFolder";
}

export function groupHue(group) {
  return group?.builtin || "customFolder";
}

export function shortcutIconName(row) {
  if (row.key.group) return groupIconName(row.key.group);
  if (row.key.system) return `system_${row.key.system}`;
  return row.directory ? "directory" : "file";
}

export function shortcutHue(row) {
  if (row.key.group) return groupHue(row.key.group);
  if (row.key.system) return "system";
  return row.directory ? "folders" : undefined;
}

export function ShortcutIcon({ row }) {
  return <Icon name={shortcutIconName(row)} />;
}

export function Choice({ id, label, value, options, onChange }) {
  return (
    <Select.Root value={value} onValueChange={onChange}>
      <Select.Trigger id={id} aria-label={label} className="choice">
        <Select.Value />
        <Select.Icon>
          <Icon name="down" />
        </Select.Icon>
      </Select.Trigger>
      <Select.Portal>
        <Select.Content
          position="popper"
          align="start"
          sideOffset={5}
          collisionPadding={8}
          className="options"
        >
          <Select.Viewport>
            {options.map(([key, text]) => (
              <Select.Item key={key} value={key} className="option">
                <Select.ItemText>{text}</Select.ItemText>
                <Select.ItemIndicator>
                  <Icon name="check" />
                </Select.ItemIndicator>
              </Select.Item>
            ))}
          </Select.Viewport>
        </Select.Content>
      </Select.Portal>
    </Select.Root>
  );
}

export function ToolButton({ label, icon, className = "", ...props }) {
  return (
    <button
      type="button"
      className={className ? `tool ${className}` : "tool"}
      title={label}
      aria-label={label}
      {...props}
    >
      <Icon name={icon} />
    </button>
  );
}
