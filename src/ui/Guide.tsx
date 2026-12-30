import { useCallback, useEffect, useRef, useState } from "react";
import { HelpCircle } from "lucide-react";
import { driver, type Driver, type DriveStep } from "driver.js";
import "driver.js/dist/driver.css";
import type { PageId, Translate } from "./contracts";
import { readPreference, writePreference } from "./preferences";

const GUIDE_PREF = "alacritty.ui.guide.v1";
type GuideState = "offered" | "skipped" | "completed";

function initialGuideState(): GuideState {
  const prior = readPreference(GUIDE_PREF);
  return prior === "skipped" || prior === "completed" ? prior : "offered";
}

function visible(selector: string): HTMLElement | undefined {
  const node = document.querySelector<HTMLElement>(selector);
  return node && node.isConnected && node.getClientRects().length && getComputedStyle(node).visibility !== "hidden" ? node : undefined;
}

interface GuideOptions {
  configReady: boolean;
  hasSaved?: boolean;
  page: PageId;
  onNavigate: (page: PageId) => void;
  t: Translate;
  // When configuration changes or a responsive shell switches anchors, terminate safely.
  configurationKey?: string;
  layoutKey: string;
}

export function useGuide({ configReady, hasSaved, page, onNavigate, t, configurationKey, layoutKey }: GuideOptions) {
  const [state, setState] = useState<GuideState>(initialGuideState);
  const [request, setRequest] = useState(false);
  const tour = useRef<Driver | null>(null);
  const origin = useRef<{ page: PageId; scroll: number; trigger?: HTMLElement } | null>(null);
  const activeKey = useRef<{ configurationKey?: string; layoutKey: string; t: Translate } | null>(null);
  const opts = useRef({ page, onNavigate, configReady, t });
  useEffect(() => { opts.current = { page, onNavigate, configReady, t }; }, [page, onNavigate, configReady, t]);

  const record = useCallback((value: GuideState) => {
    writePreference(GUIDE_PREF, value);
    setState(value);
  }, []);
  const restoreOrigin = useCallback(() => {
    const saved = origin.current;
    if (!saved) return;
    origin.current = null;
    if (opts.current.page !== saved.page) opts.current.onNavigate(saved.page);
    requestAnimationFrame(() => {
      const area = document.querySelector<HTMLElement>(".main");
      if (area) area.scrollTop = saved.scroll;
      const trigger = saved.trigger?.isConnected && saved.trigger.getClientRects().length ? saved.trigger : visible('[data-guide="help"]');
      trigger?.focus({ preventScroll: true });
    });
  }, []);
  const stop = useCallback(() => {
    if (tour.current) tour.current.destroy();
    else { setRequest(false); restoreOrigin(); }
  }, [restoreOrigin]);

  const start = useCallback((trigger?: HTMLElement) => {
    if (tour.current?.isActive() || origin.current) return;
    if (!opts.current.configReady) { visible('[data-guide="open"]')?.focus(); return; }
    record("skipped"); // explicit start suppresses the invite on close/relaunch, even if interrupted.
    origin.current = { page: opts.current.page, scroll: document.querySelector(".main")?.scrollTop ?? 0, trigger };
    if (opts.current.page !== "themes") opts.current.onNavigate("themes");
    setRequest(true);
  }, [record]);

  useEffect(() => {
    if (hasSaved && state === "offered") record("skipped");
  }, [hasSaved, state, record]);

  useEffect(() => {
    if (!request || tour.current) return;
    if (!configReady) { stop(); return; }
    if (page !== "themes") {
      // Navigation may be refused by the editor (e.g. an invalid draft field).
      // Do not leave a pending tour that prevents future Help clicks.
      const frame = requestAnimationFrame(() => {
        if (opts.current.page !== "themes") stop();
      });
      return () => cancelAnimationFrame(frame);
    }
    // Wait for the actual React page / layout target to mount; no simulated anchors.
    const frame = requestAnimationFrame(() => {
      const main = document.querySelector<HTMLElement>(".main");
      if (main) main.scrollTop = 0;
      const open = visible('[data-guide="open"]');
      const themes = visible('[data-guide="theme-search"]') ?? visible(".main .searchrow") ?? visible('[data-guide="themes"]');
      const preview = visible(".preview .previewtitle") ?? visible(".preview .previewhead") ?? visible('[data-guide="preview-content"]') ?? visible('[data-guide="preview-toggle"]');
      const nav = visible('[data-guide="navigation"]');
      const save = visible('[data-guide="save"]');
      if (!open || !themes || !preview || !nav || !save) { stop(); return; }
      const steps: DriveStep[] = [
        { element: open, popover: { title: t("Open your config", "打开配置"), description: t("Your existing Alacritty config is loaded when found. Choose a different TOML file with Open.", "找到已有 Alacritty 配置时会自动加载，也可点打开选择其他 TOML 文件。"), side: "bottom", align: "end" } },
        { element: themes, popover: { title: t("Find a theme", "选择主题"), description: t("Search or browse. Selecting a theme previews it and enables Save.", "搜索或浏览主题；选中即可预览并启用保存。"), side: "bottom", align: "start" } },
        { element: preview, popover: { title: t("Preview and apply", "预览与应用"), description: t("Check the colors. Apply to keep editing, or Save to apply and save.", "检查配色。应用可继续编辑，保存可一步应用并保存。"), side: "left", align: "start" } },
        { element: nav, popover: { title: t("Make it yours", "探索其他设置"), description: t("Use the sidebar for colors, window, font and terminal. Configuration manages imports and backups.", "左侧可调整配色、窗口、字体、终端；配置页管理导入和备份。"), side: "right", align: "start" } },
        { element: save, popover: { title: t("Save when ready", "满意后保存"), description: t("Only an explicit Save writes your changes to the Alacritty config.", "只有主动保存才会将修改写入 Alacritty 配置。"), side: "bottom", align: "end" } },
      ];
      const instance = driver({
        steps, animate: false, smoothScroll: false,
        allowClose: true, allowKeyboardControl: true, allowPageInteraction: false,
        overlayClickBehavior: "close", disableActiveInteraction: true, overlayOpacity: .18,
        stagePadding: 5, stageRadius: 7, popoverOffset: 10, popoverClass: "alacritty-guide",
        focus: "popover", showProgress: true, progressText: "{{current}} / {{total}}",
        showButtons: ["next", "previous", "close"],
        nextBtnText: t("Next", "下一步"), prevBtnText: t("Back", "上一步"),
        doneBtnText: t("Done", "开始使用"), closeBtnLabel: t("Close quick start", "关闭新手引导"),
        onPopoverRender: (popover, { driver: active }) => {
          // Driver.js supplies the actual tour and accessibility/focus handling.
          popover.progress.setAttribute("aria-live", "polite");
          if (!popover.footerButtons.querySelector(".guide-skip")) {
            const skip = document.createElement("button");
            skip.type = "button";
            skip.className = "driver-popover-footer-btn guide-skip";
            skip.textContent = t("Skip", "跳过");
            skip.setAttribute("aria-label", t("Skip quick start", "跳过新手引导"));
            skip.addEventListener("click", () => active.destroy());
            popover.footerButtons.prepend(skip);
          }
        },
        onElementMissing: (_element, _step, { driver: active }) => { active.destroy(); return false; },
        onDestroyed: (_element, _step, { reason }) => {
          tour.current = null;
          activeKey.current = null;
          setRequest(false);
          record(reason === "done" ? "completed" : "skipped");
          restoreOrigin();
        },
      });
      tour.current = instance;
      activeKey.current = { configurationKey, layoutKey, t };
      try { instance.drive(); } catch { instance.destroy(); tour.current = null; activeKey.current = null; setRequest(false); restoreOrigin(); }
    });
    return () => cancelAnimationFrame(frame);
  }, [request, page, configReady, configurationKey, layoutKey, t, record, restoreOrigin, stop]);

  useEffect(() => {
    if (request && !configReady) { stop(); return; }
    if (tour.current && (!configReady || page !== "themes" || activeKey.current?.configurationKey !== configurationKey ||
        activeKey.current?.layoutKey !== layoutKey || activeKey.current?.t !== t)) stop();
  }, [request, configReady, page, configurationKey, layoutKey, t, stop]);

  useEffect(() => () => {
    // Unmount cleanup must never navigate or mutate configuration state.
    origin.current = null;
    tour.current?.destroy();
    tour.current = null;
  }, []);
  return { start, offer: configReady && page === "themes" && state === "offered", dismiss: () => record("skipped") };
}

export function GuideInvite({ t, onStart, onDismiss }: { t: Translate; onStart: (trigger: HTMLElement) => void; onDismiss: () => void }) {
  return <div className="quickstart" aria-label={t("Optional quick start", "可选新手引导")}>
    <div className="qs-text"><HelpCircle aria-hidden="true" /><span><strong>{t("New here?", "第一次使用？")}</strong>{" "}{t("Learn the basics in 30 seconds.", "30 秒了解基本操作。")}</span></div>
    <div className="qs-actions">
      <button type="button" className="start" onClick={e => onStart(e.currentTarget)}>{t("Quick start", "开始引导")}</button>
      <button type="button" onClick={onDismiss}>{t("Not now", "暂不需要")}</button>
    </div>
  </div>;
}
