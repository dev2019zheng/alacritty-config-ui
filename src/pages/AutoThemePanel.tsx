import { useEffect, useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { ConfigStateDto, EditorConfig, Colors, ThemeEntryDto } from "../types/config";
import type { Translate } from "../ui/contracts";
import { isTauriRuntime } from "../lib/commands";
import { ANSI_NAMES } from "./color-utils";
import type {AutoPreviewSources} from "../ui/useP0Sources";
import "./auto-theme.css";

type Mode = "light" | "dark";
type Disable = "restoreOriginal" | "keepCurrent";
type Slot = { path: string; sourcePath: string | null; colors: Colors | null };
type Status = {
  rootPath: string;
  status: "off" | "ready" | "active" | "paused" | "error";
  systemMode: Mode | null;
  expectedMode: Mode | null;
  diskMode: Mode | null;
  terminalVerified: boolean;
  reason: string | null;
  managed: boolean;
  paused: boolean;
  light: Slot | null;
  dark: Slot | null;
  activePath: string | null;
  liveReload: boolean;
  reloadNotificationFailed:boolean;
  rootMetadataReload:boolean;
  allowTray: boolean;
  allowLoginStart: boolean;
  slotBackups: string[];
};
type SlotDraft = { sourcePath: string | null; colors: Colors | null };
type Draft = { light: SlotDraft | null; dark: SlotDraft | null; disable: Disable | null; restoreBackup: string | null; rootMetadataReload:boolean };
type Change = { path: string; before: string | null; after: string };
type Plan = { id: string; kind: "enable" | "edit" | "restore" | "keep" | "restore-slot"; changes: Change[]; systemMode: Mode | null; backup: boolean; rootMetadataReload:boolean };
type Pending = { plan: Plan; rootPath: string; resolve: (ok: boolean) => void };
type Props = {
  config: ConfigStateDto | null;
  themes: ThemeEntryDto[];
  t: Translate;
  busy: boolean;
  beforeDraft: () => Promise<boolean>;
  onRefresh: () => void | Promise<void>;
};
type DraftState = {
  following: boolean;
  slots: Partial<Record<Mode, SlotDraft>>;
  disable: Disable | null;
  restoreBackup: string | null;
  rootMetadataReload:boolean;
};
const blankDraft: DraftState = { following: false, slots: {}, disable: null, restoreBackup:null,rootMetadataReload:false };

const labelMode = (mode: Mode | null | undefined, t: Translate) =>
  mode === "light" ? t("Light", "明亮") : mode === "dark" ? t("Dark", "暗黑") : t("Unavailable", "不可用");
const labelState = (status: Status["status"], t: Translate) => ({
  off: t("Manual", "手动"), ready: t("Ready", "就绪"), active: t("Active", "跟随中"),
  paused: t("Paused", "已暂停"), error: t("Needs attention", "需要处理"),
})[status];

function reasonText(reason: string, t: Translate) {
  switch (reason) {
    case "loginRegistrationInvalid": return t("Login registration is missing or changed. Resume explicitly to listen in this session; review background settings.", "登录启动登记缺失或已改变。主动恢复以在本次会话监听，并检查后台设置。");
    case "loginNotAuthorized": return t("This profile was not authorized for login startup. Resume to listen in this foreground session.", "此档案未授权登录启动。恢复后仅在本次前台会话监听。");
    case "userPaused": return t("Paused by you. The last applied colors remain on disk.", "已主动暂停，磁盘保持上次配色。");
    case "editorBusy": return t("Updates pause while edits or Save are pending.", "编辑或保存期间暂停自动更新。");
    case "systemUnavailable": return t("No system appearance preference is available. Keep Manual or wait for a supported system signal.", "系统未提供可用的明暗偏好。保持手动，或等待系统信号。");
    case "noConfig": return t("Create a writable configuration in Profiles before enabling.", "请先在配置档案中创建可写配置。");
    case "readOnly": return t("This configuration is read-only. Copy it or check Config Doctor.", "此配置为只读。请复制或检查 Config Doctor。");
    case "registryInvalid": return t("The automatic-theme registry could not be read. It was not overwritten.", "自动主题清单无法读取，原清单未被覆盖。");
    case "configChanged": return t("Configuration or Profile ownership changed. Check Config Doctor, reload, then review Resume.", "配置或档案归属已改变。请检查 Config Doctor，重新读取并复验恢复。");
    case "transactionInterrupted": case "transactionFailed": return t("A previous transaction was interrupted or failed. Files were not automatically overwritten; review before resuming.", "上一次事务中断或失败。未自动覆盖文件，请复验后恢复。");
    case "writerUnavailable": return t("Another writer owns the configuration. Automatic changes are paused.", "其他写入者占用配置，自动变更已暂停。");
    case "profileRegistryInvalid": return t("Profile ownership cannot be verified. Check Profiles.", "无法确认档案归属，请检查配置档案。");
    case "registryWriteFailed": return t("Policy metadata could not be saved. Updates are stopped.", "策略元数据无法保存，自动更新已停止。");
    case "backgroundCleanupFailed": return t("Automatic updates stopped; system background cleanup needs attention.", "自动更新已停止；系统后台清理需处理。");
    default: return reason;
  }
}

function PalettePreview({ colors, t }: { colors: Colors | null; t: Translate }) {
  if (!colors) return <div className="auto-palette auto-empty">{t("Select a theme", "选择主题")}</div>;
  return <div className="auto-palette" style={{ background: colors.primary.background, color: colors.primary.foreground }} aria-label={t("Palette preview", "配色预览")}>
    <code>$ alacritty</code>
    <div className="swatches">{ANSI_NAMES.map(name => <i key={name} style={{ background: colors.normal[name] }} />)}</div>
  </div>;
}

function native<T>(command: string, payload: Record<string, unknown>) {
  if (!isTauriRuntime) return Promise.reject(new Error("Native Alacritty Config UI runtime required"));
  return invoke<T>(command, payload);
}

/** Keep this controller mounted in App across all six pages. Nothing is
 * committed on selection; the global toolbar Save opens the precise review.
 * beforeDraft sets the native writer gate before the local draft is edited. */
export function useAutoThemeController({ config, themes, t, busy, beforeDraft, onRefresh }: Props) {
  const rootPath = config?.rootPath ?? "";
  const rootRef = useRef(rootPath);
  rootRef.current = rootPath;
  const [status, setStatus] = useState<Status | null>(null);
  const [draft, setDraft] = useState<DraftState>(blankDraft);
  const [selectedSlot, setSelectedSlot] = useState<Mode>("light");
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState<Pending | null>(null);
  const [operation, setOperation] = useState(false);
  const [confirming,setConfirming]=useState(false);
  const confirmLock=useRef(false);
  const dialogRef = useRef<HTMLDialogElement>(null);
  const opener = useRef<HTMLElement | null>(null);
  const pendingRef = useRef<Pending | null>(null);
  pendingRef.current = pending;
  const draftRef = useRef(draft); draftRef.current = draft;
  const statusRef = useRef(status); statusRef.current = status;
  const beforeRef = useRef(beforeDraft); beforeRef.current = beforeDraft;
  const refreshRef = useRef(onRefresh); refreshRef.current = onRefresh;
  const draftGeneration = useRef(0);
  const draftQueue = useRef<Promise<void>>(Promise.resolve());
  const [sourcePending,setSourcePending]=useState(0);
  const [draftRoot,setDraftRoot]=useState(rootPath);

  const managed = status?.rootPath === rootPath && !!status.managed;
  const following = managed || draft.following;
  const dirty = !!(draft.following || draft.disable || draft.restoreBackup || draft.slots.light || draft.slots.dark);
  const paletteFor = (mode: Mode, value:DraftState): Colors | null => {
    const slot = value.slots[mode];
    return slot?.colors ?? (slot?.sourcePath ? themes.find(e => e.path === slot.sourcePath)?.fragment.colors ?? null : statusRef.current?.[mode]?.colors ?? null);
  };
  const currentSlot = (mode:Mode) => paletteFor(mode,draft);
  const savedSlotColors=status?.[selectedSlot]?.colors??null;
  const selectedSourcePath=draft.slots[selectedSlot]?.sourcePath??status?.[selectedSlot]?.sourcePath??null;
  const previewColors = following ? currentSlot(selectedSlot) : null;
  const canSave = dirty && (managed || (draft.following && !!currentSlot("light") && !!currentSlot("dark")));
  // Expose only scoped modeled palettes to Lab. The native source resolver
  // independently reads saved slots; a locally edited palette stays a draft.
  const previewSources:AutoPreviewSources={managed,selectedSlot,
    diskSlot:managed?status?.diskMode??null:null,saved:{},draft:{},
    pending:sourcePending>0||draftRoot!==rootPath,dirty,policyKey:JSON.stringify([draft.following,draft.disable,draft.restoreBackup,draft.rootMetadataReload,managed,status?.activePath,status?.paused,status?.rootMetadataReload])};
  for(const mode of ["light","dark"] as const){
    if(managed&&status?.[mode]?.colors)previewSources.saved[mode]=status[mode]!.colors!;
    const candidate=draftRoot===rootPath&&following&&!draft.disable&&!draft.restoreBackup&&draft.slots[mode]?currentSlot(mode):null;
    if(candidate)previewSources.draft[mode]=candidate;
  }

  useEffect(() => {
    let valid = true;
    setStatus(null); setDraftRoot(rootPath); setDraft(blankDraft); setError(null); setSelectedSlot("light");
    const outstanding = pendingRef.current;
    if (outstanding) {
      void native<void>("auto_cancel", { planId: outstanding.plan.id }).catch(() => {});
      outstanding.resolve(false); setPending(null); setOperation(false);
    }
    draftGeneration.current++;
    if (!rootPath || !isTauriRuntime) return;
    const refresh = async () => {
      try {
        const next = await native<Status>("auto_status", { rootPath });
        if (!valid || next.rootPath !== rootPath) return;
        if (!statusRef.current && next.diskMode) setSelectedSlot(next.diskMode);
        setStatus(next);
      } catch (e) { if (valid) setError(String(e)); }
    };
    void refresh();
    const timer = window.setInterval(refresh, 1200);
    return () => { valid = false; window.clearInterval(timer); };
  }, [rootPath]);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!pending || !dialog) return;
    opener.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    if (!dialog.open) dialog.showModal();
    return () => { if (dialog.open) dialog.close(); opener.current?.focus(); };
  }, [pending]);

  function discard() {
    draftGeneration.current++;
    setDraft(blankDraft); setError(null);
  }
  function begin(update: (prev: DraftState) => DraftState) {
    const root=rootPath;
    const generation=draftGeneration.current;
    setSourcePending(n=>n+1);
    // Ordered gate acquisition avoids losing rapid edits to separate color
    // fields while the browser-local draft waits for the native writer lock.
    const task=draftQueue.current.then(async()=>{
      if(rootRef.current!==root||draftGeneration.current!==generation)return;
      try{
        if(!(await beforeRef.current())||rootRef.current!==root||draftGeneration.current!==generation)return;
        setError(null);
        setDraft(previous=>update(previous));
      }catch(e){if(rootRef.current===root)setError(String(e));}
    });
    draftQueue.current=task.catch(()=>{});
    void task.finally(()=>setSourcePending(n=>Math.max(0,n-1))).catch(()=>{});
    return task;
  }
  function chooseFollow() {
    if (managed) { if (draft.disable) discard(); return; }
    void begin(prev => ({ ...prev, following: true, disable: null }));
  }
  function chooseManual() {
    if (managed) {
      void begin(prev => ({ following: false, slots: {}, disable: "keepCurrent",restoreBackup:null,rootMetadataReload:false }));
    } else { discard(); }
  }
  function pickTheme(mode: Mode, path: string) {
    const entry = themes.find(value => value.path === path);
    if (!entry?.fragment.colors) return;
    setSelectedSlot(mode);
    void begin(prev => ({
      ...prev, following: managed ? prev.following : true, disable: null,restoreBackup:null,
      slots: { ...prev.slots, [mode]: { sourcePath: entry.path, colors: null } },
    }));
  }
  function selectTheme(entry: ThemeEntryDto | null) {
    if (!entry || !following || !entry.fragment.colors) return;
    pickTheme(selectedSlot, entry.path);
  }
  function patchColors(mutate: (draft: EditorConfig) => void) {
    if (!config || !following) return;
    const mode=selectedSlot;
    // Compute each change from the latest pending palette, not the render
    // snapshot. React's functional state queue preserves distinct edits.
    void begin(previous=>{
      const colors=paletteFor(mode,previous);
      if(!colors)return previous;
      const next=structuredClone(config.merged);
      next.colors=structuredClone(colors);
      mutate(next);
      return {...previous,disable:null,restoreBackup:null,slots:{...previous.slots,[mode]:{
        sourcePath:previous.slots[mode]?.sourcePath??null, colors:next.colors
      }}};
    });
  }
  async function save(): Promise<boolean> {
    if (!dirty || !rootPath || operation || pendingRef.current) return false;
    if (!canSave) { setError(t("Select both Light and Dark palettes first.", "请先选择明亮和暗黑两套配色。")); return false; }
    setOperation(true); setError(null);
    const current = draftRef.current;
    const payload: Draft = { light: current.slots.light ?? null, dark: current.slots.dark ?? null, disable: current.disable,restoreBackup:current.restoreBackup,rootMetadataReload:current.rootMetadataReload };
    try {
      const plan = await native<Plan>("auto_plan", { rootPath, draft: payload });
      if (rootRef.current !== rootPath) {
        await native("auto_cancel", { planId: plan.id }).catch(() => {});
        setOperation(false); return false;
      }
      return await new Promise<boolean>(resolve => setPending({ plan, rootPath, resolve }));
    } catch (e) { setError(String(e)); setOperation(false); return false; }
  }
  async function finishReview(confirm: boolean) {
    const review = pendingRef.current;
    if (!review||confirmLock.current) return;
    // Prevent rapid duplicate confirm/cancel even across React rerenders.
    confirmLock.current=true;
    setConfirming(true);
    pendingRef.current = null;
    if (!confirm) {
      await native("auto_cancel", { planId: review.plan.id }).catch(() => {});
      setPending(null); setOperation(false);setConfirming(false);confirmLock.current=false; review.resolve(false); return;
    }
    try {
      const next = await native<Status>("auto_confirm", { planId: review.plan.id, rootPath: review.rootPath });
      if (rootRef.current === review.rootPath) {
        setStatus(next); setDraft(blankDraft); setError(null);
        await refreshRef.current();
      }
      review.resolve(true);
    } catch (e) {
      setError(String(e)); review.resolve(false);
    } finally { setPending(null); setOperation(false);setConfirming(false);confirmLock.current=false; }
  }

  async function control(command: "auto_pause" | "auto_resume" | "auto_set_background", extra: Record<string, unknown> = {}) {
    if (!rootPath || operation || dirty || busy) return;
    setOperation(true);setError(null);
    try {
      const next = await native<Status>(command, { rootPath, ...extra });
      if (rootRef.current === rootPath) setStatus(next);
    } catch (e) { setError(String(e)); }
    finally { setOperation(false); }
  }

  const locked = busy || operation;
  const canFollow = isTauriRuntime && Boolean(config?.files.root.exists && !config.readOnly);
  const paletteEntries = themes.filter(entry => entry.fragment.colors !== null);
  const disabled = draft.disable !== null;
  const panel: ReactNode = <section className="auto-theme-panel section" aria-label={t("Terminal appearance", "终端配色模式")} data-testid="auto-panel">
    <div className="row auto-mode-row">
      <div><h2>{t("Terminal appearance", "终端配色模式")}</h2><p className="muted">{t("Separate from the app appearance.", "独立于应用界面主题。")}</p></div>
      <div className="auto-segments" role="group" aria-label={t("Color scheme mode", "配色模式")}>
        <button type="button" data-testid="auto-manual" aria-pressed={!following || disabled} disabled={locked} onClick={chooseManual}>{t("Manual", "手动")}</button>
        <button type="button" data-testid="auto-follow" aria-pressed={following && !disabled} disabled={locked || (!canFollow && !managed)} onClick={chooseFollow}>{t("Follow system", "跟随系统")}</button>
      </div>
    </div>
    {!canFollow && !managed && <p className="muted">{t("A saved writable native configuration is required.", "需要已保存且可写的原生配置。")}</p>}
    <div className="auto-state-lines" aria-live="polite">
      <span>{t("System", "系统")}: <strong data-testid="auto-system-status">{!isTauriRuntime ? t("Native only", "仅原生") : status ? labelMode(status.systemMode,t) : t("Checking…", "检测中…")}</strong></span>
      {status && <span>{t("Status", "状态")}: <strong data-testid="auto-status">{labelState(status.status,t)}</strong></span>}
      {managed && <><span>{t("Expected", "期望")}: <strong>{labelMode(status?.expectedMode,t)}</strong></span><span>{t("On disk", "磁盘")}: <strong data-testid="auto-disk-status">{labelMode(status?.diskMode,t)}</strong></span><span>{t("Terminal", "终端")}: <strong>{status?.terminalVerified ? t("Verified", "已验证") : t("Not verified", "未验证")}</strong></span></>}
    </div>
    {status?.reason && (following || status.status === "error" || status.reason === "systemUnavailable") && <p className="auto-hint" role="status">{reasonText(status.reason,t)}</p>}
    {error && <p className="auto-error" role="alert">{error}</p>}
    {following && !disabled && <div className="auto-slot-grid">
      {(["light","dark"] as const).map(mode => {
        const palette = currentSlot(mode);
        const provenance=draft.slots[mode]?.sourcePath??status?.[mode]?.sourcePath??"";
        const source=paletteEntries.some(entry=>entry.path===provenance)?provenance:"";
        return <div className={`auto-slot ${selectedSlot===mode?"active":""}`} key={mode}>
          <label htmlFor={`auto-slot-${mode}`}>{labelMode(mode,t)} {t("theme", "主题")}</label>
          <select id={`auto-slot-${mode}`} data-testid={`auto-${mode}`} disabled={locked} value={source} onChange={event=>pickTheme(mode,event.target.value)}>
            <option value="">{palette ? t("Managed snapshot", "已管理快照") : t("Choose…", "选择…")}</option>
            {paletteEntries.map(entry => <option key={entry.path} value={entry.path}>{entry.name} · {entry.source}</option>)}
          </select>
          <PalettePreview colors={palette} t={t}/>
          <button type="button" className="outline" data-testid={`auto-preview-${mode}`} disabled={!palette || locked} aria-pressed={selectedSlot===mode} onClick={()=>setSelectedSlot(mode)}>{selectedSlot===mode ? t("Selected for edits", "编辑此槽") : t("Preview / edit colors", "预览 / 编辑配色")}</button>
        </div>;
      })}
    </div>}
    {following && !disabled && <p className="muted">{t("Theme cards and the Colors page edit the selected slot. Save reviews the exact changes; changing the app theme will not alter the terminal.", "主题卡片与配色页面仅编辑选中的槽。保存前审阅精确变更，应用明暗不会改变终端。")}</p>}
    {dirty && <p className="auto-hint" role="status">{t("Draft · no files written. Use Save to review or Discard to cancel.", "草稿 · 未写文件。使用保存审阅或放弃取消。")}</p>}
    {disabled && <fieldset className="auto-disable-choice">
      <legend>{t("Disable automatic themes", "关闭自动主题")}</legend>
      <label><input type="radio" name="auto-disable" data-testid="auto-keep" checked={draft.disable==="keepCurrent"} disabled={locked} onChange={()=>void begin(prev=>({...prev,disable:"keepCurrent"}))}/>{t("Keep current colors and stop managing", "保留当前配色并解除管理")}</label>
      <label><input type="radio" name="auto-disable" data-testid="auto-restore" checked={draft.disable==="restoreOriginal"} disabled={locked} onChange={()=>void begin(prev=>({...prev,disable:"restoreOriginal"}))}/>{t("Restore the original color imports", "恢复原配色导入")}</label>
      <button className="outline" onClick={discard} disabled={locked}>{t("Cancel", "取消")}</button>
    </fieldset>}
    {managed && !disabled && <div className="auto-policy-tools">
      {status?.paused || status?.status === "error" || (status?.reason === "loginNotAuthorized" || status?.reason==="loginRegistrationInvalid") ? <button className="outline" data-testid="auto-resume" disabled={locked||dirty} onClick={()=>void control("auto_resume")}>{t("Resume", "恢复跟随")}</button>
        : <button className="outline" data-testid="auto-pause" disabled={locked||dirty} onClick={()=>void control("auto_pause")}>{t("Pause", "暂停跟随")}</button>}
      <button className="outline" data-testid="auto-disable" disabled={locked||dirty} onClick={chooseManual}>{t("Disable", "关闭自动主题")}</button>
      {status?.activePath && <span className="mono auto-path" title={status.activePath}>{status.activePath}</span>}
    </div>}
    {following && !managed && !disabled && <div className="auto-background">
      <label><input type="checkbox" data-testid="auto-root-metadata-reload" checked={draft.rootMetadataReload} disabled={locked} onChange={event=>{
        const checked=event.target.checked;void begin(previous=>({...previous,rootMetadataReload:checked}));
      }}/>{t("Compatibility: notify existing Alacritty processes without restarting", "兼容方式：无需重启即通知已有 Alacritty 进程")}</label>
      <p className="muted">{t("Optional. When live reload is enabled and active colors actually change, refresh only the root configuration's modification timestamp. File contents, identity and permissions remain unchanged; other file watchers may receive the event.", "可选。实时重载开启且受管配色实际改变时，仅刷新根配置修改时间；文件内容、身份、权限不变，但其他文件监听器可能收到事件。")}</p>
    </div>}
    {managed && status?.rootMetadataReload && <p className="auto-hint">{t("Compatibility reload authorized: after actual active color changes, the root modification timestamp is refreshed without rewriting its contents. Disable automatic themes to revoke this permission.", "已授权兼容重载：受管配色实际变化后仅刷新根配置修改时间，不改写内容。关闭自动主题可撤回授权。")}</p>}
    {managed && !status?.rootMetadataReload && status?.liveReload !== false && <p className="auto-hint">{t("Alacritty 0.15–0.17 may retain the old import watcher. After enabling or changing imports, fully restart Alacritty once; subsequent system changes reload through the managed file.", "Alacritty 0.15–0.17 可能保留旧导入监听。启用或更改导入后请完整重启 Alacritty 一次；后续系统变化将通过受管文件重载。")}</p>}
    {status?.reloadNotificationFailed && <p className="auto-hint" role="status">{t("Colors are saved on disk, but the native reload notification could not be sent. Restart Alacritty to apply.", "配色已保存至磁盘，但无法发送原生重载通知；请重启 Alacritty 应用。")}</p>}
    {managed && status?.liveReload === false && <p className="auto-hint">{t("Alacritty live reload is off. Open a new terminal or restart to apply the saved slot.", "Alacritty 实时重载已关闭。打开新终端或重启后应用已保存槽。")}</p>}
    {managed && (status?.slotBackups?.length??0)>0 && <details className="auto-background">
      <summary>{t("Restore color snapshot backup", "恢复配色快照备份")}</summary>
      <label htmlFor="auto-slot-recovery">{t("Recovery point", "恢复点")}</label>
      <select id="auto-slot-recovery" data-testid="auto-slot-recovery" disabled={locked} value={draft.restoreBackup??""} onChange={event=>{
        const value=event.target.value;
        if(!value){discard();return;}
        void begin(()=>({...blankDraft,restoreBackup:value}));
      }}>
        <option value="">{t("Choose a backup…","选择备份…")}</option>
        {status?.slotBackups.map((path,index)=><option key={path} value={path}>{t("Snapshot backup","快照备份")} {index+1} · {path.split(/[\\/]/).at(-1)}</option>)}
      </select>
      <p className="muted">{t("Save reviews the exact previous palette files. The active system slot remains selected.","保存前审阅精确的旧配色文件，保留当前系统槽。")}</p>
    </details>}
    {managed && <details className="auto-background">
      <summary>{t("Background options", "后台选项")}</summary>
      <label><input type="checkbox" data-testid="auto-tray" checked={status?.allowTray ?? false} disabled={locked||dirty} onChange={event=>void control("auto_set_background",{allowTray:event.target.checked,allowLoginStart:status?.allowLoginStart??false})}/>{t("Keep listening in the native tray after closing the window", "关闭窗口后保留原生托盘监听")}</label>
      <label><input type="checkbox" data-testid="auto-autostart" checked={status?.allowLoginStart ?? false} disabled={locked||dirty} onChange={event=>void control("auto_set_background",{allowTray:status?.allowTray??false,allowLoginStart:event.target.checked})}/>{t("Start this application at login", "登录时启动本应用")}</label>
      <p className="muted">{t("Both are optional and independent. Quit stops listening. To remove the login item, turn it off before uninstalling.", "两者均为独立可选。退出将停止监听；卸载前请关闭自启动项。")}</p>
    </details>}
  </section>;

  const dialog = pending && <dialog ref={dialogRef} className="auto-review" aria-labelledby="auto-review-title" onCancel={event=>{event.preventDefault();void finishReview(false);}}>
    <h2 id="auto-review-title">{pending.plan.kind==="enable"?t("Enable automatic theme","启用自动主题"):pending.plan.kind==="edit"?t("Save color snapshots","保存配色快照"):pending.plan.kind==="restore-slot"?t("Restore color snapshots","恢复配色快照"):t("Disable automatic theme","关闭自动主题")}</h2>
    <p>{pending.plan.backup?t("Review the exact target files and changes. A recovery backup is created before configuration writes.","审阅精确目标文件与变更。写配置前将生成恢复备份。"):t("No terminal file is rewritten. The current colors stay on disk.","不改写终端文件，保留当前磁盘配色。")}</p>
    {pending.plan.kind==="enable" && <p>{pending.plan.rootMetadataReload
      ? t("You explicitly selected compatibility reload. After actual active color changes, the root file's modification timestamp may be refreshed (only while live reload is on). No root contents, identity, permissions or original imports will be rewritten. External file watchers may receive this event.", "你已选择兼容重载。实时重载开启且受管配色实际改变后，会刷新根配置修改时间，不改写内容、身份、权限或原导入文件；其他监听器可能收到该事件。")
      : t("Alacritty 0.15–0.17 may keep the previous import watcher. Fully restart Alacritty once after enabling. System changes thereafter update only the managed active colors; no root file changes.", "Alacritty 0.15–0.17 可能保留旧导入监听。启用后请完整重启 Alacritty 一次。此后系统切换仅更新受管配色文件，不改动根配置。")}</p>}
    {pending.plan.systemMode && <p>{t("System appearance", "系统明暗")}: {labelMode(pending.plan.systemMode,t)}</p>}
    <div className="auto-review-changes">{pending.plan.changes.map(change=><details open key={change.path}>
      <summary><span className="mono" title={change.path}>{change.path}</span></summary>
      <div className="auto-diff"><div><h3>{t("Before","之前")}</h3><pre>{change.before??t("New file","新文件")}</pre></div>
      <div><h3>{t("After","之后")}</h3><pre>{pending.plan.kind === "keep" ? t("Keep this file unchanged; stop managing it.","文件保持不变；解除管理。") : change.after}</pre></div></div>
    </details>)}</div>
    <div className="actions"><button type="button" className="outline" data-testid="auto-cancel" disabled={confirming} onClick={()=>void finishReview(false)}>{t("Cancel", "取消")}</button>
      <button type="button" className="primary" data-testid="auto-confirm" disabled={confirming} onClick={()=>void finishReview(true)}>{t("Confirm changes","确认变更")}</button>
    </div>
  </dialog>;

  return { managed, following, dirty, canSave, saving: operation, previewColors, savedSlotColors, selectedSourcePath, selectedSlot, selectTheme, patchColors, save, discard, panel, dialog, previewSources };
}
