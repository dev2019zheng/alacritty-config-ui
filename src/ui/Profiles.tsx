import "./profiles.css";
import { useEffect, useRef, useState } from "react";
import { ChevronDown, LockKeyhole, Plus, Search, Terminal, X } from "lucide-react";
import { open } from "@tauri-apps/plugin-dialog";
import type { Translate } from "./contracts";
import * as api from "../lib/profiles";
import type { Profile, ProfileList, LaunchReview, LaunchSettings } from "../lib/profiles";

const errorText=(e:unknown)=>e instanceof Error?e.message:String(e);
const profileName=(p:Profile,t:Translate)=>p.id===api.DEFAULT_PROFILE_ID?t("Default","系统默认"):p.name;
function status(p:Profile,t:Translate) {
  switch(p.status){
    case "ready": return t("Ready","就绪");
    case "builtIn": return t("Built-in defaults","内置默认值");
    case "readOnly": return t("Read only","只读");
    case "legacy": return t("Legacy YAML · Doctor","旧版 YAML · 配置诊断");
    case "missing": return t("Missing","文件缺失");
    case "invalid": return t("Invalid · Doctor","无效 · 配置诊断");
  }
}
function Modal({title,t,close,children}:{title:string;t:Translate;close:()=>void;children:React.ReactNode}){
  const ref=useRef<HTMLDialogElement>(null);
  useEffect(()=>{const d=ref.current;d?.showModal();return()=>{d?.close()};},[]);
  return <dialog ref={ref} className="profile-modal" onCancel={e=>{e.preventDefault();close()}} aria-label={title}>
    <div className="profile-modal-title"><h2>{title}</h2><button type="button" className="icon-only" title={t("Close","关闭")} aria-label={t("Close","关闭")} onClick={close}><X/></button></div>{children}
  </dialog>;
}
export function ProfileSelector({profiles,recentIds,currentId,currentRoot,disabled,onSelect,onManage,t}:{profiles:Profile[];recentIds:string[];currentId:string|null;currentRoot?:string|null;disabled:boolean;onSelect:(id:string)=>void;onManage:()=>void;t:Translate}){
  const [expanded,setExpanded]=useState(false),[q,setQ]=useState("");
  const button=useRef<HTMLButtonElement>(null),popup=useRef<HTMLDivElement>(null);
  useEffect(()=>{if(!expanded)return;popup.current?.querySelector("input")?.focus();const outside=(e:PointerEvent)=>{if(e.target instanceof Node&&!popup.current?.contains(e.target)&&!button.current?.contains(e.target))setExpanded(false)};document.addEventListener("pointerdown",outside);return()=>document.removeEventListener("pointerdown",outside)},[expanded]);
  const current=profiles.find(p=>p.id===currentId);
  const matching=profiles.filter(p=>p.id===api.DEFAULT_PROFILE_ID||[profileName(p,t),p.description,p.rootPath??""].join(" ").toLowerCase().includes(q.toLowerCase()));
  const def=matching.filter(p=>p.id===api.DEFAULT_PROFILE_ID);
  const recent=recentIds.map(id=>matching.find(p=>p.id===id&&p.id!==api.DEFAULT_PROFILE_ID)).filter((p):p is Profile=>!!p);
  const other=matching.filter(p=>p.id!==api.DEFAULT_PROFILE_ID&&!recentIds.includes(p.id));
  const option=(p:Profile)=><button key={p.id} data-testid={`profile-option-${p.id}`} type="button" className={p.id===currentId?"active":""} aria-current={p.id===currentId} onClick={()=>{setExpanded(false);button.current?.focus();onSelect(p.id)}}><span>{p.id===api.DEFAULT_PROFILE_ID&&<LockKeyhole size={14}/>} {profileName(p,t)}</span><small>{status(p,t)}</small></button>;
  return <div className="profile-selector" onKeyDown={e=>{if(e.key==="Escape"&&expanded){e.stopPropagation();setExpanded(false);button.current?.focus()}}}>
    <button type="button" ref={button} data-testid="profile-selector" className="button secondary filepath" title={currentRoot??current?.rootPath??undefined} aria-label={t("Current profile: ","当前档案：")+(current?profileName(current,t):t("Unregistered config","未登记的配置"))} disabled={disabled} aria-expanded={expanded} aria-controls="profile-options" onClick={()=>{setExpanded(v=>!v);setQ("")}}>
      {current?.id===api.DEFAULT_PROFILE_ID&&<LockKeyhole size={14}/>}<span>{current?profileName(current,t):t("Unregistered config","未登记的配置")}</span><ChevronDown size={14}/>
    </button>
    {expanded&&<div id="profile-options" ref={popup} className="profile-popup" role="group" aria-label={t("Profiles","配置方案")}>
      <label className="profile-search"><Search size={15}/><input data-testid="profile-search" value={q} onChange={e=>setQ(e.target.value)} placeholder={t("Find a profile","查找配置方案")} aria-label={t("Find a profile","查找配置方案")}/></label>
      <div className="profile-options">{def.map(option)}{recent.length>0&&<><small className="profile-group-label">{t("Recent","最近使用")}</small>{recent.map(option)}</>}{other.length>0&&<><small className="profile-group-label">{t("All other profiles","其他档案")}</small>{other.map(option)}</>}</div>
      <button type="button" data-testid="profile-manage" className="profile-manage-link" onClick={()=>{setExpanded(false);button.current?.focus();onManage()}}>{t("Manage profiles","管理配置方案")}</button>
    </div>}
  </div>;
}
type Action="register"|"create"|"duplicate"|"shared"|"rename"|"relocate"|"remove"|"export"|"import"|"default"|"recover";
export interface ProfileManagerProps {
  list:ProfileList;currentId:string|null;currentRoot:string|null;busy:boolean;
  onRefresh:()=>Promise<void>;onSelect:(id:string)=>Promise<boolean>;onRemove:(id:string)=>Promise<boolean>;onRelocate:(id:string,path:string)=>Promise<boolean>;
  onLaunch:(id:string)=>Promise<void|boolean>;onCreateDefault:(path:string)=>Promise<boolean>;t:Translate;
}
export function ProfileManager({list,currentId,currentRoot,busy,onRefresh,onSelect,onRemove,onRelocate,onLaunch,onCreateDefault,t}:ProfileManagerProps){
  const [action,setAction]=useState<Action|null>(null),[target,setTarget]=useState<Profile|null>(null);
  const [name,setName]=useState(""),[description,setDescription]=useState(""),[path,setPath]=useState(""),[source,setSource]=useState(""),[includeEnv,setIncludeEnv]=useState(false);
  const [working,setWorking]=useState(false),[error,setError]=useState(""),[message,setMessage]=useState("");
  const [settings,setSettings]=useState<Profile|null>(null);
  const begin=(a:Action,p:Profile|null=null)=>{setAction(a);setTarget(p);setName(a==="rename"&&p?p.name:"");setDescription(a==="rename"&&p?p.description:"");setPath(a==="default"?(list.defaultCreatePath??""):a==="register"?(currentRoot??""):"");setSource("");setIncludeEnv(false);setError("");setMessage("")};
  const close=()=>{if(!working)setAction(null)};
  const execute=async()=>{
    if(!action||working)return;setWorking(true);setError("");
    try{
      switch(action){
        case "register": await api.registerProfile(name,description,path);break;
        case "create": await api.createProfile(name,description,path);break;
        case "duplicate": await api.duplicateProfile(name,description,path,target?target.rootPath:currentRoot,false);break;
        case "shared": await api.duplicateProfile(name,description,path,target?target.rootPath:currentRoot,true);break;
        case "rename": await api.renameProfile(target!.id,name,description);break;
        case "relocate": if(!await onRelocate(target!.id,path))return;break;
        case "remove": if(!await onRemove(target!.id))return;break;
        case "export": await api.exportProfile(target!.id,path,includeEnv);break;
        case "import": await api.importProfile(name,source,path);break;
        case "default": if(!await onCreateDefault(path))return;break;
        case "recover": {const backup=await api.recoverProfileRegistry();setMessage(t("Previous registry backed up at: ","旧清单已备份至：")+backup);break;}
      }
      await onRefresh();setAction(null);if(action!=="recover")setMessage(t("Operation complete.","操作完成。"));
    }catch(e){setError(errorText(e))}finally{setWorking(false)}
  };
  const pathAction=action&&["register","create","duplicate","shared","relocate","export","import","default"].includes(action);
  const nameAction=action&&["register","create","duplicate","shared","rename","import"].includes(action);
  const browse=async(dir:boolean,update:(v:string)=>void)=>{
    try{const p=await open({directory:dir,multiple:false,filters:dir?undefined:[{name:"TOML",extensions:["toml"]}]});if(typeof p==="string")update(p)}catch(e){setError(errorText(e))}
  };
  const newDir=action&&["create","duplicate","shared","export","import"].includes(action);
  return <section className="panel profile-manager" aria-label={t("Profiles","配置方案")}>
    <header className="profile-heading"><div><h2>{t("Profiles","配置方案")}</h2><p className="muted">{t("Separate configurations. Default always follows Alacritty.","独立配置方案；系统默认始终遵循 Alacritty。")}</p></div><div className="profile-actions"><button type="button" data-testid="profile-create" disabled={busy||!!list.manifestError} className="button secondary" onClick={()=>begin("create")}><Plus size={14}/>{t("New","新建")}</button><button type="button" data-testid="profile-register" className="button secondary" disabled={busy||!!list.manifestError} onClick={()=>begin("register")}>{t("Register file","登记文件")}</button><button type="button" data-testid="profile-import" className="button secondary" disabled={busy||!!list.manifestError} onClick={()=>begin("import")}>{t("Import","导入")}</button></div></header>
    {list.manifestError&&<div><p role="alert">{t("Profile manifest is invalid. Existing files are unchanged. Recover the registry before creating configurations.","配置方案清单损坏，现有文件保持不变。请先恢复清单再创建配置。")}</p>{(!currentId||currentId===api.DEFAULT_PROFILE_ID)&&<button type="button" className="button secondary" disabled={busy} onClick={()=>begin("recover")}>{t("Recover registry","恢复清单")}</button>}</div>}{message&&<p role="status">{message}</p>}
    <div className="profile-table">{list.profiles.map(p=><article className="profile-row" key={p.id} data-testid={`profile-row-${p.id}`}>
      <div className="profile-row-name"><button type="button" disabled={busy} onClick={()=>void onSelect(p.id)} className="profile-name">{p.id===api.DEFAULT_PROFILE_ID&&<LockKeyhole size={14}/>}{profileName(p,t)}</button>{currentId===p.id&&<span className="muted">{t("Editing","编辑中")}</span>}<span className="muted">{status(p,t)}</span><small title={p.rootPath??undefined}>{p.rootPath??t("No configuration file","无配置文件")}</small>{p.description&&<small>{p.description}</small>}</div>
      <div className="profile-actions">
      {p.id===api.DEFAULT_PROFILE_ID&&p.status==="builtIn"&&list.defaultCreatePath&&<button type="button" data-testid="profile-default-create" disabled={busy||!!list.manifestError} className="button secondary" onClick={()=>begin("default",p)}>{t("Create configuration","创建配置")}</button>}
      <button type="button" data-testid={`profile-launch-${p.id}`} disabled={busy||!["ready","readOnly","builtIn"].includes(p.status)} className="button secondary" onClick={()=>void onLaunch(p.id)}><Terminal size={14}/>{t("Launch","启动")}</button>
      <button type="button" data-testid={`profile-duplicate-${p.id}`} disabled={busy||!!list.manifestError||!["ready","readOnly","builtIn"].includes(p.status)} className="button secondary" onClick={()=>begin("duplicate",p)}>{t("Duplicate","复制")}</button>
      <button type="button" data-testid={`profile-shared-${p.id}`} disabled={busy||!!list.manifestError||!p.rootPath} className="button secondary" onClick={()=>begin("shared",p)}>{t("Share base","共享基础")}</button>
      <button type="button" data-testid={`profile-settings-${p.id}`} disabled={busy||!!list.manifestError} className="button secondary" onClick={()=>setSettings(p)}>{t("Launch settings","启动设置")}</button>
      <button type="button" data-testid={`profile-export-${p.id}`} disabled={busy||!["ready","readOnly","builtIn"].includes(p.status)} className="button secondary" onClick={()=>begin("export",p)}>{t("Export","导出")}</button>
      {p.id!==api.DEFAULT_PROFILE_ID&&<><button type="button" data-testid={`profile-rename-${p.id}`} disabled={busy||!!list.manifestError} className="button secondary" onClick={()=>begin("rename",p)}>{t("Rename","改名")}</button><button type="button" data-testid={`profile-relocate-${p.id}`} disabled={busy||!!list.manifestError||p.kind==="shared"} className="button secondary" onClick={()=>begin("relocate",p)}>{t("Relocate","重定位")}</button><button type="button" data-testid={`profile-remove-${p.id}`} disabled={busy||!!list.manifestError} className="button secondary" onClick={()=>begin("remove",p)}>{t("Unregister","取消登记")}</button></>}
      </div>
    </article>)}</div>
    {action&&<Modal title={t(({register:"Register profile",create:"New independent profile",duplicate:"Duplicate saved configuration",shared:"Create shared-base profile",rename:"Rename profile",relocate:"Relocate profile",remove:"Unregister profile",export:"Export profile",import:"Import profile",default:"Create Default configuration",recover:"Recover damaged registry"} as const)[action],({register:"登记配置方案",create:"新建独立配置",duplicate:"复制已保存配置",shared:"创建共享基础配置",rename:"改名",relocate:"重定位",remove:"取消登记",export:"导出配置",import:"导入配置",default:"创建默认配置",recover:"恢复损坏的清单"} as const)[action])} close={close} t={t}>
      <form onSubmit={e=>{e.preventDefault();void execute()}}>
        {nameAction&&<><label>{t("Name","名称")}<input data-testid="profile-name" required value={name} onChange={e=>setName(e.target.value)}/></label>{action!=="import"&&<label>{t("Description","描述")}<input data-testid="profile-description" value={description} onChange={e=>setDescription(e.target.value)}/></label>}</>}
        {action==="import"&&<label>{t("Package folder","配置包目录")}<div className="profile-path-input"><input data-testid="profile-import-source" required value={source} onChange={e=>setSource(e.target.value)}/><button type="button" className="button secondary" onClick={()=>void browse(true,setSource)}>{t("Browse","浏览")}</button></div></label>}
        {pathAction&&<label>{newDir?t("New, non-existing directory (absolute path)","新建目录（不存在的绝对路径）"):t("Configuration file","配置文件")}<div className="profile-path-input"><input data-testid="profile-path" required readOnly={action==="default"} value={path} onChange={e=>setPath(e.target.value)}/>{!newDir&&action!=="default"&&<button type="button" className="button secondary" onClick={()=>void browse(false,setPath)}>{t("Browse","浏览")}</button>}</div></label>}
        {action==="recover"&&<p>{t("Preserve the original damaged manifest as a separate backup and reset the registry to Default. Existing configuration files and the current draft remain unchanged; previous custom entries can be registered again manually.","将损坏清单原样保存为独立备份，再将清单重置为系统默认。现有配置文件和当前草稿保持不变；可以重新登记原先的自定义配置。")}</p>}{action==="remove"&&<p>{t("Only unregister this profile and stop its automation. No files or running terminals will be removed.","仅取消登记并停止自动主题策略，不删除任何文件或关闭运行中的终端。")}</p>}
        {action==="default"&&<p>{t("Create an empty TOML at this native discovery path. No existing file will be overwritten.","在原生发现路径创建空 TOML；不会覆盖现有文件。")}</p>}
        {action==="shared"&&<p>{t("The shared graph is read-only. Some inherited settings cannot be overridden; use an independent copy if needed.","共享配置源为只读。部分继承项无法覆盖，需要时请选择独立复制。")}</p>}
        {action==="export"&&<><p>{t("Review local files for secrets before sharing. Environment tables and launch environment are excluded by default. Other fields, arguments, and local dependencies may contain sensitive data.","分享前请检查本地文件。默认排除环境变量，其他字段、启动参数、路径等本地依赖可能仍包含敏感信息。")}</p><label className="profile-checkbox"><input type="checkbox" checked={includeEnv} onChange={e=>setIncludeEnv(e.target.checked)}/>{t("Include environment values explicitly","明确包含环境变量值")}</label></>}
        {error&&<p role="alert">{error}</p>}<div className="profile-actions modal-actions"><button type="button" className="button secondary" disabled={working} onClick={close}>{t("Cancel","取消")}</button><button type="submit" data-testid="profile-confirm" className="button primary" disabled={working}>{working?t("Working…","处理中…"):t("Confirm","确认")}</button></div>
      </form>
    </Modal>}
    {settings&&<ProfileSettings profile={settings} t={t} close={()=>setSettings(null)} onSaved={onRefresh}/>}
  </section>;
}
function ProfileSettings({profile,t,close,onSaved}:{profile:Profile;t:Translate;close:()=>void;onSaved:()=>Promise<void>}){
  const [shells,setShells]=useState<string[]>([]),[shell,setShell]=useState(profile.launchSettings.shellProgram??""),[cwd,setCwd]=useState(profile.launchSettings.workingDirectory??""),[args,setArgs]=useState(JSON.stringify(profile.launchSettings.shellArgs,null,2)),[env,setEnv]=useState(JSON.stringify(profile.launchSettings.env,null,2)),[showEnv,setShowEnv]=useState(false),[error,setError]=useState(""),[busy,setBusy]=useState(false);
  useEffect(()=>{void api.profileShells().then(setShells).catch(e=>setError(errorText(e)))},[]);
  const save=async()=>{setBusy(true);setError("");try{const a:unknown=JSON.parse(args),v:unknown=JSON.parse(env);if(!Array.isArray(a)||a.some(x=>typeof x!=="string")||!v||typeof v!=="object"||Array.isArray(v)||Object.values(v).some(x=>typeof x!=="string"))throw Error(t("Arguments must be a JSON string array and environment a JSON string map.","参数须为 JSON 字符串数组，环境变量须为 JSON 字符串映射。"));
    const settings:LaunchSettings={shellProgram:shell||null,workingDirectory:cwd||null,shellArgs:a as string[],env:v as Record<string,string>};await api.updateProfileLaunchSettings(profile.id,settings);await onSaved();close();}catch(e){setError(errorText(e))}finally{setBusy(false)}};
  return <Modal title={t("Launch settings","启动设置")} close={()=>{if(!busy)close()}} t={t}><form onSubmit={e=>{e.preventDefault();void save()}}>
    <label>{t("Shell executable (blank = configuration / system default)","Shell 可执行文件（留空则使用配置或系统默认）")}<input data-testid="profile-shell" list="profile-shells" value={shell} onChange={e=>setShell(e.target.value)}/><datalist id="profile-shells">{shells.map(s=><option key={s} value={s}/>)}</datalist></label>
    <label>{t("Working directory (optional)","工作目录（可选）")}<input data-testid="profile-cwd" value={cwd} onChange={e=>setCwd(e.target.value)}/></label>
    <label>{t("Shell arguments (JSON array)","Shell 参数（JSON 数组）")}<textarea data-testid="profile-shell-args" rows={3} value={args} onChange={e=>setArgs(e.target.value)}/></label>
    <div><div className="row"><label>{t("Environment (stored locally)","环境变量（保存在本机）")}</label><button type="button" data-testid="profile-env-reveal" className="button secondary" aria-expanded={showEnv} onClick={()=>setShowEnv(v=>!v)}>{showEnv?t("Hide values","隐藏值"):t("Review / edit values","查看 / 编辑值")}</button></div>
    {showEnv?<textarea data-testid="profile-env" aria-label={t("Environment JSON map","环境变量 JSON 映射")} rows={4} value={env} onChange={e=>setEnv(e.target.value)}/>:<p className="muted">{t("Values hidden by default. Reveal to review or edit; never store credentials.","默认隐藏变量值。需要时主动查看或编辑；请勿存放凭据。")}</p>}</div>
    <p className="muted">{t("These settings affect explicit launches only. Saved TOML environment variables take precedence; conflicting overrides are refused. Do not store secrets.","只影响主动启动；已保存 TOML 环境变量优先，冲突覆盖会被拒绝。请勿存放密钥。")}</p>{error&&<p role="alert">{error}</p>}<div className="profile-actions modal-actions"><button type="button" className="button secondary" disabled={busy} onClick={close}>{t("Cancel","取消")}</button><button type="submit" data-testid="profile-settings-save" className="button primary" disabled={busy}>{t("Save launch settings","保存启动设置")}</button></div>
  </form></Modal>;
}
export function ProfileLaunchDialog({id,executable,t,onClose}:{id:string;executable?:string;t:Translate;onClose:()=>void}){
  const [review,setReview]=useState<LaunchReview|null>(null),[error,setError]=useState(""),[busy,setBusy]=useState(true),[pid,setPid]=useState<number|null>(null);
  const refresh=()=>{setBusy(true);setError("");void api.prepareProfileLaunch(id,executable).then(setReview).catch(e=>setError(errorText(e))).finally(()=>setBusy(false))};
  useEffect(()=>{refresh()},[id,executable]);
  const launch=async()=>{if(!review||busy)return;setBusy(true);setError("");try{setPid(await api.launchProfile(id,review.fingerprint,executable))}catch(e){setError(errorText(e));setReview(null)}finally{setBusy(false)}};
  return <Modal title={t("Review launch","确认启动")} close={()=>{if(!busy)onClose()}} t={t}>
    {busy&&<p role="status">{t("Checking executable and configuration…","检查可执行文件与配置…")}</p>}
    {review&&<dl className="profile-review"><dt>{t("Alacritty executable","Alacritty 可执行文件")}</dt><dd>{review.binary} ({review.version})</dd><dt>{t("Configuration","配置")}</dt><dd>{review.rootPath??t("Native built-in defaults","原生内置默认值")}</dd><dt>{t("Arguments","启动参数")}</dt><dd><code data-testid="profile-launch-arguments">{JSON.stringify(review.arguments)}</code></dd><dt>{t("Working directory","工作目录")}</dt><dd>{review.workingDirectory??t("Configuration / native default","配置或原生默认")}</dd><dt>{t("Shell","Shell")}</dt><dd>{review.shellProgram??t("Native login shell (not resolved)","原生登录 Shell（未解析）")}</dd><dt>{t("Shell arguments","Shell 参数")}</dt><dd><code>{JSON.stringify(review.shellArgs)}</code></dd><dt>{t("Environment keys (values hidden)","环境变量名称（值隐藏）")}</dt><dd>{review.environmentKeys.join(", ")||"—"}</dd>{review.commandSources.length>0&&<><dt>{t("Files may contain executable settings; review before launching","以下文件可能包含可执行设置，启动前请检查")}</dt><dd>{review.commandSources.join("\n")}</dd></>}</dl>}
    {error&&<p role="alert">{error}</p>}{pid!==null&&<p role="status" data-testid="profile-launch-result">{t("Process started; window not verified.","进程已发起；尚未验证窗口。")} PID {pid}</p>}
    <div className="profile-actions modal-actions">{!review&&!busy&&<button className="button secondary" type="button" onClick={refresh}>{t("Review again","重新检查")}</button>}<button type="button" disabled={busy} className="button secondary" onClick={onClose}>{pid!==null?t("Close","关闭"):t("Cancel","取消")}</button>{pid===null&&<button type="button" className="button primary" disabled={busy||!review} data-testid="profile-launch-confirm" onClick={()=>void launch()}>{t("Launch Alacritty","启动 Alacritty")}</button>}</div>
  </Modal>
}
