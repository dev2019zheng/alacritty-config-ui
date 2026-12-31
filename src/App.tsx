import {useEffect,useMemo,useRef,useState,type ReactNode} from "react";
import {open,save as saveDialog} from "@tauri-apps/plugin-dialog";
import {getCurrentWindow} from "@tauri-apps/api/window";
import {WebviewWindow} from "@tauri-apps/api/webviewWindow";
import {ExternalLink,FolderOpen,RefreshCw,Save,FilePlus,X} from "lucide-react";
import {useConfigStore} from "./store/config";
import {isTauriRuntime} from "./lib/commands";
import {Shell,useUiPreferences} from "./ui/Shell";
import {getInitialPage,rememberPage} from "./ui/preferences";
import {ThemesPage} from "./pages/ThemesPage";
import {ColorsPage} from "./pages/ColorsPage";
import {WindowPage} from "./pages/WindowPage";
import {FontPage} from "./pages/FontPage";
import {TerminalPage} from "./pages/TerminalPage";
import {ConfigurationPage} from "./pages/ConfigurationPage";
import {TerminalPreview,previewConfig} from "./ui/TerminalPreview";
import {DetachedPreview,connectPreview,openPreviewWindow,publishPreview,type PreviewSnapshot} from "./ui/DetachedPreview";
import type {ThemeEntryDto} from "./types/config";
import type {PageId,PageProps} from "./ui/contracts";

const filters=[{name:"Alacritty configuration",extensions:["toml"]}];
type Modal = {kind:"copy";entry:ThemeEntryDto;save:boolean} | {kind:"guard";action:()=>Promise<void>};

function Editor() {
  const store=useConfigStore();
  const {language,setLanguage,mode,setMode,t}=useUiPreferences();
  const [page,setPage]=useState<PageId>(getInitialPage);
  const [previewOpen,setPreviewOpen]=useState(()=>!window.matchMedia("(max-width:999px)").matches);
  const [selected,setSelected]=useState<ThemeEntryDto|null>(null);
  const [invalidFields,setInvalidFields]=useState<Set<string>>(new Set());
  const [modal,setModal]=useState<Modal|null>(null);
  const [copyName,setCopyName]=useState("");
  const dialog=useRef<HTMLDialogElement>(null);
  const snapshotRef=useRef<PreviewSnapshot|null>(null);
  const previewRevision=useRef(0);
  const bypassClose=useRef(false);
  const closeRef=useRef<()=>void>(()=>{});
  const current=store.config;
  const busy=store.loading||store.saving;
  const browsing=page==="themes"&&selected!==null&&selected.path!==current?.activeThemePath;
  const saveAvailable=!!current&&!current.readOnly&&!busy&&!invalidFields.size&&(current.dirty||browsing);
  const preview=useMemo(()=>current?previewConfig(current.merged,browsing?selected:null):null,[current,browsing,selected]);
  const themeName=browsing?selected!.name:(store.themes.find(entry=>entry.path===current?.activeThemePath)?.name??current?.activeThemePath?.split(/[\\/]/).pop()?.replace(/\.toml$/,""))??t("Current configuration","当前配置");
  const snapshot=useMemo(()=>{if(!preview)return null;previewRevision.current=Math.max(previewRevision.current+1,Date.now()*1000);return {revision:previewRevision.current,config:preview,name:themeName,language,mode};},[preview,themeName,language,mode]);
  snapshotRef.current=snapshot;
  useEffect(()=>{void store.bootstrap()},[]);
  useEffect(()=>{
    let cleanup:(()=>void)|undefined,disposed=false;
    void connectPreview(()=>snapshotRef.current).then(fn=>{if(disposed)fn();else cleanup=fn}).catch(e=>store.setError(String(e)));
    return ()=>{disposed=true;cleanup?.()};
  },[]);
  useEffect(()=>{if(snapshot)void publishPreview(snapshot).catch(e=>store.setError(String(e)))},[snapshot]);
  useEffect(()=>{
    if(modal&&!dialog.current?.open)dialog.current?.showModal();
    if(!modal&&dialog.current?.open)dialog.current.close();
  },[modal]);

  const invalidate=(key:string,invalid:boolean)=>setInvalidFields(previous=>{
    if(previous.has(key)===invalid)return previous;
    const next=new Set(previous);if(invalid)next.add(key);else next.delete(key);return next;
  });
  const navigate=(next:PageId,source:"user"|"guide"="user")=>{
    if(next!==page&&invalidFields.size){store.setError(t("Fix invalid values before leaving this page.","请先修正当前页面的无效值。"));return;}
    if(page==="themes"&&next!=="themes")setSelected(null);
    setPage(next);
    rememberPage(next,source);
  };
  const apply=async(entry:ThemeEntryDto,andSave:boolean)=>{
    if(busy||!current||current.readOnly||invalidFields.size)return;
    if(entry.source==="BundledPreset"||entry.source==="LocalPreset"){
      setCopyName(entry.name+" Custom");setModal({kind:"copy",entry,save:andSave});return;
    }
    if(await store.applyTheme(entry)){setSelected(null);if(andSave)await store.save();}
  };
  async function saveNow():Promise<boolean>{
    if(!saveAvailable)return false;
    if(browsing&&selected){await apply(selected,true);return true;}
    return store.save();
  }
  async function guard(action:()=>Promise<void>) {
    if(busy)return;
    if(current?.dirty||invalidFields.size){setModal({kind:"guard",action});return;}
    setSelected(null);try{await action();}catch(error){bypassClose.current=false;store.setError(String(error));}
  }
  async function chooseFile(create=false){
    if(!isTauriRuntime){store.setError(t("Open and create are available in the desktop app only.","打开和创建配置仅在桌面应用可用。"));return;}
    await guard(async()=>{
      try{
        const path=create?await saveDialog({defaultPath:"alacritty.toml",filters}):await open({multiple:false,filters:[...filters,{name:"Legacy YAML",extensions:["yaml","yml"]}]});
        if(typeof path==="string"){
          if(create?await store.createConfig(path):await store.loadConfig(path)){setSelected(null);setInvalidFields(new Set());}
        }
      }catch(e){store.setError(String(e))}
    });
  }
  const requestReload=()=>guard(async()=>{if(await store.reload()){setSelected(null);setInvalidFields(new Set());}});
  closeRef.current=()=>{void guard(async()=>{bypassClose.current=true;const other=await WebviewWindow.getByLabel("terminal-preview");await other?.close().catch(()=>undefined);await getCurrentWindow().close();})};
  useEffect(()=>{
    if(!isTauriRuntime)return;
    let cleanup:(()=>void)|undefined,disposed=false;
    void getCurrentWindow().onCloseRequested(event=>{
      if(bypassClose.current)return;
      event.preventDefault();closeRef.current();
    }).then(fn=>{if(disposed)fn();else cleanup=fn}).catch(e=>store.setError(String(e)));
    return ()=>{disposed=true;cleanup?.()};
  },[]);
  useEffect(()=>{
    const listener=(e:KeyboardEvent)=>{
      if(document.querySelector(".driver-popover"))return;
      if((e.metaKey||e.ctrlKey)&&e.key.toLowerCase()==="s"){e.preventDefault();if(!modal)void saveNow();}
      if((e.metaKey||e.ctrlKey)&&e.key.toLowerCase()==="o"){e.preventDefault();if(!modal)void chooseFile();}
    };
    document.addEventListener("keydown",listener);
    return ()=>document.removeEventListener("keydown",listener);
  });
  const pageProps:PageProps|null=current?{config:current,savedConfig:store.savedConfig,themes:store.themes,fonts:store.fonts,selectedTheme:selected,selectTheme:setSelected,patch:store.patchConfig,t,runtime:store.runtime,busy,invalid:invalidate}:null;
  const pages:Record<PageId,(props:PageProps)=>ReactNode>={themes:ThemesPage,colors:ColorsPage,window:WindowPage,font:FontPage,terminal:TerminalPage,config:ConfigurationPage};
  const Page=pages[page];
  const toolbar=<>
    {current&&<button className="filepath" title={current.rootPath} onClick={()=>navigate("config")}><FolderOpen size={15}/><span>{current.rootPath.split(/[\\/]/).pop()}</span></button>}
    <span className={`status ${current?.dirty||browsing?"dirty":""}`} role="status" aria-live="polite"><i/><span>{!current?t("No config","未打开配置"):browsing?t("Theme not saved","主题未保存"):current.dirty?t("Unsaved","未保存"):t("Saved","已保存")}</span></span>
    <div className="grow"/>
    <div className="tools">
      <button data-guide="open" disabled={busy} onClick={()=>void chooseFile()} title={t("Open configuration","打开配置")}><FolderOpen size={17}/><span className="hide-small">{t("Open","打开")}</span></button>
      <button disabled={!current||busy} onClick={()=>void requestReload()} title={t("Reload configuration","重新加载配置")}><RefreshCw size={16}/><span className="hide-small">{t("Reload","重载")}</span></button>
      <button data-guide="save" className="primary" disabled={!saveAvailable} onClick={()=>void saveNow()} title={browsing?t("Apply and save selected theme","应用并保存所选主题"):t("Save","保存")}><Save size={16}/>{store.saving?t("Saving…","保存中…"):t("Save","保存")}</button>
    </div>
  </>;
  const previewPane=<>
    <div className="previewhead"><h2>{t("Preview","实时预览")}</h2><div>
      <button title={t("Detach preview","独立预览")} aria-label={t("Detach preview","独立预览")} disabled={!preview} onClick={()=>void openPreviewWindow(language).then(()=>snapshotRef.current&&publishPreview(snapshotRef.current)).catch(e=>store.setError(String(e)))}><ExternalLink size={16}/></button>
      <button title={t("Hide preview","收起预览")} aria-label={t("Hide preview","收起预览")} onClick={()=>setPreviewOpen(false)}><X size={16}/></button>
    </div></div>
    {preview?<TerminalPreview config={preview} themeName={themeName} t={t}/>:<p className="muted">{t("Open a configuration to preview it.","打开配置后可实时预览。")}</p>}
    {page==="themes"&&current&&selected&&browsing&&<div className="applypanel"><code className="muted" style={{overflowWrap:"anywhere"}}>{selected.path}</code><button className="outline" disabled={busy||current.readOnly||invalidFields.size>0} onClick={()=>void apply(selected,false)}>{selected.source==="BundledPreset"||selected.source==="LocalPreset"?t("Copy & apply","复制并应用"):t("Apply theme","应用主题")}</button><button disabled={!saveAvailable} onClick={()=>void saveNow()}>{t("Apply & save","应用并保存")}</button></div>}
  </>;
  return <>
    <Shell page={page} onNavigate={navigate} toolbar={toolbar} language={language} onLanguage={setLanguage} mode={mode} onMode={setMode} previewOpen={previewOpen} onTogglePreview={()=>setPreviewOpen(v=>!v)} t={t} configReady={!!current} configurationKey={current?.rootPath} hasSaved={store.hasSaved} preview={previewPane}>
      {!isTauriRuntime&&<div className="notice" role="status">{t("Development demo · sample data, no local files written.","开发演示 · 示例数据，不写入本机文件。")}</div>}
      {store.error&&<div className="notice error" role="alert" style={{display:"flex",justifyContent:"space-between",gap:8}}><span>{store.error}</span><button onClick={()=>store.setError(null)} aria-label={t("Dismiss error","关闭错误")}><X size={16}/></button></div>}
      {store.loading&&!current?<div role="status">{t("Loading configuration…","正在加载配置…")}</div>:pageProps?<fieldset style={{padding:0,border:0,minWidth:0,margin:0}} disabled={busy||!!(current?.readOnly&&page!=="config"&&page!=="themes")}><Page {...pageProps}/></fieldset>:<section className="section"><h1>{t("Open Alacritty configuration","打开 Alacritty 配置")}</h1><p>{t("Choose an existing TOML file or create a new one.","选择已有 TOML 配置或创建新配置。")}</p><div className="control"><button className="primary" disabled={busy} onClick={()=>void chooseFile()}><FolderOpen size={16}/>{t("Open","打开")}</button><button className="outline" disabled={busy} onClick={()=>void chooseFile(true)}><FilePlus size={16}/>{t("Create","创建")}</button></div></section>}
    </Shell>
    <dialog ref={dialog} aria-labelledby="workspace-dialog-title" onCancel={()=>setModal(null)}>
      {modal?.kind==="copy"?<>
        <h2 id="workspace-dialog-title">{modal.save?t("Copy & save theme","复制并保存主题"):t("Copy & apply theme","复制并应用主题")}</h2>
        <p>{t("The original preset stays unchanged. Give your custom theme a name.","原始预设保持不变，请为自定义主题命名。")}</p>
        <input type="text" autoFocus aria-label={t("Custom theme name","自定义主题名称")} value={copyName} onChange={e=>setCopyName(e.target.value)}/>
        <div className="actions"><button onClick={()=>setModal(null)}>{t("Cancel","取消")}</button><button className="primary" disabled={!copyName.trim()||busy} onClick={async()=>{const next=modal;setModal(null);if(await store.applyTheme(next.entry,copyName.trim())){setSelected(null);if(next.save)await store.save();}}}>{modal.save?t("Copy & save","复制并保存"):t("Copy & apply","复制并应用")}</button></div>
      </>:modal?.kind==="guard"?<>
        <h2 id="workspace-dialog-title">{t("Unsaved changes","未保存的修改")}</h2><p>{t("Save your draft before continuing?","继续前是否保存草稿？")}</p>
        <div className="actions"><button onClick={()=>setModal(null)}>{t("Cancel","取消")}</button><button className="outline" onClick={async()=>{const next=modal.action;setModal(null);setInvalidFields(new Set());setSelected(null);await next().catch(error=>{bypassClose.current=false;store.setError(String(error))})}}>{t("Discard","放弃")}</button><button className="primary" disabled={invalidFields.size>0||!!current?.readOnly||busy} onClick={async()=>{const next=modal.action;if(await store.save()){setModal(null);setSelected(null);await next().catch(error=>{bypassClose.current=false;store.setError(String(error))})}}}>{t("Save and continue","保存并继续")}</button></div>
      </>:null}
    </dialog>
  </>;
}
export default function App(){return new URLSearchParams(location.search).get("preview")==="1"?<DetachedPreview/>:<Editor/>}
