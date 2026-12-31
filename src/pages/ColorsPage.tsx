import { Fragment, useEffect, useId, useRef, useState } from "react";
import type { ReactNode } from "react";
import { RotateCcw, X } from "lucide-react";
import type { CellColor, Colors, EditorConfig, HexColor } from "../types/config";
import type { PageProps, Translate } from "../ui/contracts";
import { ANSI_NAMES, automaticDim, automaticDimPalette, normalizeHex, resolveCell } from "./color-utils";
import type { AnsiName } from "./color-utils";
import "./colors-themes.css";

type ColorContext = Pick<PageProps, "patch" | "invalid" | "t" | "busy"> & { saved?: Colors };
type PaletteGroup = "normal" | "bright" | "dim";
const colorNames: Record<AnsiName, [string, string]> = {
  black: ["Black", "黑"], red: ["Red", "红"], green: ["Green", "绿"], yellow: ["Yellow", "黄"],
  blue: ["Blue", "蓝"], magenta: ["Magenta", "品红"], cyan: ["Cyan", "青"], white: ["White", "白"],
};
const groupNames: Record<PaletteGroup, [string, string]> = {
  normal: ["Normal", "常规"], bright: ["Bright", "高亮"], dim: ["Dim", "暗淡"],
};

function UndoButton({ disabled, onClick, label, t }: { disabled?: boolean; onClick: () => void; label: string; t: Translate }) {
  const description = t(`Restore saved ${label}`, `恢复已保存的${label}`);
  return (
    <button type="button" className="outline color-icon-button" title={description}
      aria-label={description} disabled={disabled} onClick={onClick}>
      <RotateCcw aria-hidden="true" size={14} />
    </button>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return <section className="section"><h2>{title}</h2>{children}</section>;
}
function Row({ label, children, hint }: { label: string; children: ReactNode; hint?: string }) {
  return <div className="row">
    <div><span>{label}</span>{hint && <div className="muted">{hint}</div>}</div>
    <div className="control">{children}</div>
  </div>;
}

/**
 * A picker and text input share the same committed draft value. Invalid text is
 * retained locally and reported to the shell; it never enters the editor DTO.
 * Switching panels/discarding the editor cleans its validation registration.
 */
function RgbEditor({ id, label, value, fallback, onChange, optional, onUndo, disabled, t, invalid }:
  { id: string; label: string; value: HexColor | null; fallback: HexColor; onChange: (value: HexColor | null) => void;
    optional?: boolean; onUndo?: () => void; disabled?: boolean; t: Translate; invalid: PageProps["invalid"] }) {
  const labelId = useId();
  const errorId = useId();
  const [raw, setRaw] = useState<string>(value ?? "");
  const rawRef = useRef(raw);
  const invalidRef = useRef(invalid);
  invalidRef.current = invalid;
  const parsed = normalizeHex(raw);
  const isBlank = optional && raw.trim() === "";
  const bad = !parsed && !isBlank;

  // Keep the editing text when parent rerenders after an optimistic, valid patch.
  useEffect(() => {
    const prior = rawRef.current;
    if ((value === null && prior.trim() === "") || (normalizeHex(prior) !== null && normalizeHex(prior) === (value && normalizeHex(value)))) return;
    const next = value ?? "";
    rawRef.current = next;
    setRaw(next);
    invalidRef.current(id, false);
  }, [id, value]);
  useEffect(() => () => invalidRef.current(id, false), [id]);

  function edit(next: string) {
    rawRef.current = next;
    setRaw(next);
    const rgb = normalizeHex(next);
    const clear = optional && !next.trim();
    invalid(id, !rgb && !clear);
    if (rgb && rgb !== value) onChange(rgb);
    else if (clear && value !== null) onChange(null);
  }
  function restore() {
    invalid(id, false);
    const next = value ?? "";
    rawRef.current = next; setRaw(next);
    onUndo?.();
  }
  const current = parsed ?? normalizeHex(value ?? fallback) ?? fallback;
  return (
    <div className="rgb-editor">
      <div className="rgb-controls">
        <input type="color" className={value === null ? "unset" : ""}
          aria-label={t(`${label} color picker`, `${label}颜色选择器`)}
          value={current} disabled={disabled}
          onChange={event => edit(event.target.value)} />
        <input id={labelId} type="text" className="mono rgb-hex" value={raw}
          aria-label={`${label} HEX`} aria-invalid={!!bad}
          aria-describedby={bad ? errorId : undefined} disabled={disabled}
          spellCheck={false} autoComplete="off" autoCapitalize="off"
          placeholder={optional ? t("Automatic", "自动") : "#RRGGBB"}
          onChange={event => edit(event.target.value)}
          onBlur={() => { if (parsed) { rawRef.current = parsed; setRaw(parsed); } }}
          onKeyDown={event => {
            if (event.key === "Escape" && bad) {
              event.stopPropagation();
              const next = value ?? ""; rawRef.current = next; setRaw(next); invalid(id, false);
            }
          }} />
        {optional && <button type="button" className="outline color-icon-button"
          disabled={disabled || (value === null && raw === "")}
          title={t("Use automatic color", "使用自动颜色")} aria-label={t(`Clear ${label}`, `清除${label}`)}
          onClick={() => edit("")}><X aria-hidden="true" size={15} /></button>}
        {onUndo && <UndoButton label={label} t={t} disabled={disabled} onClick={restore} />}
      </div>
      {bad && <span id={errorId} className="error color-error" role="alert">{t("Use #RRGGBB", "请输入 #RRGGBB")}</span>}
    </div>
  );
}

function PrimaryField({ context, colors, field, label, optional, fallback }: {
  context: ColorContext; colors: Colors; field: keyof Colors["primary"]; label: string; optional?: boolean; fallback: HexColor;
}) {
  const { patch, invalid, t, busy, saved } = context;
  const id = `colors.primary.${field}`;
  const value = colors.primary[field];
  const update = (next: HexColor | null) => patch(draft => {
    if (field === "background" || field === "foreground") {
      if (next !== null) draft.colors.primary[field] = next;
    } else draft.colors.primary[field] = next;
  });
  const savedValue = saved?.primary[field];
  return <Row label={label}><RgbEditor id={id} label={label} value={value} fallback={fallback} optional={optional}
    onChange={update} onUndo={savedValue !== undefined && savedValue !== value ? () => update(savedValue) : undefined}
    disabled={busy} t={t} invalid={invalid} /></Row>;
}

function CellField({ context, colors, id, label, read, write }: {
  context: ColorContext; colors: Colors; id: string; label: string;
  read: (colors: Colors) => CellColor; write: (colors: Colors, value: CellColor) => void;
}) {
  const { patch, invalid, t, busy, saved } = context;
  const value = read(colors);
  const mode = value === "CellForeground" || value === "CellBackground" ? value : "RGB";
  const update = (next: CellColor) => { invalid(id, false); patch(draft => write(draft.colors, next)); };
  const savedValue = saved && read(saved);
  return (
    <Row label={label}>
      <div className="cell-color-controls">
        <div className="cell-mode">
          <select aria-label={t(`${label} color mode`, `${label}颜色模式`)}
            disabled={busy} value={mode}
            onChange={event => {
              const selected = event.target.value;
              if (selected === "RGB") update(resolveCell(value, colors));
              else if (selected === "CellForeground" || selected === "CellBackground") update(selected);
            }}>
            <option value="RGB">{t("Custom RGB", "自定义 RGB")}</option>
            <option value="CellForeground">{t("Cell foreground", "单元格前景")} (CellForeground)</option>
            <option value="CellBackground">{t("Cell background", "单元格背景")} (CellBackground)</option>
          </select>
          {savedValue !== undefined && savedValue !== value &&
            <UndoButton label={label} t={t} disabled={busy} onClick={() => update(savedValue)} />}
        </div>
        {mode === "RGB" && <RgbEditor id={id} label={label} value={value as HexColor} fallback={colors.primary.foreground}
          onChange={next => { if (next !== null) update(next); }} disabled={busy} t={t} invalid={invalid} />}
      </div>
    </Row>
  );
}

function PaletteEditor({ context, colors, groups }: { context: ColorContext; colors: Colors; groups: PaletteGroup[] }) {
  const { patch, invalid, t, busy, saved } = context;
  const [active, setActive] = useState<{ group: PaletteGroup; name: AnsiName } | null>(null);
  const trigger = useRef<HTMLButtonElement | null>(null);
  const normalDim = automaticDimPalette(colors.normal);
  const getValue = (group: PaletteGroup, name: AnsiName) => (group === "dim" ? colors.dim ?? normalDim : colors[group])[name];
  const setValue = (group: PaletteGroup, name: AnsiName, value: HexColor) => patch(draft => {
    if (group === "dim") {
      const palette = draft.colors.dim ?? automaticDimPalette(draft.colors.normal);
      draft.colors.dim = { ...palette, [name]: value };
    } else draft.colors[group][name] = value;
  });

  function restore(group: PaletteGroup, name: AnsiName) {
    if (!saved) return;
    if (group !== "dim") { setValue(group, name, saved[group][name]); return; }
    if (saved.dim) { setValue("dim", name, saved.dim[name]); return; }
    // Restoring a single dim color while preserving other explicit dim edits
    // should not silently remove the entire dim group.
    patch(draft => {
      const automatic = automaticDimPalette(draft.colors.normal);
      const next = { ...(draft.colors.dim ?? automatic), [name]: automatic[name] };
      draft.colors.dim = ANSI_NAMES.every(key => next[key] === automatic[key]) ? null : next;
    });
  }

  function canRestore(group: PaletteGroup, name: AnsiName) {
    if (!saved) return false;
    if (group === "dim") return colors.dim !== null && (
      !saved.dim || colors.dim[name] !== saved.dim[name]
    );
    return colors[group][name] !== saved[group][name];
  }

  const close = () => { setActive(null); trigger.current?.focus(); };
  const activeLabel = active ? `${t(...groupNames[active.group])} · ${t(...colorNames[active.name])}` : "";
  return <>
    <div className="ansi-table color-palette-grid">
      <span aria-hidden="true" />
      {ANSI_NAMES.map(name => <span className="ansi-heading" key={name} title={t(...colorNames[name])}>{t(...colorNames[name])}</span>)}
      {groups.map(group => <Fragment key={group}>
        <span>{t(...groupNames[group])}</span>
        {ANSI_NAMES.map(name => {
          const value = getValue(group, name);
          const selected = active?.group === group && active.name === name;
          const automatic = group === "dim" && colors.dim === null;
          const description = `${t(...groupNames[group])} ${t(...colorNames[name])} ${value}${automatic ? " (" + t("automatic", "自动") + ")" : ""}`;
          return <button key={name} type="button" className={`palette-swatch${selected ? " chosen" : ""}${automatic ? " unset" : ""}`}
            aria-label={description} title={description} aria-pressed={selected} disabled={busy}
            style={{ backgroundColor: value }} onClick={event => {
              trigger.current = event.currentTarget;
              setActive({ group, name });
            }} />;
        })}
      </Fragment>)}
    </div>
    {active && <div className="palette-editor" onKeyDown={event => { if (event.key === "Escape") { event.stopPropagation(); close(); } }}>
      <div className="palette-editor-heading"><strong>{activeLabel}</strong>
        <button type="button" className="outline color-icon-button" aria-label={t("Close color editor", "关闭颜色编辑")} onClick={close}>
          <X aria-hidden="true" size={15} />
        </button>
      </div>
      <RgbEditor key={`${active.group}.${active.name}`} id={`colors.${active.group}.${active.name}`}
        label={activeLabel} value={getValue(active.group, active.name)} fallback={getValue(active.group, active.name)}
        onChange={next => { if (next !== null) setValue(active.group, active.name, next); }}
        onUndo={canRestore(active.group, active.name) ? () => restore(active.group, active.name) : undefined}
        disabled={busy} t={t} invalid={invalid} />
    </div>}
  </>;
}

function BoolField({ context, label, value, saved, set, hint }: {
  context: ColorContext; label: string; value: boolean; saved?: boolean; set: (draft: Colors, next: boolean) => void; hint?: string;
}) {
  const { t, busy, patch } = context;
  return <Row label={label} hint={hint}>
    <button type="button" role="switch" aria-label={label} aria-checked={value} disabled={busy} className="switch"
      onClick={() => patch(draft => set(draft.colors, !value))} />
    {saved !== undefined && saved !== value && <UndoButton label={label} t={t} disabled={busy}
      onClick={() => patch(draft => set(draft.colors, saved))} />}
  </Row>;
}
const setBold = (colors: Colors, value: boolean) => { colors.draw_bold_text_with_bright_colors = value; };
const setTransparency = (colors: Colors, value: boolean) => { colors.transparent_background_colors = value; };

type PropsWithSaved = PageProps & { savedConfig?: EditorConfig };
export function ColorsPage({ config, patch, invalid, t, busy, savedConfig }: PropsWithSaved) {
  const colors = config.merged.colors;
  const context: ColorContext = { patch, invalid, t, busy, saved: savedConfig?.colors };
  return (
    <div className="colors-page" key={config.rootPath}>
      <header className="pagehead"><div><h1>{t("Colors", "配色")}</h1></div></header>
      <Section title={t("Primary colors", "主要颜色")}>
        <PrimaryField context={context} colors={colors} field="background" label={t("Background", "背景")} fallback={colors.primary.background} />
        <PrimaryField context={context} colors={colors} field="foreground" label={t("Foreground", "前景")} fallback={colors.primary.foreground} />
        <PrimaryField context={context} colors={colors} field="dim_foreground" label={t("Dim foreground", "暗淡前景")} optional fallback={automaticDim(colors.primary.foreground)} />
        <PrimaryField context={context} colors={colors} field="bright_foreground" label={t("Bright foreground", "高亮前景")} optional fallback={colors.primary.foreground} />
      </Section>
      <Section title={t("ANSI palette", "ANSI 色板")}>
        <PaletteEditor context={context} colors={colors} groups={["normal", "bright"]} />
        <BoolField context={context} label={t("Draw bold text with bright colors", "粗体使用高亮颜色")}
          value={colors.draw_bold_text_with_bright_colors} saved={savedConfig?.colors.draw_bold_text_with_bright_colors} set={setBold} />
      </Section>
      <Section title={t("Cursor and selection", "光标与选区")}>
        <CellField context={context} colors={colors} id="colors.cursor.text" label={t("Cursor text", "光标文字")}
          read={c => c.cursor.text} write={(c, value) => { c.cursor.text = value; }} />
        <CellField context={context} colors={colors} id="colors.cursor.cursor" label={t("Cursor", "光标")}
          read={c => c.cursor.cursor} write={(c, value) => { c.cursor.cursor = value; }} />
        <CellField context={context} colors={colors} id="colors.selection.text" label={t("Selection text", "选区文字")}
          read={c => c.selection.text} write={(c, value) => { c.selection.text = value; }} />
        <CellField context={context} colors={colors} id="colors.selection.background" label={t("Selection background", "选区背景")}
          read={c => c.selection.background} write={(c, value) => { c.selection.background = value; }} />
      </Section>
      <details className="advanced">
        <summary>{t("Advanced colors", "高级配色")}</summary>
        <div className="advanced-body">
          <h3>{t("Dim ANSI palette", "暗淡 ANSI 色板")}</h3>
          <PaletteEditor context={context} colors={colors} groups={["dim"]} />
          <Row label={t("Automatic dim colors", "自动计算暗淡颜色")} hint={colors.dim === null ? t("Calculated from normal colors", "根据常规颜色计算") : undefined}>
            <button type="button" className="outline" disabled={busy || colors.dim === null}
              onClick={() => patch(draft => { draft.colors.dim = null; })}>{t("Reset dim palette", "重置暗淡色板")}</button>
            {savedConfig && JSON.stringify(savedConfig.colors.dim) !== JSON.stringify(colors.dim) &&
              <UndoButton label={t("dim palette", "暗淡色板")} t={t} disabled={busy}
                onClick={() => patch(draft => { draft.colors.dim = structuredClone(savedConfig.colors.dim); })} />}
          </Row>
          <BoolField context={context} label={t("Apply opacity to all cell backgrounds", "所有单元格背景均应用透明度")}
            value={colors.transparent_background_colors} saved={savedConfig?.colors.transparent_background_colors} set={setTransparency} />
          <h3>{t("Vi cursor", "Vi 光标")}</h3>
          <CellField context={context} colors={colors} id="colors.vi_mode_cursor.text" label={t("Vi cursor text", "Vi 光标文字")}
            read={c => c.vi_mode_cursor.text} write={(c, value) => { c.vi_mode_cursor.text = value; }} />
          <CellField context={context} colors={colors} id="colors.vi_mode_cursor.cursor" label={t("Vi cursor", "Vi 光标")}
            read={c => c.vi_mode_cursor.cursor} write={(c, value) => { c.vi_mode_cursor.cursor = value; }} />
          <h3>{t("Search highlights", "搜索高亮")}</h3>
          <CellField context={context} colors={colors} id="colors.search.matches.foreground" label={t("Match foreground", "匹配文字")}
            read={c => c.search.matches.foreground} write={(c, value) => { c.search.matches.foreground = value; }} />
          <CellField context={context} colors={colors} id="colors.search.matches.background" label={t("Match background", "匹配背景")}
            read={c => c.search.matches.background} write={(c, value) => { c.search.matches.background = value; }} />
          <CellField context={context} colors={colors} id="colors.search.focused_match.foreground" label={t("Focused match foreground", "当前匹配文字")}
            read={c => c.search.focused_match.foreground} write={(c, value) => { c.search.focused_match.foreground = value; }} />
          <CellField context={context} colors={colors} id="colors.search.focused_match.background" label={t("Focused match background", "当前匹配背景")}
            read={c => c.search.focused_match.background} write={(c, value) => { c.search.focused_match.background = value; }} />
        </div>
      </details>
    </div>
  );
}
