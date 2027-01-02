import {useEffect,useRef,useState} from "react";
import {Activity,ExternalLink,Search,Undo2} from "lucide-react";
import type {Translate} from "./contracts";
import type {ConfigStateDto} from "../types/config";
import {isTauriRuntime} from "../lib/commands";
import {
  adoptFontDoctor,cancelFontDoctor,checkFontDoctor,codePointLabel,nativeError,parseSampleScalar,roleLabel,
  sameRequest,sameScope,stampLabel,undoFontDoctor,validateFontDoctor,
  type FaceIdentity,type FontDoctorReport,type FontFaceReport,type GlyphCoverage,type SourceAccess,type SourceKey,type SourceRequest
} from "../lib/p0-native";
import type {NativePreviewOpening} from "./NativePreviewLab";
import "./p0-tools.css";

interface Props {
  sources:SourceAccess;t:Translate;openNative:(options:NativePreviewOpening)=>void;stageExternal:(fn:()=>Promise<ConfigStateDto>)=>Promise<boolean>;
  reveal:number;
}
type ReportState={data:FontDoctorReport;request:SourceRequest;key:SourceKey;scalar:number|null;profileName:string|null};
type Review={face:FontFaceReport;candidate:FaceIdentity};
type Undo={undoId:string;draftIdentity:string;revision:SourceRequest["revision"];profileId:string|null;role:string};
const reasonLabel=(reason:string,t:Translate)=>({
  uniqueNamedFace:t("Unique named face","唯一匹配字形"),
  automaticStyle:t("Automatic native style request; selected face is a candidate","原生自动样式请求；所选字形为候选"),
  genericAlias:t("Generic family or alias","通用字体族或别名"),
  localizedOrAlias:t("Localized name or alias; exact face unconfirmed","本地化名称或别名；确切字形未确认"),
  styleUnavailable:t("Requested style unavailable","请求样式不可用"),
  variableInstanceUnknown:t("Variable font instance unconfirmed","可变字体实例未确认"),
  duplicateFaces:t("Multiple matching faces","多个同名字形"),
  familyUnavailable:t("Requested family unavailable","请求字体族不可用"),
  fontReadFailed:t("Font could not be read safely","无法安全读取字体"),
  inventoryLimit:t("Font inventory limit reached","字体清单达到限额"),
  fontUnavailable:t("Font unavailable","字体不可用"),
} as Record<string,string>)[reason]??reason;
const statusLabel=(status:FontFaceReport["status"],t:Translate)=>({
  exact:t("Exact face","精确字形"),candidate:t("Candidate","候选字形"),ambiguous:t("Ambiguous","存在歧义"),unknown:t("Unknown","未知"),notInstalled:t("Not installed","未安装")
})[status]??t("Unknown","未知");
const known=(value:boolean|null,t:Translate)=>value===null?t("Unknown","未知"):value?t("Yes","是"):t("No","否");
function glyphText(glyph:GlyphCoverage,t:Translate){
  const state=glyph.state==="present"?t("Present in selected font","所选字体含此字形"):glyph.state==="missing"?t("Missing from selected font","所选字体缺此字形"):t("Unknown","未知");
  return {
    state,builtin:glyph.builtinEligibility==="eligible"?t("Built-in drawing eligible (target versions, not rendering proof)","内建绘制可能适用（目标版本，非渲染证明）"):
      glyph.builtinEligibility==="disabled"?t("Built-in drawing off","内建绘制已关闭"):
      glyph.builtinEligibility==="unknown"?t("Built-in drawing unknown","内建绘制未知"):""
  };
}
function GlyphRow({glyph,t}:{glyph:GlyphCoverage;t:Translate}){
  const value=codePointLabel(glyph.scalar),parsed=parseSampleScalar(value),labels=glyphText(glyph,t);
  return <li className="fd-glyph" data-testid="fd-coverage" data-scalar={value} data-state={glyph.state} data-builtin-eligible={glyph.builtinEligibility}>
    <span className="fd-glyph-display" aria-hidden>{parsed.valid?String.fromCodePoint(glyph.scalar):"—"}</span>
    <code>{value}</code><span className={glyph.state==="present"?"p0-pill good":glyph.state==="missing"?"p0-pill warn":"p0-pill"}>{labels.state}</span>
    {glyph.glyphId!==null&&<small className="muted">{t("Glyph ID","字形 ID")} {glyph.glyphId}</small>}
    {labels.builtin&&<small className="muted">{labels.builtin}</small>}
  </li>;
}
function Identity({face,t}:{face:FaceIdentity;t:Translate}){
  return <dl className="p0-facts fd-identity">
    <div><dt>{t("Family / style","字体族 / 样式")}</dt><dd>{face.family} · {face.style??t("Unknown","未知")}</dd></div>
    <div><dt>{t("Full name","完整名称")}</dt><dd>{face.fullName}</dd></div>
    <div><dt>PostScript</dt><dd>{face.postscriptName??t("Unknown","未知")}</dd></div>
    <div><dt>{t("Collection index","集合索引")}</dt><dd>{face.index}</dd></div>
    <div><dt>{t("Variable font","可变字体")}</dt><dd>{known(face.variable,t)}</dd></div>
    <div><dt>{t("Evidence","证据")}</dt><dd>{face.evidence==="systemDiscoveredFile"?t("System-discovered font file","系统发现字体文件"):face.evidence==="systemDiscoveredMemory"?t("System-discovered memory face","系统发现内存字形"):t("Unknown","未知")}</dd></div>
    {face.fingerprint&&<div><dt>{t("Face fingerprint","字形指纹")}</dt><dd className="mono" title={face.fingerprint}>{face.fingerprint.slice(0,16)}…</dd></div>}
    {face.contentSha256&&<div><dt>{t("Font content SHA-256","字体内容 SHA-256")}</dt><dd className="mono" title={face.contentSha256}>{face.contentSha256.slice(0,16)}…</dd></div>}
  </dl>;
}
function FaceResult({face,t,canAdopt,onReview}:{face:FontFaceReport;t:Translate;canAdopt:boolean;onReview:(candidate:FaceIdentity)=>void}){
  const f=face.requested;
  const origin=f.familyOrigin==="inherited"?t("Inherited","继承"):f.familyOrigin==="default"?t("Native default","原生默认"):t("Explicit","显式");
  const width=face.mono.state==="monospaced"?t("Monospaced sample","样本等宽"):face.mono.state==="proportional"?t("Proportional sample","样本非等宽"):t("Unknown","未知");
  return <details className="fd-face" data-testid="fd-face" data-face={f.role}>
    <summary>
      <div><strong>{roleLabel(f.role,t)}</strong><span className="muted">{f.family} · {f.style??t("Automatic style","自动样式")}</span></div>
      <span className="p0-pill" data-testid="fd-face-status" data-status={face.status}>{statusLabel(face.status,t)}</span>
      <span className="fd-count muted">{face.covered}/{face.checked} · {face.unknown} {t("unknown","未知")}</span>
    </summary>
    <div className="fd-face-body">
      <p>{origin} · {f.styleOrigin==="automatic"?t("Automatic style","自动样式"):t("Explicit style","显式样式")} · {reasonLabel(face.reason,t)}</p>
      {face.selected?<><h4>{t("System face inspected","已检查系统字形")}</h4><Identity face={face.selected} t={t}/></>:<p className="notice">{t("No specific face could be inspected. The configured request is retained.","未能检查特定字形，原配置请求仍保留。")}</p>}
      <h4>{t("Glyph coverage","字形覆盖")}</h4>
      <p className="muted">{face.covered}/{face.checked} {t("known code points present","已知码点覆盖")}; {face.unknown} {t("unknown. Character icons are browser labels, not rendered glyph evidence.","未知。字符图标仅为网页标签，不是原生字形渲染证据。")}</p>
      {!face.coverage.length&&<p className="muted">{t("No coverage evidence returned.","未返回覆盖证据。")}</p>}
      <ul className="fd-coverage">{face.coverage.map(glyph=><GlyphRow glyph={glyph} key={glyph.scalar} t={t}/>)}</ul>
      <h4>{t("Width evidence","字宽证据")}</h4>
      <p>{width} · {t("Font monospace metadata","字体等宽元数据")}: {known(face.mono.metadata,t)} · {t("Units per em","每 em 字体单位")}: {face.mono.unitsPerEm??"—"} · {t("Tolerance (em)","容差 (em)")}: {face.mono.toleranceEm}</p>
      <div className="p0-row fd-advances">{face.mono.advances.map(a=><code key={a.scalar}>{codePointLabel(a.scalar)}: {a.em===null?"—":a.em.toFixed(3)}</code>)}</div>
      <p className="muted">{t("Normalized advances of sampled glyphs do not prove terminal cell widths, combining marks, emoji shaping or the final fallback chain.","样本字形归一化字宽不代表终端网格宽度、组合字符、Emoji 成形或最终替代链。")}</p>
      <h4>{t("Fallback","替代字体")}</h4><p>{t("Final Alacritty fallback face unknown. Inspect the fixed sample in an actual window.","Alacritty 最终替代字体未知，请在真实窗口观察固定样本。")}</p>
      {!!face.candidates.length&&<>
        <h4>{t("Installed candidates","已安装候选字体")}</h4>
        {face.candidates.map(candidate=><div data-testid="fd-candidate" data-candidate-id={candidate.id} data-family={candidate.family} data-style={candidate.style??""} data-face={f.role} key={candidate.id} className="fd-candidate">
          <Identity face={candidate} t={t}/>
          {candidate.adoptable?<button type="button" className="outline" disabled={!canAdopt} data-testid="fd-adopt" onClick={()=>onReview(candidate)}>{t("Review adoption","审阅采用")}</button>:
            <p className="muted">{t("This face cannot be adopted unambiguously into this one role.","无法无歧义地仅为此字形角色采用该候选。")}</p>}
        </div>)}
      </>}
    </div>
  </details>;
}
export function FontDoctor({sources,t,openNative,stageExternal,reveal}:Props){
  const [expanded,setExpanded]=useState(false);
  const [key,setKey]=useState<SourceKey>(sources.preferred??"draft"),[scalar,setScalar]=useState("");
  const [report,setReport]=useState<ReportState|null>(null);
  const [checking,setChecking]=useState(false),[cancelRequested,setCancelRequested]=useState(false),[expired,setExpired]=useState(false);
  const [validationError,setValidationError]=useState<string|null>(null),[error,setError]=useState<string|null>(null),[notice,setNotice]=useState<string|null>(null);
  const [review,setReview]=useState<Review|null>(null),[writing,setWriting]=useState(false),[undo,setUndo]=useState<Undo|null>(null);
  const activeJob=useRef<string|null>(null),mounted=useRef(true),busy=useRef(false),cancelled=useRef(false);
  const sourceRef=useRef(sources);sourceRef.current=sources;
  const reviewDialog=useRef<HTMLDialogElement>(null),opener=useRef<HTMLElement|null>(null),section=useRef<HTMLElement>(null);
  const parsed=parseSampleScalar(scalar);
  const stale=!!report&&(expired||report.key!==key||!parsed.valid||report.scalar!==parsed.value||!sameRequest(report.request,sources.current(report.key)));
  const selectedAvailable=sources.options.some(o=>o.key===key);
  const canAdopt=!!report&&key==="draft"&&!stale&&!checking&&!writing&&!sources.blocked&&sources.writableDraft&&!validationError;
  function undoMatches(point:Undo,request:SourceRequest|null) {
    return !!request&&request.profileId===point.profileId&&JSON.stringify(request.revision)===JSON.stringify(point.revision)&&sourceRef.current.draftIdentity()===point.draftIdentity;
  }
  const canUndo=!!undo&&!checking&&!writing&&!sources.blocked&&sources.writableDraft&&undoMatches(undo,sources.current("draft"));

  useEffect(()=>{mounted.current=true;return()=>{mounted.current=false;cancelled.current=true;
    if(activeJob.current)void cancelFontDoctor(activeJob.current).catch(()=>{});};},[]);
  useEffect(()=>{
    if(!selectedAvailable&&sources.preferred)setKey(sources.preferred);
  },[selectedAvailable,sources.preferred]);
  useEffect(()=>{
    if(reveal>0){setExpanded(true);section.current?.scrollIntoView({block:"nearest"});}
  },[reveal]);
  useEffect(()=>{
    if(!review||!reviewDialog.current)return;
    const d=reviewDialog.current;opener.current=document.activeElement instanceof HTMLElement?document.activeElement:null;
    if(!d.open)d.showModal();
    return()=>{if(d.open)d.close();opener.current?.isConnected&&opener.current.focus();};
  },[review]);
  useEffect(()=>{
    if(!report||stale||!expanded||checking||writing||!isTauriRuntime)return;
    let disposed=false,validating=false;
    async function validate(){
      if(validating||busy.current)return;
      validating=true;
      try{
        const current=sourceRef.current.current(report!.key);
        if(!sameRequest(current,report!.request)){if(!disposed)setExpired(true);return;}
        const valid=await validateFontDoctor(report!.data.reportId,current!);
        if(!disposed){setValidationError(null);if(!valid)setExpired(true);}
      }catch(e){if(!disposed){if(/expired|changed|stale/i.test(String(e)))setExpired(true);else setValidationError(nativeError(e,t));}}
      finally{validating=false;}
    }
    const timer=window.setInterval(()=>void validate(),20000);
    window.addEventListener("focus",validate);
    return()=>{disposed=true;window.clearInterval(timer);window.removeEventListener("focus",validate)};
  },[report,stale,expanded,checking,writing]);
  async function run(){
    if(busy.current||sources.blocked||!parsed.valid||!selectedAvailable)return;
    busy.current=true;cancelled.current=false;setChecking(true);setCancelRequested(false);setExpired(false);setReport(null);setError(null);setNotice(null);setValidationError(null);
    const job=globalThis.crypto?.randomUUID?.()??String(Date.now())+"-"+Math.random().toString(36).slice(2);
    activeJob.current=job;
    const sample=parsed.value;
    try{
      const [request]=await sourceRef.current.prepare([key]);
      if(cancelled.current||!mounted.current)return;
      if(!sameRequest(request,sourceRef.current.current(key)))throw Error(t("The source changed. Check again.","来源已变化，请重新检查。"));
      const data=await checkFontDoctor(request,sample,job);
      if(cancelled.current||!mounted.current||activeJob.current!==job)return;
      if(!sameRequest(request,sourceRef.current.current(key))||!sameScope(data.sourceStamp,request)){
        setNotice(t("The source changed during diagnosis. Check again.","检查期间来源已变化，请重新检查。"));return;
      }
      setReport({data,request,key,scalar:sample,profileName:sourceRef.current.profileName});
    }catch(e){if(mounted.current&&!cancelled.current)setError(nativeError(e,t));}
    finally{activeJob.current=null;busy.current=false;if(mounted.current){setChecking(false);setCancelRequested(false);if(cancelled.current)setNotice(t("Check cancelled or its late result discarded. No configuration changed.","检查已取消或迟到结果已丢弃；未改变配置。"));}}
  }
  async function cancel(){
    cancelled.current=true;setCancelRequested(true);
    if(activeJob.current)try{await cancelFontDoctor(activeJob.current)}catch(e){if(mounted.current)setError(nativeError(e,t));}
  }
  async function adopt(){
    if(busy.current||!review||!report||!canAdopt)return;
    busy.current=true;setWriting(true);setError(null);
    const selected=review.candidate,previous=report,role=review.face.requested.role;
    let receipt:{undoId:string;revision:SourceRequest["revision"]}|null=null;
    try{
      const ok=await stageExternal(async()=>{
        const request=sourceRef.current.current("draft");
        if(!sameRequest(previous.request,request))throw Error(t("Report expired. Recheck before adopting.","报告已过期，请重新检查再采用。"));
        const result=await adoptFontDoctor(previous.data.reportId,selected.id,request!);
        receipt={undoId:result.undoId,revision:result.config.revision};return result.config;
      });
      if(ok&&receipt){
        const saved=receipt as {undoId:string;revision:SourceRequest["revision"]};
        setUndo({...saved,profileId:previous.request.profileId,draftIdentity:sourceRef.current.draftIdentity(),role:roleLabel(role,t)});
        setNotice(t("Candidate staged in the current draft only. Save separately to write files.","候选字形仅加入当前草稿，需单独保存才写文件。"));
        setExpired(true);setReview(null);
      }else{setError(t("Candidate could not be staged. Recheck the configuration.","无法加入候选字形，请重新检查配置。"));setReview(null);}
    }catch(e){setError(nativeError(e,t));setReview(null);}
    finally{busy.current=false;setWriting(false);}
  }
  async function undoAdoption(){
    if(busy.current||!undo||!canUndo)return;
    busy.current=true;setWriting(true);setError(null);
    const pending=undo;
    try{
      const ok=await stageExternal(async()=>{
        const request=sourceRef.current.current("draft");
        if(!undoMatches(pending,request))throw Error(t("The draft changed. Undo is no longer safe.","草稿已改变，不能安全撤销。"));
        return await undoFontDoctor(pending.undoId,request!);
      });
      if(ok){setUndo(null);setExpired(true);setNotice(t("Restored the previous draft face. No file was saved.","已恢复上一个草稿字形，未保存文件。"));}
      else setError(t("Undo could not be verified. Recheck the configuration.","无法确认撤销，请重新检查配置。"));
    }catch(e){setError(nativeError(e,t));}
    finally{busy.current=false;setWriting(false);}
  }
  return <section className="section fd-section" ref={section} aria-labelledby="font-doctor-title">
    <details className="fd-fold" open={expanded} onToggle={e=>setExpanded(e.currentTarget.open)}>
      <summary data-testid="fd-open" className="fd-header">
        <div><h2 id="font-doctor-title"><Activity size={18}/>{t("Font Doctor","字体体检")}</h2><p className="muted">{t("Check the four actual font requests, code points and widths.","检查四种真实字体请求、码点与字宽。")}</p></div>
        {report&&<span className="p0-pill">{stale?t("Stale","已过期"):t("Report","报告")}</span>}
      </summary>
      {expanded&&<div className="fd-content">
        {sources.blocked&&<p className="notice" role="status">{sources.blocked}</p>}
        <p className="muted">{t("Static native font queries are local. An installed face is not proof of a rendered glyph or final font fallback. No fonts are installed or changed.","静态原生字体查询仅在本机执行。字体存在不等于原生渲染或最终替代链；不安装或更改字体。")}</p>
        <div className="p0-form">
          <label>{t("Source","来源")}<select data-testid="fd-source" value={key} disabled={checking||writing||!sources.options.length} onChange={e=>setKey(e.target.value as SourceKey)}>
            {!selectedAvailable&&<option value={key} disabled>{t("Source unavailable","来源不可用")}</option>}
            {sources.options.map(o=><option key={o.key} value={o.key}>{o.label}</option>)}
          </select></label>
          <label>{t("Optional single code point","可选单码点")}<input type="text" data-testid="fd-scalar" value={scalar} disabled={checking||writing} onChange={e=>setScalar(e.target.value)} aria-invalid={!parsed.valid} placeholder="😀 / U+1F600" autoComplete="off"/></label>
          {!parsed.valid&&<p className="error" role="alert">{t("Enter one Unicode scalar or U+hex; controls and multi-character input are not allowed.","请输入一个 Unicode 标量或 U+十六进制；不允许控制字符或多个字符。")}</p>}
        </div>
        <div className="p0-actions">
          <button className="outline" type="button" data-testid="fd-run" disabled={!!sources.blocked||checking||writing||!selectedAvailable||!parsed.valid} onClick={()=>void run()}><Search size={15}/>{checking?t("Checking…","检查中…"):t("Check font faces","检查字形")}</button>
          {checking&&<button type="button" data-testid="fd-cancel" disabled={cancelRequested} onClick={()=>void cancel()}>{cancelRequested?t("Cancelling…","取消中…"):t("Cancel","取消")}</button>}
          <button type="button" className="outline" data-testid="fd-native-preview" disabled={!!sources.blocked||!parsed.valid||!selectedAvailable||writing||checking} onClick={()=>openNative({scene:"font",source:key,scalar})}><ExternalLink size={15}/>{t("Try in Alacritty","在 Alacritty 中试览")}</button>
        </div>
        {error&&<p className="notice error" role="alert" data-testid="fd-error">{error}</p>}
        {notice&&<p className="notice" role="status">{notice}</p>}
        {validationError&&<p className="notice" role="status">{t("Could not revalidate this report. Check again before adoption.","无法复验此报告，采用前请重新检查。")} {validationError}</p>}
        {report&&<div data-testid="fd-report" aria-live="polite">
          <div className="fd-summary">
            <strong>{stampLabel(report.data.sourceStamp,t)}</strong>
            <p>{t("Profile","档案")}: {report.profileName??report.data.sourceStamp.profileId??t("Unregistered configuration","未登记配置")} · {report.data.sourceStamp.revision?.rootIdentity.canonicalPath??t("No saved root","无已保存根配置")}</p>
            <p>{new Date(report.data.checkedAtEpochMs).toLocaleString()} · {report.data.version??t("Native Alacritty version unknown · static font evidence","Alacritty 版本未知 · 静态字体证据")}</p>
            <p>{t("Built-in box drawing","内建线框绘制")}: {known(report.data.builtinBoxDrawing,t)} · {t("Coverage does not account for final fallback or shaping.","覆盖不包含最终替代或字形组合。")}</p>
            {report.data.builtinEvidence==="targetVersionsOnly"&&<p className="muted">{t("Built-in eligibility is source-based for the 0.15.1 / 0.16.1 / 0.17.0 targets, not a live installed-version check.","内建覆盖依据 0.15.1 / 0.16.1 / 0.17.0 目标版本源码，不是已安装版本的实机检查。")}</p>}
            {report.data.inventoryEvidence&&<p className="muted">{t("System inventory evidence","系统字体清单证据")}: {report.data.inventoryEvidence==="familyNamesAndQueriedHandles"?t("Family names and queried handles","字体族名称与已查询句柄"):report.data.inventoryEvidence==="familyNamesAndSystemHandleMetadata"?t("Family names and system handle metadata","字体族名称与系统句柄元数据"):report.data.inventoryEvidence}</p>}
            {report.data.sampleVersion&&<p className="muted">{t("Sample set","样本集")}: {report.data.sampleVersion}</p>}
            {report.scalar!==null&&<p>{t("Requested sample","请求样本")}: {codePointLabel(report.scalar)}</p>}
            {stale&&<p className="notice error" data-testid="fd-stale" role="status">{t("Frozen report is stale. Check again before adopting.","冻结报告已过期，请重新检查再采用。")}</p>}
          </div>
          <div className="fd-results">{report.data.faces.map(face=><FaceResult key={face.requested.role} face={face} t={t} canAdopt={canAdopt} onReview={candidate=>setReview({face,candidate})}/>)}</div>
        </div>}
        {undo&&<div className="notice"><p>{undo.role} · {canUndo?t("Undo the last staged adoption before changing the draft.","更改草稿前，可撤销上一次采用。"):t("The draft no longer matches this undo point.","草稿已不匹配此撤销点。")}</p><button type="button" data-testid="fd-undo" className="outline" disabled={!canUndo} onClick={()=>void undoAdoption()}><Undo2 size={15}/>{t("Undo last adoption","撤销上次采用")}</button></div>}
      </div>}
    </details>
    <dialog ref={reviewDialog} className="p0-dialog" aria-labelledby="font-adopt-title" onCancel={e=>{e.preventDefault();if(!writing)setReview(null);}}>
      <h2 id="font-adopt-title">{t("Review single-face adoption","审阅单字形采用")}</h2>
      {review&&<>
        <p>{roleLabel(review.face.requested.role,t)} · {t("Only this draft face changes. Native validation may refuse an ambiguous or stale candidate; no file is saved.","仅改变此草稿字形。原生验证可拒绝有歧义或已过期的候选；不保存文件。")}</p>
        <dl className="p0-facts"><div><dt>{t("Before","之前")}</dt><dd>{review.face.requested.family} · {review.face.requested.style??t("Automatic style","自动样式")}</dd></div><div><dt>{t("Proposed","拟采用")}</dt><dd>{review.candidate.family} · {review.candidate.style??t("Automatic style","自动样式")}</dd></div></dl><Identity face={review.candidate} t={t}/>
      </>}
      {stale&&<p className="notice error">{t("Report expired. Cancel and check again.","报告已过期，请取消并重新检查。")}</p>}
      <div className="actions"><button type="button" data-testid="fd-adopt-cancel" disabled={writing} onClick={()=>setReview(null)}>{t("Cancel","取消")}</button><button className="primary" type="button" data-testid="fd-adopt-confirm" disabled={!canAdopt||!review} onClick={()=>void adopt()}>{writing?t("Staging…","正在加入草稿…"):t("Adopt into draft","采用到草稿")}</button></div>
    </dialog>
  </section>
}
