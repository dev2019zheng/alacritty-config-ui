import {useEffect,useRef,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {open} from "@tauri-apps/plugin-dialog";
import {Activity,ChevronDown,FolderOpen,Search} from "lucide-react";
import type {ConfigStateDto} from "../types/config";
import type {RuntimeInfo,Translate} from "./contracts";
import {isTauriRuntime} from "../lib/commands";
import "./doctor.css";

type Severity="error"|"warning"|"info";
type Revision=Record<string,unknown>;
interface Diagnostic{code:string;severity:Severity;file:string;span:{line:number;column:number}|null;fieldPath:string|null;relatedSources:string[];fixability:string;sourceKind:string}
interface SourceStamp{path:string;canonicalPath:string;hash:string|null;errorKind:string|null}
interface Report{stamps:SourceStamp[];root:string|null;sourceKind:string;status:string;version:string|null;platform:string;diagnostics:Diagnostic[];sources:{file:string;parent:string|null;depth:number;status:string}[];fields:{fieldPath:string;files:string[];status:string}[]}
interface ScanResponse{report:Report;revision:Revision|null}
interface FixPreview{token:number;file:string;before:string;after:string}
interface MigrationResponse{token:number;preview:{files:{source:string;destination:string;before:string;after:string}[];version:string;warnings:string[];root:string}}
interface Props{config:ConfigStateDto|null;runtime:RuntimeInfo|null;busy:boolean;t:Translate;flushDraft:()=>Promise<boolean>;stageFix:(token:number)=>Promise<boolean>;openMigrated:(path:string)=>Promise<boolean>;initialPath?:string|null;scopeKey?:string;onFontDoctor?:()=>void}
const explanation:Record<string,[string,string,string,string]>={
  toml11:["TOML 1.0 compatibility difference","TOML 1.0 兼容性差异","This syntax passes the current parser but not the older TOML 1.0 parser. Some 0.16 distribution builds support newer syntax; verify the actual binary.","当前解析器接受此语法，但旧版 TOML 1.0 解析器不支持；部分 0.16 发行包支持新语法，请以实际二进制为准。"],
  syntax:["TOML syntax error","TOML 语法错误","Correct the indicated source before reloading.","修正所示源文件后重新读取。"],
  missing:["Missing configuration or import","配置或导入文件缺失","Locate the intended file or choose another configuration.","定位原文件或选择其他配置。"],
  unreadable:["Source cannot be read","无法读取源文件","Check access permissions; do not overwrite the source.","检查访问权限；不要覆盖源文件。"],
  invalidSource:["Source is not a bounded UTF-8 file","源文件并非限额内的 UTF-8 普通文件","Inspect file format and size.","检查文件格式与大小。"],
  quota:["Scan limit reached","扫描达到限额","Only part of the graph could be checked.","仅完成部分配置图检查。"],
  depthLimit:["Native import depth exceeded","超过原生导入深度","Alacritty supports five levels below root. This branch is not loaded.","Alacritty 根文件以下最多五层；此分支不会加载。"],
  cycle:["Import cycle","导入循环","Break the cycle manually; the report is incomplete.","手动解除循环；当前报告不完整。"],
  readOnly:["Protected or read-only source","受保护或只读源","Inspect or create a separate copy; do not change permissions automatically.","检查或创建独立副本；不会自动更改权限。"],
  symlink:["Symbolic link source","符号链接源","Inspect its actual target; avoid unsafe writes.","检查实际目标；避免不安全的写入。"],
  invalidImport:["Invalid import entry","无效导入项","Use an array of configuration path strings.","使用配置路径字符串数组。"],
  legacy:["Deprecated top-level setting","已弃用的顶层设置","Review the current Alacritty configuration reference.","查阅当前 Alacritty 配置手册。"],
  legacyReload:["Deprecated live reload key","已弃用的实时重载键","Move it to general.live_config_reload only when precedence is unambiguous.","仅在优先级无歧义时移至 general.live_config_reload。"],
  legacyYaml:["Legacy YAML source","旧 YAML 配置","Preview migration into an independent directory.","预览迁移到独立目录。"],
  override:["Later source overrides this value","后续源覆盖该值","This is normal precedence, not necessarily a problem.","这是正常优先级规则，不一定有问题。"],
  unknownVersion:["Version unknown or outside verified scope","版本未知或超出验证范围","Static rules have limited coverage; detect a supported version for precise checks.","静态规则覆盖有限；请探测受支持版本以获得更准确的检查。"],
  notEditable:["Not edited by this UI","当前 UI 不编辑此字段","The source value is preserved. This may be a valid native field.","原值将保留；可能是合法的原生字段。"],
  unknownField:["Field outside known rule coverage","字段超出已知规则范围","Check the native manual. The field is not removed.","查阅原生手册；不会删除字段。"],
  type:["Unexpected value type","值类型不符","Check the native field's type in the source.","检查源文件中该原生字段的类型。"],
  range:["Value outside documented range","值超出已知范围","Review the range before manually editing.","手动编辑前核对取值范围。"],
  color:["Invalid color format","颜色格式无效","Use the documented RGB or cell-color format for this setting.","使用该设置支持的 RGB 或单元格颜色格式。"],
  enum:["Unrecognized setting value","未识别的设置值","Check the supported setting values.","核对支持的设置值。"],
  platform:["Platform or version restriction","平台或版本限制","This setting may not be supported in the detected environment.","当前探测环境可能不支持此设置。"],
  compositor:["Compositor support not verified","合成器支持未确认","Blur depends on the actual compositor.","模糊效果取决于实际合成器。"],
  newWindow:["Applies to new windows","应用于新窗口","Existing windows may not reflect startup dimensions.","已有窗口可能不反映启动尺寸。"],
  version:["Unsupported in this Alacritty version","当前 Alacritty 版本不支持","Wheel mouse bindings require 0.17 or later.","滚轮鼠标绑定需要 0.17 或更新版本。"],
};
const errorTranslations:Record<string,string>={
  "Doctor operation could not be completed safely. Check the configuration and try again.":"无法安全完成操作，请检查配置后重试。",
  "Report expired. Recheck the configuration.":"报告已过期，请重新检查配置。",
  "Fix expired or a source is no longer writable. Recheck the configuration.":"修复已过期或源文件无法写入，请重新检查配置。",
  "Root is not safely writable":"根文件无法安全写入。",
  "Fix is not unambiguous for this configuration":"配置存在歧义，无法提供安全修复。",
  "Alacritty CLI cancelled, timed out, or exceeded output limit":"Alacritty CLI 已取消、超时或输出达到限额。",
  "Cannot start selected Alacritty CLI":"无法启动选定的 Alacritty CLI。",
  "Alacritty CLI rejected the isolated source; no files changed":"Alacritty CLI 拒绝暂存源文件，原文件未修改。",
  "Migration requires a verified Alacritty 0.15.1, 0.16.1 or 0.17.0 executable":"迁移需要 Alacritty 0.15.1、0.16.1 或 0.17.0。",
  "Import graph exceeds migration limits":"导入图超出迁移限额。",
  "Migration graph exceeds size limit":"迁移图超出大小限额。",
  "Migration output exceeds size limit":"迁移输出超出大小限额。",
  "Cyclic import graph cannot be safely migrated":"导入图存在循环，无法安全迁移。",
  "Both legacy and modern setting are present; migration is ambiguous":"新旧键同时存在，迁移有歧义。",
  "Legacy and modern setting are both present across imports; migrate precedence manually":"多个导入中同时存在新旧键，需要手动处理优先级。",
  "Both legacy and general import are present; migration is ambiguous":"新旧 import 同时存在，迁移有歧义。",
  "Output directory already exists or is inaccessible":"输出目录已存在或无法访问。",
  "Output parent must exist":"输出父目录必须存在。",
  "Choose a new output directory":"选择一个新输出目录。",
  "Output directory is protected":"输出目录受保护。",
  "Source changed; prepare another migration":"源文件已变更，请重新准备迁移。",
  "Cannot atomically publish new directory without overwriting existing files":"无法在不覆盖已有文件的情况下发布新目录。",
  "Published copy was externally modified; inspect the new directory":"新副本被外部修改，请检查新目录。",
  "Published graph was externally modified; inspect the new directory":"新配置图被外部修改，请检查新目录。",
  "Converted configuration differs from expected semantic source":"转换结果与预期源文件语义不符。",
};
function localizedError(error:unknown,t:Translate){const raw=String(error instanceof Error?error.message:error);return t(raw,errorTranslations[raw]??raw);}
const severityLabel=(s:string,t:Translate)=>s==="error"?t("Error","错误"):s==="warning"?t("Warning","警告"):t("Info","信息");
const statusLabel=(s:string,t:Translate)=>({complete:t("Static check complete","静态检查完成"),partial:t("Partial check · unresolved sources","部分检查 · 有未解决来源"),cancelled:t("Cancelled","已取消"),noRoot:t("No configuration selected","未选择配置"),loaded:t("Loaded by static model","静态模型已读取"),missing:t("Missing","缺失"),invalid:t("Invalid","无效"),unreadable:t("Unreadable","不可读取"),depthLimit:t("Depth limit","深度限制"),cycle:t("Cycle","循环"),limit:t("Limit","限额"),legacyYaml:t("Legacy YAML","旧 YAML"),lastWins:t("Later source wins","后续源优先"),concatenated:t("Arrays concatenate","数组拼接")} as Record<string,string>)[s]??s;
const job=()=>globalThis.crypto?.randomUUID?.()??`${Date.now()}-${Math.random()}`;
export const applyDoctorFix=(token:number)=>invoke<ConfigStateDto>("doctor_apply_fix",{token});
export function ConfigDoctor({config,runtime,busy,t,flushDraft,stageFix,openMigrated,initialPath,scopeKey,onFontDoctor}:Props){
  const [path,setPath]=useState<string|null>(initialPath??null),[result,setResult]=useState<ScanResponse|null>(null),[expired,setExpired]=useState(false),[cancelled,setCancelled]=useState(false),[loading,setLoading]=useState(false),[error,setError]=useState<string|null>(null);
  const [severity,setSeverity]=useState("all"),[file,setFile]=useState("all"),[fix,setFix]=useState<FixPreview|null>(null),[migration,setMigration]=useState<MigrationResponse|null>(null),[target,setTarget]=useState(""),[saved,setSaved]=useState<string|null>(null),[writing,setWriting]=useState(false);
  const activeJob=useRef<string|null>(null),activeScope=useRef(""),mounted=useRef(true),fixDialog=useRef<HTMLDialogElement>(null),migrationDialog=useRef<HTMLDialogElement>(null),startedScope=useRef("");
  const fingerprint=JSON.stringify([scopeKey,config?.rootPath,config?.merged,config?.dirty,config?.basePath,config?.activeThemePath,path,runtime?.version,runtime?.platform]);
  activeScope.current=fingerprint;
  const stale=!!result&&(expired||startedScope.current!==fingerprint);
  const current=(id:string,scope:string)=>mounted.current&&activeJob.current===id&&activeScope.current===scope;
  useEffect(()=>{mounted.current=true;return()=>{mounted.current=false;if(activeJob.current)void invoke("doctor_cancel",{jobId:activeJob.current}).catch(()=>{});};},[]);
  useEffect(()=>{if(initialPath)setPath(initialPath);},[initialPath]);
  useEffect(()=>{if(!result||stale||!isTauriRuntime)return;let disposed=false;let outstanding=false;
    const check=async()=>{if(outstanding)return;outstanding=true;try{const valid=await invoke<boolean>("doctor_validate_report",{revision:result.revision,stamps:result.report.stamps});if(!valid&&!disposed)setExpired(true);}catch{if(!disposed)setExpired(true);}finally{outstanding=false;}};
    void check();const timer=window.setInterval(check,3000);window.addEventListener("focus",check);return()=>{disposed=true;window.clearInterval(timer);window.removeEventListener("focus",check);};
  },[result,stale]);
  useEffect(()=>{const token=fix?.token;return()=>{if(token!==undefined)void invoke("doctor_discard_fix",{token}).catch(()=>{});};},[fix?.token]);
  useEffect(()=>{const token=migration?.token;return()=>{if(token!==undefined)void invoke("doctor_discard_migration",{token}).catch(()=>{});};},[migration?.token]);
  useEffect(()=>{if(fix&&!fixDialog.current?.open)fixDialog.current?.showModal();else if(!fix&&fixDialog.current?.open)fixDialog.current.close();},[fix]);
  useEffect(()=>{if(migration&&!migrationDialog.current?.open)migrationDialog.current?.showModal();else if(!migration&&migrationDialog.current?.open)migrationDialog.current.close();},[migration]);
  function cancel(){const id=activeJob.current;if(!id)return;activeJob.current=null;setLoading(false);setCancelled(true);void invoke("doctor_cancel",{jobId:id}).catch(()=>{});}
  async function chooseFile(yamlOnly=false){try{const p=await open({multiple:false,directory:false,filters:[{name:t("Configuration","配置"),extensions:yamlOnly?["yml","yaml"]:["toml","yml","yaml"]}]});if(typeof p==="string"){setPath(p);setSaved(null);setCancelled(false);}}catch(e){setError(localizedError(e,t));}}
  async function scan(){if(!isTauriRuntime){setError(t("Doctor requires the desktop app.","Doctor 需要桌面应用。"));return;}
    setLoading(true);setError(null);setResult(null);setExpired(false);setCancelled(false);setFile("all");const id=job();let scope=fingerprint;activeJob.current=id;
    try{if(!path&&config&&!(await flushDraft()))throw Error(t("Could not prepare the current draft.","无法准备当前草稿。"));
      if(activeJob.current!==id)return;scope=activeScope.current;const response=await invoke<ScanResponse>("doctor_scan",{jobId:id,path,version:runtime?.version??null,platform:runtime?.platform??"Unknown"});
      if(current(id,scope)){startedScope.current=scope;setResult(response);}}
    catch(e){if(current(id,scope))setError(localizedError(e,t));}finally{if(activeJob.current===id){activeJob.current=null;setLoading(false);}}
  }
  async function previewFix(){if(!result?.revision||stale)return;setWriting(true);setError(null);try{setFix(await invoke<FixPreview>("doctor_prepare_fix",{revision:result.revision,version:runtime?.version??null,platform:runtime?.platform??"Unknown"}));}catch(e){setError(localizedError(e,t));}finally{setWriting(false);}}
  function closeFix(){if(fix)void invoke("doctor_discard_fix",{token:fix.token}).catch(()=>{});setFix(null);}
  async function acceptFix(){if(!fix||stale)return;setWriting(true);setError(null);try{if(await stageFix(fix.token)){setFix(null);setResult(null);}else{setError(t("Fix could not be staged. Recheck the configuration.","无法加入草稿，请重新检查配置。"));setFix(null);}}catch(e){setError(localizedError(e,t));setFix(null);}finally{setWriting(false);}}
  async function prepareMigration(){if(!path||!runtime?.executable)return;const id=job(),scope=fingerprint;activeJob.current=id;setLoading(true);setError(null);setSaved(null);setCancelled(false);
    try{const response=await invoke<MigrationResponse>("doctor_prepare_migration",{jobId:id,path,executable:runtime.executable});if(current(id,scope)&&!response.preview.files.length)throw Error(t("Migration returned no files.","迁移未返回文件。"));if(current(id,scope)){setMigration(response);setTarget("");}else void invoke("doctor_discard_migration",{token:response.token}).catch(()=>{});}
    catch(e){if(current(id,scope))setError(localizedError(e,t));}finally{if(activeJob.current===id){activeJob.current=null;setLoading(false);}}
  }
  function closeMigration(){if(migration)void invoke("doctor_discard_migration",{token:migration.token}).catch(()=>{});setMigration(null);}
  async function saveMigration(){if(!migration||!target.trim())return;setWriting(true);setError(null);try{const root=await invoke<string>("doctor_save_migration",{token:migration.token,target:target.trim()});setMigration(null);setSaved(root);}catch(e){setError(localizedError(e,t));}finally{setWriting(false);}}
  const report=result?.report;const rows=report?.diagnostics.filter(d=>(severity==="all"||d.severity===severity)&&(file==="all"||d.file===file))??[];
  const blocked=busy||loading||writing;
  return <section className="section doctor" aria-labelledby="doctor-title">
    <div className="doctor-heading"><div><h2 id="doctor-title"><Activity size={18}/>{t("Config Doctor","配置医生")}</h2><p className="muted">{t("Read-only checks of known Alacritty rules; not a full schema validator.","只读检查已知 Alacritty 规则；并非完整验证器。")}</p></div><button data-testid="doctor-scan" className="outline" disabled={blocked} onClick={()=>void scan()}><Search size={16}/>{loading?t("Checking…","检查中…"):t("Check configuration","检查配置")}</button></div>
    <div className="doctor-source"><span className="mono" title={path||config?.rootPath||undefined}>{path||config?.rootPath||t("No root selected","未选择根配置")}</span><div className="control"><button className="outline" disabled={blocked} onClick={()=>void chooseFile()}><FolderOpen size={15}/>{t("Inspect file","检查文件")}</button>{path&&<button disabled={blocked} onClick={()=>setPath(null)}>{t("Current draft","当前草稿")}</button>}</div></div>
    <p className="muted">{runtime?.version??t("Version unknown","版本未知")} · {runtime?.platform??t("Platform unknown","平台未知")} · {path?t("Disk file","磁盘文件"):t("Editor draft","编辑器草稿")}</p>
    {loading&&<button className="outline" onClick={cancel}>{t("Cancel operation","取消操作")}</button>}{cancelled&&<p className="notice" role="status">{t("Operation cancelled. No configuration was changed.","已取消操作，未修改配置。")}</p>}
    {error&&<p role="alert" className="error">{error}</p>}
    {report&&<div data-testid="doctor-diagnostics" aria-live="polite">
      <p className="notice">{stale?t("Report expired. Check again.","报告已过期，请重新检查。"):statusLabel(report.status,t)} · {report.diagnostics.filter(d=>d.severity==="error").length} {t("errors","错误")} · {report.diagnostics.filter(d=>d.severity==="warning").length} {t("warnings","警告")}</p>
      <div className="doctor-filters"><label>{t("Severity","严重程度")} <select data-testid="doctor-severity" value={severity} onChange={e=>setSeverity(e.target.value)}><option value="all">{t("All","全部")}</option>{["error","warning","info"].map(s=><option key={s} value={s}>{severityLabel(s,t)}</option>)}</select></label><label>{t("Source","来源")} <select value={file} onChange={e=>setFile(e.target.value)}><option value="all">{t("All files","所有文件")}</option>{[...new Set(report.diagnostics.map(d=>d.file))].map(f=><option key={f} value={f}>{f.split(/[\\/]/).pop()}</option>)}</select></label></div>
      {!rows.length&&<p className="muted">{t("No findings in this filter. Other native settings are not guaranteed valid.","此筛选无发现；不代表所有原生配置均有效。")}</p>}
      {rows.map((d,i)=>{const e=explanation[d.code]??[d.code,d.code,t("Review source.","检查源文件。"),t("Review source.","检查源文件。")];return <details className="doctor-item" key={`${d.code}-${d.file}-${i}`} data-testid="doctor-diagnostic" data-code={d.code}>
        <summary><span className={`doctor-severity ${d.severity}`}>{severityLabel(d.severity,t)}</span><strong>{t(e[0],e[1])}</strong><small>{d.fieldPath??d.file.split(/[\\/]/).pop()}{d.span?`:${d.span.line}:${d.span.column}`:""}</small><ChevronDown aria-hidden="true" size={16} className="doctor-disclosure"/></summary>
        <div className="doctor-item-body"><code title={d.file}>{d.file}</code><p className="muted">{d.span?t(`Line ${d.span.line}, column ${d.span.column}`,`第 ${d.span.line} 行 / ${d.span.column} 列`):t("Exact position unknown","精确位置未知")}</p><p>{t(e[2],e[3])}</p>{d.relatedSources.map((p,index)=><code key={`${index}-${p}`}>{p}</code>)}{d.fieldPath?.startsWith("font.")&&onFontDoctor&&<button data-testid="doctor-open-font" className="outline" disabled={blocked} onClick={onFontDoctor}>{t("Open Font Doctor","打开字体体检")}</button>}{d.fixability==="preview"&&<button data-testid="doctor-fix-preview" className="outline" disabled={stale||blocked} onClick={()=>void previewFix()}>{t("Preview safe fix","预览安全修复")}</button>}</div>
      </details>;})}
      <details className="advanced"><summary>{t("Import provenance","导入来源链")} ({report.sources.length})</summary><div className="advanced-body">{report.sources.map((s,i)=><div className="doctor-source-record" key={i}><code>{s.depth} · {s.file}</code><small className="muted">{statusLabel(s.status,t)}{s.parent&&` · ${s.parent}`}</small></div>)}</div></details>
      <details className="advanced"><summary>{t("Field source order","字段来源顺序")} ({report.fields.length})</summary><p className="muted">{t("Computed from source files, not verified running values. Use runtime comparison below for IPC evidence.","依据源文件计算，并非已经验证的运行值。运行对比请使用下方 IPC 功能。")}</p><div className="advanced-body">{report.fields.map(f=><div className="doctor-source-record" key={f.fieldPath}><strong>{f.fieldPath} · {statusLabel(f.status,t)}</strong>{f.files.map((p,i)=><code key={i}>{i+1}. {p}</code>)}</div>)}</div></details>
    </div>}
    <details className="advanced"><summary>{t("Migrate legacy YAML","迁移旧 YAML")}</summary><div className="advanced-body"><p className="muted">{t("Runs the detected Alacritty CLI only on private temporary copies. Original files remain untouched.","仅使用已探测的 Alacritty CLI 处理私有临时副本，原件不变。")}</p><div className="control"><button className="outline" disabled={blocked} onClick={()=>void chooseFile(true)}>{t("Choose YAML","选择 YAML")}</button><button data-testid="doctor-migrate-preview" className="outline" disabled={blocked||!path?.match(/\.ya?ml$/i)||!runtime?.executable} onClick={()=>void prepareMigration()}>{t("Preview migration","预览迁移")}</button></div>{!runtime?.executable&&<p className="muted">{t("Detect a real Alacritty executable first.","请先探测实际 Alacritty 可执行文件。")}</p>}{saved&&<div className="notice"><code>{saved}</code><p>{t("New copy verified. It has not been opened.","新副本已验证，尚未打开。")}</p><button className="outline" disabled={busy} onClick={()=>void openMigrated(saved)}>{t("Open migrated copy","打开迁移副本")}</button></div>}</div></details>
    <dialog ref={fixDialog} aria-labelledby="doctor-fix-title" onCancel={e=>{if(writing)e.preventDefault();else closeFix();}}><h2 id="doctor-fix-title">{t("Review safe fix","检查安全修复")}</h2>{fix&&<><code>{fix.file}</code><pre>{fix.before}{"\n↓\n"}{fix.after}</pre>{stale&&<p role="status" className="notice">{t("Report expired. Cancel and recheck.","报告已过期，请取消后重新检查。")}</p>}<p>{t("Acceptance changes the draft only. Save is required to write the file.","接受后只改变草稿；需要点击保存才写入文件。")}</p></>}<div className="actions"><button data-testid="doctor-fix-cancel" onClick={closeFix}>{t("Cancel","取消")}</button><button data-testid="doctor-fix-apply" className="primary" disabled={!fix||writing||stale||busy} onClick={()=>void acceptFix()}>{t("Apply to draft","加入草稿")}</button></div></dialog>
    <dialog ref={migrationDialog} aria-labelledby="doctor-migrate-title" onCancel={e=>{if(writing)e.preventDefault();else closeMigration();}}><h2 id="doctor-migrate-title">{t("Review migration","检查迁移")}</h2>{migration&&<><p>{t("YAML comments, anchors and nulls may be lost. Imports are remapped. Review sensitive values locally; no settings will be applied automatically.","YAML 注释、锚点和 null 可能丢失，导入路径将重新映射。请在本地检查敏感值；不会自动应用配置。")}</p><p>Alacritty {migration.preview.version} · {migration.preview.files.length} {t("files","个文件")}</p>{migration.preview.files.map(f=><details className="advanced" key={f.destination}><summary>{f.source.split(/[\\/]/).pop()} → {f.destination}</summary><code>{f.source}</code><p>{t("Source","原始内容")}</p><pre>{f.before}</pre><p>{t("Migrated TOML","迁移后的 TOML")}</p><pre>{f.after}</pre></details>)}<label>{t("New directory (absolute path; must not exist)","新目录（绝对路径，必须不存在）")}<input type="text" value={target} onChange={e=>setTarget(e.target.value)} placeholder="/path/to/new-config"/></label></>} {error&&<p role="alert" className="error">{error}</p>}<div className="actions"><button disabled={writing} onClick={closeMigration}>{t("Cancel","取消")}</button><button data-testid="doctor-migrate-save" disabled={!target.trim()||writing||busy} className="primary" onClick={()=>void saveMigration()}>{writing?t("Writing…","写入中…"):t("Save independent copy","保存独立副本")}</button></div></dialog>
  </section>;
}
