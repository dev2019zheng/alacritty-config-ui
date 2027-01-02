import {useEffect,useRef,useState} from "react";
import {ExternalLink,RefreshCw,X} from "lucide-react";
import type {Translate,RuntimeInfo} from "./contracts";
import {isTauriRuntime} from "../lib/commands";
import {
  cancelNativePreview,closeNativePreview,codePointLabel,keyForStamp,nativeError,observeNativePreview,parseSampleScalar,
  prepareNativePreview,previewIsLive,sameRequest,sameScope,stampLabel,startNativePreview,statusNativePreview,
  type NativePreviewPlan,type NativePreviewSession,type PreviewScene,type PreviewScenario,type PreviewSide,
  type SourceAccess,type SourceKey,type SourceRequest
} from "../lib/p0-native";
import "./p0-tools.css";

export interface NativePreviewOpening {scene:PreviewScene;scalar:string;source?:SourceKey}
type Choice=SourceKey|"ab";
type Reviewed={key:SourceKey;request:SourceRequest;plan:NativePreviewPlan;profileName:string|null};
type Confirmed={key:SourceKey;plan:NativePreviewPlan;profileName:string|null};
const sceneNames=(t:Translate):Record<PreviewScene,string>=>({
  colors:t("Color chart","配色样例"),font:t("Font and glyph chart","字体与字形样例"),grid:t("ANSI grid","ANSI 字符网格"),
  cursor:t("Cursor sample","光标样例"),search:t("Search sample","搜索样例")
});
const scenarioNames=(t:Translate):Record<PreviewScenario,string>=>({
  ordinary:t("Bounded ordinary window","受限普通窗口"),
  configuredDimensions:t("Configured dimensions (bounded)","配置尺寸（受限）"),
  configuredMode:t("Configured startup mode (review required)","配置启动模式（需审阅）")
});
const sideLabel=(side:PreviewSide)=>side==="a"?"A":side==="b"?"B":"";
function phaseLabel(s:NativePreviewSession,t:Translate){
  if(s.cleanupPending)return t("Cleanup pending · retry Close","清理待确认 · 重试关闭");
  if(s.phase==="closed")return t("Closed","已关闭");
  if(s.phase==="expired")return t("Expired","已超时");
  if(s.phase==="failed")return t("Failed","失败");
  if(s.windowVerified)return t("Owned native window verified","自有原生窗口已验证");
  if(s.helperReady)return t("Sample helper ready · window unconfirmed","样本已就绪 · 窗口待确认");
  return s.phase==="windowUnconfirmed"?t("Native window unconfirmed","原生窗口待确认"):t("Native process started · waiting for sample","原生进程已发起 · 等待样本");
}
function sceneLabel(scene:PreviewScene,t:Translate){return sceneNames(t)[scene]??scene}
function protectionLabel(value:string,t:Translate){
  const known:Record<string,string>={
    "Title is generated; dynamic title is disabled.":"标题由应用生成，动态标题已关闭。",
    "Root/imports, user shell/env and arbitrary commands are not used.":"不使用根配置及导入、用户 Shell/环境变量或任意命令。",
    "Native default command/Hints and clipboard shortcuts are suppressed; selected text may still update the platform PRIMARY selection.":"原生默认命令/Hints 与剪贴板快捷键已抑制；选择文字仍可能更新平台 PRIMARY 选区。",
    "IPC/OSC 52 and live reload are disabled; no write to source config.":"IPC、OSC 52 和实时重载已关闭；不写入源配置。",
    "Preview is not an OS sandbox; a user-observed result is not an automatic pixel measurement.":"试览不是操作系统沙箱；用户目视结果不是自动像素测量。",
    "Transparent/Buttonless decorations are macOS-only; using Full.":"Transparent/Buttonless 装饰仅支持 macOS，使用 Full。",
    "Configured blur is not supported by this platform; using false.":"该平台不支持配置的模糊效果，关闭模糊。",
    "Blur requested; compositor/window-system effect is not verified.":"已请求模糊；合成器或窗口系统实际效果未确认。",
    "Explicit configured-mode trial: may cover the desktop; Close in the editor ends only this preview.":"显式测试配置的窗口模式，可能覆盖桌面；编辑器中的关闭仅结束此试览。",
    "Window starts Windowed at Normal level; configured fullscreen/always-on-top not used.":"以普通窗口和普通层级启动，不使用配置的全屏或置顶。",
    "Explicit configured-dimensions trial within safe limits.":"在安全限额内显式测试配置尺寸。"
  };
  const dim=/^Bounded sample geometry: (\d+) columns × (\d+) lines\.$/.exec(value);
  return t(value,known[value]??(dim?`受限样本尺寸：${dim[1]} 列 × ${dim[2]} 行。`:"原生防护："+value));
}
function PreviewValues({plan,t}:{plan:NativePreviewPlan;t:Translate}){
  const font=plan.visual.font as {size?:unknown;normal?:{family?:unknown;style?:unknown}}|undefined;
  const colors=plan.visual.colors as {primary?:{background?:unknown;foreground?:unknown}}|undefined;
  const window=plan.visual.window as {opacity?:unknown;startup_mode?:unknown}|undefined;
  const value=(x:unknown)=>typeof x==="number"||typeof x==="string"?String(x):t("Native default / omitted","原生默认 / 未指定");
  return <div className="p0-visual">
    <dl className="p0-facts">
      <div><dt>{t("Font size","字号")}</dt><dd>{value(font?.size)}{typeof font?.size==="number"?" pt":""}</dd></div>
      <div><dt>{t("Normal family","常规字体族")}</dt><dd>{value(font?.normal?.family)}</dd></div>
      <div><dt>{t("Background","背景色")}</dt><dd>{value(colors?.primary?.background)}</dd></div>
      <div><dt>{t("Foreground","前景色")}</dt><dd>{value(colors?.primary?.foreground)}</dd></div>
      <div><dt>{t("Opacity","不透明度")}</dt><dd>{value(window?.opacity)}</dd></div>
      <div><dt>{t("Mode","窗口模式")}</dt><dd>{value(window?.startup_mode)}</dd></div>
    </dl>
    <details className="advanced"><summary>{t("Exact outgoing visual values","精确传出视觉值")}</summary><pre data-testid="npl-plan-values">{JSON.stringify(plan.visual,null,2)}</pre></details>
  </div>
}
export function NativePreviewLab({opening,onClose,sources,runtime,t,onDoctor}:{opening:NativePreviewOpening|null;onClose:()=>void;sources:SourceAccess;runtime:RuntimeInfo|null;t:Translate;onDoctor:()=>void}){
  const [choice,setChoice]=useState<Choice>("draft");
  const [scene,setScene]=useState<PreviewScene>("colors"),[scalar,setScalar]=useState(""),[scenario,setScenario]=useState<PreviewScenario>("ordinary");
  const [review,setReview]=useState<Reviewed[]>([]),[sessions,setSessions]=useState<NativePreviewSession[]>([]);
  const [confirmed,setConfirmed]=useState<Record<string,Confirmed>>({});
  const [operation,setOperation]=useState<"preparing"|"cancelling"|"starting"|"closing"|"observing"|null>(null);
  const [error,setError]=useState<string|null>(null),[notice,setNotice]=useState<string|null>(null);
  const dialog=useRef<HTMLDialogElement>(null),opener=useRef<HTMLElement|null>(null);
  const reviewBody=useRef<HTMLDivElement>(null);
  const mounted=useRef(true),serial=useRef(0),statusSerial=useRef(0),busyRef=useRef(false);
  const reviewRef=useRef<Reviewed[]>([]);reviewRef.current=review;
  const sourceRef=useRef(sources);sourceRef.current=sources;
  const runtimeRef=useRef(runtime);runtimeRef.current=runtime;
  const sessionRef=useRef(sessions);sessionRef.current=sessions;
  const opened=!!opening;
  const available=!!runtime?.executable&&!!runtime.version&&/^(0\.15\.1|0\.16\.1|0\.17\.0)(?:\s|$|\s*\()/.test(runtime.version.replace(/^alacritty\s+/i,""));
  const parsed=parseSampleScalar(scalar);
  const canCompare=sources.options.some(o=>o.key==="saved")&&sources.options.some(o=>o.key==="draft");
  const chosenAvailable=choice==="ab"?canCompare:sources.options.some(o=>o.key===choice);
  const activeCount=sessions.filter(previewIsLive).length;
  const needed=choice==="ab"?2:1;
  const blocked=sources.blocked??(!available?t("Detect a supported Alacritty executable (0.15.1 / 0.16.1 / 0.17.0) first. The appearance model stays available.","请先探测受支持的 Alacritty 可执行文件（0.15.1 / 0.16.1 / 0.17.0）；外观模拟仍可使用。"):null);
  const staleReview=review.some(r=>!sameRequest(r.request,sources.current(r.key))||Date.now()>=r.plan.expiresAt);
  async function refreshStatus(reportError=true){
    const token=++statusSerial.current;
    try {
      const access=sourceRef.current;
      const request=access.current("draft")??access.current("builtin")??null;
      const result=await statusNativePreview(request);
      if(mounted.current&&token===statusSerial.current)setSessions(result);
      return result;
    } catch(e){if(reportError&&mounted.current&&token===statusSerial.current)setError(nativeError(e,t));return null;}
  }
  useEffect(()=>{
    mounted.current=true;
    return ()=>{mounted.current=false;serial.current++;statusSerial.current++;
      for(const item of reviewRef.current)void cancelNativePreview(item.plan.id).catch(()=>{});};
  },[]);
  useEffect(()=>{
    if(!opening)return;
    setChoice(opening.source&&sourceRef.current.options.some(o=>o.key===opening.source)?opening.source:sourceRef.current.preferred??"draft");
    setScene(opening.scene);setScalar(opening.scalar);setScenario("ordinary");setError(null);setNotice(null);
    if(isTauriRuntime)void refreshStatus();
  },[opening]);
  useEffect(()=>{
    const el=dialog.current;
    if(!opened||!el)return;
    opener.current=document.activeElement instanceof HTMLElement?document.activeElement:null;
    if(!el.open)el.showModal();
    return ()=>{if(el.open)el.close();opener.current?.isConnected&&opener.current.focus();};
  },[opened]);
  useEffect(()=>{
    if(!opened||!reviewBody.current)return;
    reviewBody.current.scrollTop=0;
    if(review.length)reviewBody.current.focus({preventScroll:true});
  },[opened,review.length]);
  useEffect(()=>{
    if(!isTauriRuntime||!opened&&!sessions.some(previewIsLive))return;
    let polling=false;
    async function tick(){if(polling||busyRef.current)return;polling=true;try{await refreshStatus(opened)}finally{polling=false;}}
    const interval=window.setInterval(()=>void tick(),1200);
    window.addEventListener("focus",tick);
    return ()=>{window.clearInterval(interval);window.removeEventListener("focus",tick)};
  },[opened,sessions.some(previewIsLive)]);
  useEffect(()=>{
    if(!opened||review.length)return;
    if(!chosenAvailable&&sources.preferred)setChoice(sources.preferred);
  },[opened,chosenAvailable,sources.preferred,review.length]);
  // Lock synchronous clicks; late async responses are cancelled rather than
  // ever starting a different source or leaving a forgotten plan behind.
  async function prepareSelection(which:Choice,side?:PreviewSide,override?:{scene:PreviewScene;scalar:number|null;scenario:PreviewScenario}){
    if(busyRef.current||reviewRef.current.length||!isTauriRuntime)return;
    const token=++serial.current;
    const keys:SourceKey[]=which==="ab"?["saved","draft"]:[which];
    const settings=override??{scene,scalar:parsed.value,scenario};
    busyRef.current=true;setOperation("preparing");setError(null);setNotice(null);
    const plans:Reviewed[]=[];
    try {
      const requests=await sourceRef.current.prepare(keys);
      for(let i=0;i<keys.length;i++){
        if(token!==serial.current||!mounted.current)throw Error(t("Preparation cancelled.","准备已取消。"));
        const req=requests[i];
        if(!sameRequest(req,sourceRef.current.current(keys[i])))throw Error(t("Source changed. Review a fresh plan.","来源已变化，请重新审阅计划。"));
        const plan=await prepareNativePreview(req,settings.scene,settings.scalar,settings.scenario,runtimeRef.current?.executable??null,
          which==="ab"?(i===0?"a":"b"):side??"single");
        plans.push({key:keys[i],request:req,plan,profileName:sourceRef.current.profileName});
        if(!sameScope(plan.stamp,req)||keyForStamp(plan.stamp)!==keys[i])throw Error(t("Native plan source differs from the request.","原生计划来源与请求不一致。"));
        if(token!==serial.current||!mounted.current||!sameRequest(req,sourceRef.current.current(keys[i])))throw Error(t("Preparation cancelled or source changed.","准备已取消或来源已变化。"));
      }
      reviewRef.current=plans;setReview(plans);
    }catch(e){
      await Promise.all(plans.map(r=>cancelNativePreview(r.plan.id).catch(()=>{})));
      if(token===serial.current&&mounted.current)setError(nativeError(e,t));
    }finally{
      busyRef.current=false;if(mounted.current)setOperation(null);
    }
  }
  async function cancelReview(){
    const plans=reviewRef.current;
    if(!plans.length)return;
    if(busyRef.current)return;
    busyRef.current=true;setOperation("cancelling");
    reviewRef.current=[];setReview([]);
    const outcomes=await Promise.allSettled(plans.map(r=>cancelNativePreview(r.plan.id)));
    busyRef.current=false;
    if(mounted.current) {setOperation(null);
      if(outcomes.some(r=>r.status==="rejected"))setError(t("Plan cancellation could not be confirmed; it will expire. No launch was requested.","未能确认计划取消，计划将超时。未请求启动。"));
      else setNotice(t("Plan cancelled. Nothing launched.","计划已取消，未启动窗口。"));
    }
  }
  function cancelPreparation(){
    serial.current++;setOperation("cancelling");setNotice(t("Cancellation requested. Waiting for any prepared plan to be released; nothing launched.","已请求取消，等待释放准备的计划；未启动窗口。"));
  }
  async function launch(){
    if(busyRef.current||!reviewRef.current.length||staleReview||blocked)return;
    busyRef.current=true;setOperation("starting");setError(null);setNotice(null);
    const plans=reviewRef.current.slice(),openedHere:NativePreviewSession[]=[];
    try {
      for(const r of plans){
        const current=sourceRef.current.current(r.key);
        if(!sameRequest(r.request,current))throw Error(t("Plan expired. Prepare again.","计划已过期，请重新准备。"));
        const session=await startNativePreview(r.plan.id,current!);
        openedHere.push(session);
        if(!previewIsLive(session)||session.phase==="failed"||session.cleanupPending||!sameRequest(r.request,sourceRef.current.current(r.key))||!mounted.current)
          throw Error(session.error??t("Launch failed or source changed during launch.","启动失败或启动时来源已变化。"));
        if(!sameScope(session.stamp,current))throw Error(t("Unexpected session source. Closing the newly launched preview.","会话来源不符，正在关闭新试览。"));
        setConfirmed(old=>({...old,[session.id]:{key:r.key,plan:r.plan,profileName:r.profileName}}));
      }
      if(mounted.current)setNotice(plans.length>1?t("Both preview processes requested. Check each window independently.","已请求两个试览进程，请分别确认窗口。"):t("Preview process requested. Check the session status.","已请求试览进程，请查看会话状态。"));
    }catch(e){
      const outcomes=await Promise.allSettled(openedHere.map(s=>closeNativePreview(s.id)));
      if(mounted.current)setError((plans.length>1?t("A/B launch incomplete. ","A/B 启动未完成。"):"")+nativeError(e,t)+
        (outcomes.some(x=>x.status==="rejected")?t(" Cleanup not confirmed; inspect owned sessions."," 未确认清理，请检查自有会话。"):""));
    }finally{
      await Promise.all(plans.map(r=>cancelNativePreview(r.plan.id).catch(()=>{})));
      reviewRef.current=[];if(mounted.current){setReview([]);await refreshStatus();setOperation(null);}busyRef.current=false;
    }
  }
  async function closeDialog(){
    if(operation==="starting"||operation==="closing"||operation==="observing")return;
    if(operation==="preparing")cancelPreparation();
    await cancelReview();
    onClose();
  }
  async function closeSession(session:NativePreviewSession,refresh=false){
    if(busyRef.current)return;
    busyRef.current=true;setOperation("closing");setError(null);
    const saved=confirmed[session.id],key=saved?.key??keyForStamp(session.stamp);
    try {
      await closeNativePreview(session.id);
      const result=await refreshStatus();
      if(!result||result.some(item=>item.id===session.id&&previewIsLive(item))){
        setError(t("Owned preview cleanup is not confirmed. Retry Close before refreshing.","自有试览尚未确认清理，请重试关闭后再刷新。"));return;
      }
    }catch(e){await refreshStatus(false);setError(nativeError(e,t));return;}
    finally{busyRef.current=false;setOperation(null);}
    if(refresh){
      if(!sourceRef.current.options.some(o=>o.key===key)){setError(t("The old preview source is no longer available. Choose a fresh source.","旧试览来源已不可用，请选择新来源。"));return;}
      const old=saved?.plan;
      setChoice(key);
      if(old){setScene(old.scene);setScalar(old.scalar===null?"":codePointLabel(old.scalar));setScenario(old.scenario);}
      await prepareSelection(key,session.side,old?{scene:old.scene,scalar:old.scalar,scenario:old.scenario}:undefined);
    }
  }
  async function observe(sessionId:string){
    if(busyRef.current)return;busyRef.current=true;setOperation("observing");setError(null);
    try{await observeNativePreview(sessionId);await refreshStatus();}
    catch(e){setError(nativeError(e,t));}finally{busyRef.current=false;setOperation(null);}
  }
  return <dialog ref={dialog} className="p0-dialog npl-dialog" aria-labelledby="native-preview-title" onCancel={e=>{e.preventDefault();void closeDialog();}}>
    <div className="p0-title">
      <div><h2 id="native-preview-title">{t("Native Preview Lab","原生试览实验室")}</h2><p className="muted">{t("Try a frozen configuration without saving it.","无需保存即可试用冻结配置。")}</p></div>
      <button type="button" data-testid="npl-close-dialog" aria-label={t("Close preview lab","关闭试览实验室")} onClick={()=>void closeDialog()} disabled={operation==="starting"||operation==="closing"||operation==="observing"}><X size={16}/></button>
    </div>
    <div ref={reviewBody} className="npl-scroll-body" role="region" aria-label={t("Preview details","试览详情")} tabIndex={0}>
    <p className="notice">{t("Independent Alacritty windows use a bounded visual configuration and a bundled sample, not your shell or existing terminal. This is not an OS sandbox; no source configuration is saved.","独立 Alacritty 窗口使用受限视觉配置与随包样本，而非你的 Shell 或已有终端。这不是操作系统沙箱；不会保存源配置。")}</p>
    <div className="p0-row"><span className="muted">{t("Detected runtime","已探测原生程序")}</span><strong>{runtime?.version??t("Not detected","未探测")}</strong></div>
    {blocked&&<p className="notice" role="status">{blocked} <button className="outline" type="button" onClick={()=>{void closeDialog().then(onDoctor)}} disabled={!!operation}>{t("Config Doctor","配置医生")}</button></p>}
    {!review.length&&activeCount+needed>2&&<p className="notice" role="status">{t("At most two previews can run. Close a window before preparing more.","最多同时运行两个试览。请先关闭窗口再准备更多试览。")}</p>}
    {!review.length&&<div className="p0-form">
      <label>{t("Source","来源")}<select data-testid="npl-source" value={choice} disabled={!!operation||!sources.options.length} onChange={e=>setChoice(e.target.value as Choice)}>
        {!chosenAvailable&&<option value={choice} disabled>{t("Source unavailable","来源不可用")}</option>}
        {canCompare&&<option value="ab">{t("A/B · Saved vs draft","A/B · 已保存与草稿")}</option>}
        {sources.options.map(o=><option key={o.key} value={o.key}>{o.label}</option>)}
      </select></label>
      <label>{t("Fixed sample","固定样本")}<select data-testid="npl-scene" value={scene} disabled={!!operation} onChange={e=>setScene(e.target.value as PreviewScene)}>
        {Object.entries(sceneNames(t)).map(([k,v])=><option key={k} value={k}>{v}</option>)}
      </select></label>
      <label>{t("Window scenario","窗口场景")}<select data-testid="npl-scenario" value={scenario} disabled={!!operation} onChange={e=>setScenario(e.target.value as PreviewScenario)}>
        {Object.entries(scenarioNames(t)).map(([k,v])=><option value={k} key={k}>{v}</option>)}
      </select></label>
      <label>{t("Optional single code point","可选单码点")}<input type="text" data-testid="npl-scalar" value={scalar} onChange={e=>setScalar(e.target.value)} disabled={!!operation} aria-invalid={!parsed.valid} placeholder="😀 / U+1F600" autoComplete="off"/></label>
      {!parsed.valid&&<p className="error" role="alert">{t("Enter one Unicode scalar or U+hex; controls and multi-character input are not allowed.","请输入一个 Unicode 标量或 U+十六进制；不允许控制字符或多个字符。")}</p>}
      {scenario!=="ordinary"&&<p className="notice">{t("The native plan must explicitly allow this scenario. It may occupy more screen area; only the owned preview may change.","原生计划必须明确允许该场景。它可能占用较大屏幕空间；仅自有试览窗口可改变。")}</p>}
      <div className="actions">
        {operation==="preparing"&&<button type="button" onClick={cancelPreparation}>{t("Cancel preparation","取消准备")}</button>}
        <button type="button" data-testid="npl-prepare" className="outline" disabled={!!blocked||!!operation||!chosenAvailable||!parsed.valid||activeCount+needed>2} onClick={()=>void prepareSelection(choice)}><ExternalLink size={15}/>{operation==="preparing"?t("Preparing…","准备中…"):t("Review native launch","审阅原生启动")}</button>
      </div>
    </div>}
    {!!review.length&&<section className="p0-review" aria-label={t("Frozen launch review","冻结启动审阅")} data-testid="npl-review">
      <h3>{t("Confirm isolated preview","确认隔离试览")}</h3>
      <div className={review.length>1?"p0-compare":""}>
        {review.map(r=><article key={r.plan.id} className="p0-card" data-side={r.plan.side} data-testid="npl-plan">
          <header><strong>{sideLabel(r.plan.side)&&sideLabel(r.plan.side)+" · "}{stampLabel(r.plan.stamp,t)}</strong></header>
          <p><strong>{t("Profile","档案")}:</strong> {r.profileName??r.plan.stamp.profileId??t("Unregistered configuration","未登记配置")}</p>
          <p className="mono">{r.plan.stamp.revision?.rootIdentity.canonicalPath??t("No saved root","无已保存根配置")}</p>
          <p className="mono" title={r.plan.executable}>{r.plan.executable}</p>
          <p>{r.plan.version} · {r.plan.platform} · {sceneLabel(r.plan.scene,t)}{r.plan.scalar!==null?" · "+codePointLabel(r.plan.scalar):""}</p>
          <p className="muted">{r.plan.title} · {t("Expires","到期")} {new Date(r.plan.expiresAt).toLocaleTimeString()}</p>
          <PreviewValues plan={r.plan} t={t}/>
          <h4>{t("Forced protections and omitted fields","强制防护与忽略字段")}</h4>
          <ul className="p0-warnings">{r.plan.forced.map((warning,i)=><li key={i}>{protectionLabel(warning,t)}</li>)}</ul>
        </article>)}
      </div>
    </section>}
    {error&&<p role="alert" className="notice error" data-testid="npl-error">{error}</p>}
    {notice&&<p className="notice" role="status">{notice}</p>}
    <section className="p0-sessions" aria-label={t("Owned preview sessions","自有试览会话")}>
      <div className="p0-row"><h3>{t("Owned sessions","自有会话")}</h3><span className="status" data-testid="npl-active-count">{activeCount}/2</span></div>
      {!sessions.length&&<p className="muted">{t("No owned sessions. Preparing a plan will not launch anything.","暂无自有会话。准备计划不会启动任何程序。")}</p>}
      {sessions.map(session=>{
        const entry=confirmed[session.id],current=sources.current(entry?.key??keyForStamp(session.stamp));
        const stale=session.stale||!sameScope(session.stamp,current);
        return <article key={session.id} data-testid="npl-session" data-session-id={session.id} data-side={session.side} data-phase={session.phase} data-stale={stale} data-cleanup-pending={!!session.cleanupPending} className="p0-card">
          <div className="p0-row"><strong data-testid="npl-session-source">{sideLabel(session.side)&&sideLabel(session.side)+" · "}{stampLabel(session.stamp,t)}</strong><span data-testid="npl-session-phase" data-phase={session.phase} className="p0-pill">{phaseLabel(session,t)}</span></div>
          <div className="mono p0-session-title" data-testid="npl-session-title">{session.title}</div>
          <p className="muted">{t("Profile","档案")}: {entry?.profileName??session.stamp.profileId??t("Unregistered configuration","未登记配置")} · {session.stamp.revision?.rootIdentity.canonicalPath??t("No saved root","无已保存根配置")}</p>
          <p className="muted">{session.version} · {session.platform} · PID <span data-testid="npl-session-pid">{session.pid??"—"}</span> · {t("Started","启动于")} {new Date(session.startedAt).toLocaleTimeString()} · {t("Expires","到期")} {new Date(session.expiresAt).toLocaleTimeString()}</p>
          {stale&&previewIsLive(session)&&<p className="notice" data-testid="npl-session-stale" role="status">{t("Frozen source is stale. Refresh to review a new preview.","冻结来源已过期，请刷新并审阅新试览。")}</p>}
          {session.cleanupPending&&<p className="notice error" role="status">{t("The owned process or temporary resources have not been confirmed cleaned. This session still occupies capacity; retry Close.","尚未确认清理自有进程或临时资源，此会话仍占用名额；请重试关闭。")}</p>}
          {session.error&&<p className="error">{nativeError(session.error,t)}</p>}
          {entry&&<PreviewValues plan={entry.plan} t={t}/>}
          {session.userObserved&&<p className="muted">{t("Window observed by you (not measured rendering).","你已目视窗口（非自动测量渲染）。")}</p>}
          {previewIsLive(session)&&<div className="p0-actions">
            {!session.userObserved&&<button type="button" data-testid="npl-session-observe" className="outline" disabled={!!operation||!session.helperReady||stale||session.cleanupPending} onClick={()=>void observe(session.id)}>{t("I can see the window","我已看到窗口")}</button>}
            <button type="button" data-testid="npl-session-refresh" className="outline" disabled={!!operation||!!review.length||!!blocked||session.cleanupPending} onClick={()=>void closeSession(session,true)}><RefreshCw size={14}/>{t("Refresh","刷新")}</button>
            <button type="button" data-testid="npl-session-close" className="outline" disabled={!!operation} onClick={()=>void closeSession(session)}>{session.cleanupPending?t("Retry Close","重试关闭"):t("Close window","关闭窗口")}</button>
          </div>}
        </article>;
      })}
    </section>
    <p className="muted">{t("At most two owned previews; five-minute sessions. A hidden editor dialog does not mean the windows are closed. The app cleans up its own previews on exit only.","最多两个自有试览；会话最长五分钟。关闭编辑器对话框并不关闭窗口。应用退出时仅清理自己的试览。")}</p>
    </div>
    {!!review.length&&<footer className="npl-review-footer">
      {staleReview&&<p className="notice error" role="status">{t("The plan is stale or expired. Cancel it and prepare again.","计划已过期，请取消并重新准备。")}</p>}
      <p>{t("I understand these independent windows use temporary visual files. Native text selection may still affect the platform PRIMARY selection. Save remains separate.","我知悉独立窗口使用临时视觉文件。原生文字选择仍可能影响平台 PRIMARY 选区。保存仍为独立操作。")}</p>
      <div className="actions"><button type="button" data-testid="npl-cancel-plan" disabled={!!operation} onClick={()=>void cancelReview()}>{t("Cancel plan","取消计划")}</button>
        <button type="button" className="primary" data-testid="npl-confirm" disabled={!!operation||staleReview||!!blocked} onClick={()=>void launch()}>{operation==="starting"?t("Starting…","启动中…"):review.length>1?t("Start both previews","启动双试览"):t("Start preview","启动试览")}</button></div>
    </footer>}
  </dialog>
}
