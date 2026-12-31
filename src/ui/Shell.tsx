import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Brush, CircleHelp, Keyboard, Moon, Palette, PanelRightClose, PanelRightOpen, Settings, Sun, Type, TerminalSquare, AppWindow } from "lucide-react";
import type { PageId, Language, Translate } from "./contracts";
import { GuideInvite, useGuide } from "./Guide";
import type { UiMode } from "./preferences";

export { useUiPreferences, getInitialMode, type UiMode } from "./preferences";

const NAV = [
  { id: "themes", en: "Themes", zh: "主题", Icon: Palette },
  { id: "colors", en: "Colors", zh: "配色", Icon: Brush },
  { id: "window", en: "Window", zh: "窗口", Icon: AppWindow },
  { id: "font", en: "Font", zh: "字体", Icon: Type },
  { id: "terminal", en: "Terminal", zh: "终端", Icon: Keyboard },
  { id: "config", en: "Configuration", zh: "配置管理", Icon: Settings },
] as const;

export interface ShellProps {
  children: ReactNode;
  preview: ReactNode;
  page: PageId;
  onNavigate: (page: PageId, source?: "user" | "guide") => void;
  toolbar: ReactNode;
  language: Language;
  onLanguage: (language: Language) => void;
  mode: UiMode;
  onMode: (mode: UiMode) => void;
  previewOpen: boolean;
  onTogglePreview: () => void;
  t: Translate;
  configReady: boolean;
  hasSaved?: boolean;
  /** Optional identity of the currently loaded configuration, used only to stop a tour on replacement. */
  configurationKey?: string;
}
const clampWidth = (width: number) => Math.min(420, Math.max(340, width));
function readQuery(query: string) { return typeof matchMedia === "function" && matchMedia(query).matches; }
function useMediaQuery(query: string) {
  const [matches, setMatches] = useState(() => readQuery(query));
  useEffect(() => {
    const media = matchMedia(query);
    const update = () => setMatches(media.matches);
    update();
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, [query]);
  return matches;
}
export function Shell({
  children, preview, page, onNavigate, toolbar, language, onLanguage, mode, onMode, previewOpen,
  onTogglePreview, t, configReady, hasSaved, configurationKey,
}: ShellProps) {
  const narrow = useMediaQuery("(max-width:999px)");
  const wide = useMediaQuery("(min-width:1280px)");
  const [previewWidth, setPreviewWidth] = useState(390);
  const [inviteSlot, setInviteSlot] = useState<Element | null>(null);
  const mainRef = useRef<HTMLElement>(null);
  const lastNarrow = useRef(narrow);
  const layoutKey = [narrow, wide, previewOpen, mode].join(":");
  const guide = useGuide({ configReady, hasSaved, page, onNavigate: next => onNavigate(next, "guide"), t, configurationKey, layoutKey });
  const previousPage = useRef(page);

  useLayoutEffect(() => {
    document.documentElement.dataset.theme = mode;
    document.documentElement.style.colorScheme = mode;
    document.documentElement.lang = language === "zh" ? "zh-CN" : "en";
  }, [mode, language]);

  useLayoutEffect(() => {
    const slot = mainRef.current?.querySelector("[data-guide-invite-slot]") ?? null;
    setInviteSlot(slot);
    if (previousPage.current !== page) {
      previousPage.current = page;
      if (mainRef.current) mainRef.current.scrollTop = 0;
    }
  }, [page, configReady, children]);
  useEffect(() => {
    if (!lastNarrow.current && narrow && previewOpen) onTogglePreview();
    lastNarrow.current = narrow;
  }, [narrow, previewOpen, onTogglePreview]);
  useEffect(() => {
    if (!narrow || !previewOpen) return;
    const close = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !document.querySelector(".driver-popover") && !document.querySelector("dialog[open]")) onTogglePreview();
    };
    document.addEventListener("keydown", close);
    return () => document.removeEventListener("keydown", close);
  }, [narrow, previewOpen, onTogglePreview]);

  function startGuide(trigger: HTMLElement) { guide.start(trigger); }
  const previewToggleLabel = previewOpen ? t("Hide preview", "收起预览") : t("Show preview", "展开预览");
  const invite = guide.offer ? <GuideInvite t={t} onStart={startGuide} onDismiss={guide.dismiss} /> : null;
  return <div className="app-shell">
    <header className="toolbar">
      <div className="brand"><span className="mark"><TerminalSquare aria-hidden="true" /></span><span className="brandtext">Alacritty Config</span></div>
      <span className="divider" aria-hidden="true" />
      <div className="toolbar-content">{toolbar}</div>
      <div className="tools shell-actions">
        <button type="button" className="icon-only" title={mode === "light" ? t("Switch to dark appearance", "切换暗黑外观") : t("Switch to light appearance", "切换明亮外观")} aria-label={mode === "light" ? t("Switch to dark appearance", "切换暗黑外观") : t("Switch to light appearance", "切换明亮外观")} onClick={() => onMode(mode === "light" ? "dark" : "light")}>
          {mode === "light" ? <Moon aria-hidden="true" /> : <Sun aria-hidden="true" />}
        </button>
        <button type="button" className="helpbutton" data-guide="help" title={t("Quick start", "新手引导")} aria-label={t("Quick start help", "新手引导帮助")} onClick={e => startGuide(e.currentTarget)}>
          <CircleHelp aria-hidden="true" /><span className="guide-label">{t("Guide", "新手引导")}</span>
        </button>
        <button type="button" className="icon-only" data-guide="preview-toggle" title={previewToggleLabel} aria-label={previewToggleLabel} aria-expanded={previewOpen} aria-controls="preview-pane" onClick={onTogglePreview}>
          {previewOpen ? <PanelRightClose aria-hidden="true" /> : <PanelRightOpen aria-hidden="true" />}
        </button>
      </div>
    </header>
    <div className={["layout-grid", previewOpen ? "" : "closed", narrow && previewOpen ? "drawer" : ""].filter(Boolean).join(" ")} style={{ "--preview-width": `${previewWidth}px` } as CSSProperties}>
      <aside className="sidebar">
        <nav aria-label={t("Settings pages", "设置页面")} data-guide="navigation">
          {NAV.map(({ id, en, zh, Icon }) =>
            <button key={id} type="button" className={`nav${page === id ? " active" : ""}`} title={t(en, zh)} aria-label={t(en, zh)} aria-current={page === id ? "page" : undefined} onClick={() => onNavigate(id)}>
              <Icon aria-hidden="true" /><span>{t(en, zh)}</span>
            </button>
          )}
        </nav>
        <div className="sidebar-bottom">
          <div className="profile">
            <label className="profile-label muted" htmlFor="ui-language">{t("Language", "语言")}</label>
            <select id="ui-language" aria-label={t("Language", "语言")} title={t("Language", "语言")} value={language} onChange={e => onLanguage(e.target.value as Language)}>
              <option value="en">{narrow ? "EN" : "English"}</option><option value="zh">{narrow ? "中文" : "简体中文"}</option>
            </select>
          </div>
        </div>
      </aside>
      <main key="main" ref={mainRef} className="main" aria-label={t("Configuration editor", "配置编辑器")}>
        {guide.offer && (inviteSlot?.isConnected ? createPortal(invite, inviteSlot) : invite)}
        {children}
      </main>
      {previewOpen && narrow && <button type="button" className="preview-drawer-backdrop" aria-label={t("Close preview", "关闭预览")} onClick={onTogglePreview} />}
      {previewOpen && wide && <div className="preview-resize" role="separator" aria-label={t("Resize preview", "调整预览宽度")} aria-controls="preview-pane" aria-orientation="vertical" aria-valuemin={340} aria-valuemax={420} aria-valuenow={previewWidth} tabIndex={0}
        onKeyDown={e => {
          if (e.key === "ArrowLeft" || e.key === "ArrowRight") { e.preventDefault(); setPreviewWidth(width => clampWidth(width + (e.key === "ArrowLeft" ? 10 : -10))); }
          if (e.key === "Home" || e.key === "End") { e.preventDefault(); setPreviewWidth(e.key === "Home" ? 340 : 420); }
        }}
        onPointerDown={e => { e.currentTarget.setPointerCapture(e.pointerId); e.preventDefault(); }}
        onPointerMove={e => {
          if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
          const parent = e.currentTarget.parentElement;
          if (parent) setPreviewWidth(clampWidth(parent.getBoundingClientRect().right - e.clientX));
        }}
        onPointerUp={e => { if (e.currentTarget.hasPointerCapture(e.pointerId)) e.currentTarget.releasePointerCapture(e.pointerId); }}
        onPointerCancel={e => { if (e.currentTarget.hasPointerCapture(e.pointerId)) e.currentTarget.releasePointerCapture(e.pointerId); }} />}
      <aside id="preview-pane" className="preview" aria-label={t("Terminal preview", "终端预览")} aria-hidden={!previewOpen} data-guide="preview-content">
        {preview}
      </aside>
    </div>
  </div>;
}

export default Shell;
