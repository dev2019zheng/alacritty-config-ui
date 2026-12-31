import {useEffect,useRef,useState} from "react";
import {open, save as saveDialog} from "@tauri-apps/plugin-dialog";
import {ArrowDown, ArrowUp, FolderOpen, Plus, RefreshCw, Trash2} from "lucide-react";
import type {PageProps} from "../ui/contracts";
import {useConfigStore} from "../store/config";
import {compareRuntimeSection} from "./runtime-compare";
import {getRuntimeConfig, listRuntimeSockets, isTauriRuntime, type RuntimeComparison} from "../lib/commands";

const tomlFilters = [{name:"TOML", extensions:["toml"]}];
export function ConfigurationPage({config, savedConfig, busy, t, runtime, patch,configurationTools,autoManaged,autoDraftDirty}: PageProps) {
  const store = useConfigStore();
  const [executable,setExecutable]=useState("");
  const [socket,setSocket]=useState("");
  const [sockets,setSockets]=useState<string[]>([]);
  useEffect(()=>{if(runtime?.ipcSupported)void listRuntimeSockets().then(setSockets).catch(e=>setIpcError(String(e)));},[runtime?.ipcSupported]);
  const [windowId,setWindowId]=useState("");
  const [result,setResult]=useState<RuntimeComparison|null>(null);
  const [querying,setQuerying]=useState(false);
  const [ipcError,setIpcError]=useState<string|null>(null);
  const [importPath,setImportPath]=useState("");
  const [importError,setImportError]=useState("");
  const [restorePath,setRestorePath]=useState<string|null>(null);
  const restoreDialog=useRef<HTMLDialogElement>(null);
  useEffect(()=>{if(restorePath&&!restoreDialog.current?.open)restoreDialog.current?.showModal();else if(!restorePath&&restoreDialog.current?.open)restoreDialog.current.close();},[restorePath]);
  const readOnly=config.readOnly;
  const importLocked=readOnly||!!autoManaged||!!autoDraftDirty;
  const imports=config.merged.general.import;
  const pendingBindings=!!savedConfig&&(JSON.stringify(savedConfig.keyboard.bindings)!==JSON.stringify(config.merged.keyboard.bindings)||JSON.stringify(savedConfig.mouse.bindings)!==JSON.stringify(config.merged.mouse.bindings));
  async function pick(kind:"base"|"theme"|"copy"|"import"|"executable") {
    if(!isTauriRuntime) {store.setError(t("File selection requires the desktop app.","文件选择需要桌面应用。"));return;}
    try {
      const path=kind==="copy"?await saveDialog({filters:tomlFilters,defaultPath:"alacritty.toml"}):
        await open({multiple:false,directory:false,filters:kind==="executable"?undefined:tomlFilters});
      if(typeof path!=="string")return;
      if(kind==="base")await store.setBase(path);
      else if(kind==="theme")await store.setTheme(path);
      else if(kind==="copy")await store.copyUser(path);
      else if(kind==="executable"){setExecutable(path);setResult(null);await store.detectRuntime(path);}
      else setImportPath(path);
    } catch(error) {store.setError(String(error));}
  }
  const addImport=()=>{
    const value=importPath.trim();
    if(!value.endsWith(".toml")||imports.includes(value)||value===config.rootPath){setImportError(t("Choose a unique TOML path other than the root configuration.","请选择不同于根配置且未重复的 TOML 路径。"));return;}
    patch(draft=>{draft.general.import.push(value)});setImportPath("");setImportError("");
  };
  const move=(index:number,step:number)=>patch(draft=>{const a=draft.general.import;[a[index],a[index+step]]=[a[index+step],a[index]]});
  const fields=Object.keys(config.merged) as Array<keyof typeof config.merged>;
  const dirtySections=fields.filter(key=>savedConfig && JSON.stringify(config.merged[key])!==JSON.stringify(savedConfig[key]));
  async function compare(){
    setQuerying(true);setIpcError(null);setResult(null);
    try{setResult(await getRuntimeConfig(runtime?.executable??undefined,socket.trim()||undefined,windowId.trim()||undefined))}
    catch(error){setIpcError(String(error))}
    finally{setQuerying(false)}
  }
  return <div className="config-content">
    <div className="pagehead"><div><h1>{t("Configuration","配置管理")}</h1><p>{t("Files, imports, backups and runtime.","文件、导入、备份与运行环境。")}</p></div></div>
    {configurationTools}
    <section className="section"><h2>{t("Configuration files","配置文件")}</h2>
      {([
        {en:"Root",zh:"根配置",path:config.rootPath,kind:null,info:config.files?.root},
        {en:"Base",zh:"基础配置",path:config.basePath,kind:"base",info:config.files?.base},
        {en:"Theme",zh:"主题配置",path:config.activeThemePath,kind:"theme",info:config.files?.theme}
      ] as const).map(({en,zh,path,kind,info})=>
        <div className="row" key={en}><div><label>{t(en,zh)}</label><div className="mono muted" style={{overflowWrap:"anywhere"}}>{path||t("Not assigned · root file","未分配 · 使用根配置")}</div>
        {info&&<small className="muted">{info.staged?t("Prepared · not yet saved","已准备 · 尚未保存"):info.exists?info.writable?t("Writable","可写"):t("Read-only","只读"):t("File missing","文件缺失")}</small>}</div>
        <div className="control">{kind&&<button className="outline" disabled={busy||importLocked||pendingBindings} onClick={()=>void pick(kind)}><FolderOpen size={16}/>{t("Choose","选择")}</button>}</div></div>)}
      {readOnly&&<div className="notice">{t("System configuration is read-only. Create a user copy to edit.","系统配置为只读。请复制到用户目录后编辑。")} <button className="outline" disabled={busy} onClick={()=>void pick("copy")}>{t("Create user copy","创建用户副本")}</button></div>}
      {(config.warnings??[]).map((warning,index)=><p className="notice" key={index}>{warning}</p>)}
      {store.themeDiagnostics.length>0&&<details className="advanced"><summary>{t("Theme diagnostics","主题诊断")} ({store.themeDiagnostics.length})</summary>{store.themeDiagnostics.map((message,index)=><p className="notice" key={index}>{message}</p>)}</details>}
    </section>
    <section className="section"><h2>{t("Imports","导入顺序")}</h2>
      {(autoManaged||autoDraftDirty)&&<p className="notice">{t("Automatic theme owns these imports. Save or discard the theme draft, and disable Follow system before editing imports.","自动主题管理这些导入。先保存或放弃主题草稿，关闭跟随系统后再编辑导入。")}</p>}
      {pendingBindings&&<p className="notice">{t("Save or undo binding edits before changing the import order to preserve original file ownership.","请先保存或撤销绑定修改，再调整导入顺序，以保留原文件归属。")}</p>}
      {imports.length===0&&<p className="muted">{t("No additional imports.","没有额外导入。")}</p>}
      {imports.map((path,index)=><div className="row" key={`${index}-${path}`}><code style={{overflowWrap:"anywhere"}}>{path}</code><div className="control">
        <button title={t("Move up","上移")} aria-label={t("Move up","上移")} disabled={busy||importLocked||pendingBindings||index===0} onClick={()=>move(index,-1)}><ArrowUp size={16}/></button>
        <button title={t("Move down","下移")} aria-label={t("Move down","下移")} disabled={busy||importLocked||pendingBindings||index===imports.length-1} onClick={()=>move(index,1)}><ArrowDown size={16}/></button>
        <button title={t("Remove import","删除导入")} aria-label={t("Remove import","删除导入")} disabled={busy||importLocked||pendingBindings} onClick={()=>patch(d=>{d.general.import.splice(index,1)})}><Trash2 size={16}/></button>
      </div></div>)}
      <div className="row"><input type="text" aria-label={t("Import path","导入路径")} placeholder="extra.toml" value={importPath} onChange={event=>setImportPath(event.target.value)} disabled={importLocked||busy}/><div className="control"><button className="outline" disabled={busy||importLocked||pendingBindings} onClick={()=>void pick("import")}><FolderOpen size={16}/></button><button className="outline" disabled={!importPath.trim()||busy||importLocked||pendingBindings} onClick={addImport}><Plus size={16}/>{t("Add","添加")}</button></div></div>
      {importError&&<p role="alert" className="error">{importError}</p>}
    </section>
    <section className="section"><h2>{t("Save & recovery","保存与恢复")}</h2>
      <div className="row"><label htmlFor="live-reload">{t("Live config reload","实时配置重载")}</label><input id="live-reload" type="checkbox" checked={config.merged.general.live_config_reload} disabled={busy||readOnly||!!autoDraftDirty} onChange={e=>{const checked=e.target.checked;patch(d=>{d.general.live_config_reload=checked});}}/></div>
      <div className="row"><span>{t("Last successful save","上次成功保存")}</span><span className="muted">{store.lastSavedAt?new Date(store.lastSavedAt).toLocaleString():t("None in this session","本次会话尚未保存")}</span></div>
      <div className="row"><span>{t("Pending changes","待保存变更")}</span><span className="muted">{dirtySections.length ? dirtySections.join(", ") : config.dirty ? t("File paths or imports","文件路径或导入") : t("None","无")}</span></div>
      {dirtySections.length>0&&<details className="advanced"><summary>{t("View changes","查看差异")}</summary><div className="advanced-body">{dirtySections.map(key=><div key={key}><h3>{key}</h3><pre className="mono" style={{whiteSpace:"pre-wrap",overflowWrap:"anywhere"}}>{JSON.stringify(savedConfig?.[key],null,2)}{"\n→\n"}{JSON.stringify(config.merged[key],null,2)}</pre></div>)}</div></details>}
      {(config.backups??[]).length===0?<p className="muted">{t("No backups available yet.","暂无备份。")}</p>:config.backups.map(path=><div className="row" key={path}><code className="mono" style={{overflowWrap:"anywhere"}}>{path}</code><button className="outline" disabled={busy||importLocked} onClick={()=>setRestorePath(path)}>{t("Restore","恢复")}</button></div>)}
    </section>
    <section className="section"><h2>Alacritty</h2>
      <div className="row"><span>{t("Installed version","安装版本")}</span><strong>{runtime?.version??t("Not detected","未探测")}</strong></div>
      <div className="row"><span>{t("Executable","可执行文件")}</span><code style={{overflowWrap:"anywhere"}}>{runtime?.executable??"—"}</code></div>
      <div className="row"><span>{t("Platform","平台")}</span><span>{runtime?.platform??"—"}</span></div>
      {runtime?.error&&<p className="notice">{runtime.error}</p>}
      {runtime?.version&&<details className="advanced"><summary>{t("Capability status","能力状态")}</summary><div className="advanced-body">
        {[[t("Read-only IPC","只读 IPC"),runtime.ipcSupported],[t("Wheel bindings","滚轮绑定"),runtime.wheelBindings],[t("New Vi actions","新版 Vi 动作"),runtime.viActions],[t("Character-grid resize","字符格缩放"),runtime.resizeIncrements]].map(([label,value])=><div className="row" key={String(label)}><span>{label}</span><span className="muted">{value?t("Supported","支持"):t("Unavailable in detected environment","当前环境不支持")}</span></div>)}
      </div></details>}
      <div className="row"><input aria-label={t("Alacritty executable path","Alacritty 可执行文件路径")} value={executable} placeholder={t("Auto detect (PATH)","自动检测 (PATH)")} onChange={e=>setExecutable(e.target.value)}/><div className="control"><button disabled={busy} className="outline" onClick={()=>void pick("executable")}><FolderOpen size={16}/></button><button className="outline" disabled={busy} onClick={()=>{setResult(null);void store.detectRuntime(executable.trim()||undefined)}}><RefreshCw size={16}/>{t("Detect","探测")}</button></div></div>
      <details className="advanced"><summary>{t("Runtime config comparison","运行配置对比")}</summary><div className="advanced-body">
        <p className="muted">{t("Read-only IPC. Uses an explicit socket or ALACRITTY_SOCKET; never changes Alacritty.","只读 IPC。使用指定 socket 或 ALACRITTY_SOCKET，绝不修改 Alacritty。")}</p>
        <div className="row"><label htmlFor="ipc-socket">{t("Socket path","Socket 路径")}</label><input id="ipc-socket" value={socket} onChange={e=>setSocket(e.target.value)} list="runtime-sockets" placeholder="ALACRITTY_SOCKET"/><datalist id="runtime-sockets">{sockets.map(s=><option key={s} value={s}/>)}</datalist></div>
        <div className="row"><label htmlFor="ipc-window">{t("Window ID (optional)","窗口 ID（可选）")}</label><input id="ipc-window" value={windowId} onChange={e=>setWindowId(e.target.value)} placeholder="-1"/></div>
        <button className="outline" disabled={!runtime?.ipcSupported||querying} onClick={()=>void compare()}>{querying?t("Reading…","读取中…"):t("Read runtime config","读取运行配置")}</button>
        {!runtime?.ipcSupported&&<p className="muted">{t("Requires a detected supported Unix Alacritty 0.16+ installation.","需要已探测到支持 IPC 的 Unix Alacritty 0.16+。")}</p>}
        {ipcError&&<p className="error" role="alert">{ipcError}</p>}
        {result&&<><p className="mono muted">{result.socket} · {result.windowId??"-1"} · {new Date(Number(result.capturedAt)).toLocaleString()}</p>
          {!result.windowIdVerified&&<p className="notice">{t("Window-specific configuration cannot be independently verified; Alacritty may return global configuration.","无法独立确认窗口归属；Alacritty 可能返回全局配置。")}</p>}
          {!!result.incompleteSections.length&&<p className="notice">{t("Not reported: ","未返回：")}{result.incompleteSections.join(", ")}</p>}
          <div className="row"><strong>{t("Draft","草稿")}</strong><strong>{t("Runtime","运行值")}</strong></div>
          {fields.map(key=>{
            const val=result.config&&typeof result.config==="object"?(result.config as Record<string,unknown>)[key]:undefined;
            const rows=compareRuntimeSection(config.merged[key],val,key);
            const changes=rows.filter(row=>row.status==="different").length,missing=rows.filter(row=>row.status==="missing").length;
            return <details className="advanced" key={key}><summary>{key} · {changes?t(`${changes} differences`,`${changes} 处不同`):t("No reported differences","已返回项无差异")}{missing? ` · ${t(`${missing} not reported`,`${missing} 项未返回`)}`:""}</summary>
              <div className="advanced-body">{rows.map(row=><div className="row" key={row.path}><div><code>{row.path}</code><small className="muted" style={{display:"block"}}>{row.status==="match"?t("Matches","一致"):row.status==="missing"?t("Not reported","未返回"):t("Different","不同")}</small></div><div style={{display:"grid",gridTemplateColumns:"minmax(0,1fr) minmax(0,1fr)",gap:10,maxWidth:"100%"}}><code style={{whiteSpace:"pre-wrap",overflowWrap:"anywhere"}}>{JSON.stringify(row.draft,null,2)}</code><code style={{whiteSpace:"pre-wrap",overflowWrap:"anywhere"}}>{row.status==="missing"?"—":JSON.stringify(row.runtime,null,2)}</code></div></div>)}</div></details>
          })}</>}
      </div></details>
    </section>
    <dialog ref={restoreDialog} aria-labelledby="restore-title" onCancel={()=>setRestorePath(null)}>
      <h2 id="restore-title">{t("Restore backup","恢复备份")}</h2>
      <p>{t("Restore this backup into the draft? Save to write it.","将此备份恢复到草稿？保存后才写入。")}</p>
      <p className="mono muted" style={{overflowWrap:"anywhere"}}>{restorePath}</p>
      <div className="actions"><button onClick={()=>setRestorePath(null)}>{t("Cancel","取消")}</button><button className="primary" disabled={busy||!restorePath} onClick={()=>{const path=restorePath;setRestorePath(null);if(path)void store.restoreBackup(path)}}>{t("Restore to draft","恢复到草稿")}</button></div>
    </dialog>
  </div>;
}
