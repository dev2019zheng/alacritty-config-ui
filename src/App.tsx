import {useEffect,useMemo,useRef,useState,type ReactNode} from "react";
import {open,save as saveDialog} from "@tauri-apps/plugin-dialog";
import {getCurrentWindow} from "@tauri-apps/api/window";
import {WebviewWindow} from "@tauri-apps/api/webviewWindow";
import {listen} from "@tauri-apps/api/event";
import {invoke} from "@tauri-apps/api/core";
import {ExternalLink,FolderOpen,RefreshCw,Save,FilePlus,X,Play} from "lucide-react";
import {useConfigStore,settingControlsBusy} from "./store/config";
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
import type {ConfigStateDto,EditorConfig,ThemeEntryDto} from "./types/config";
import {listProfiles,selectProfile,createDefaultProfile,removeProfile,resolveProfileForPath,relocateProfile,type ProfileList,type ProfileSelection,type Profile} from "./lib/profiles";
import {ProfileSelector,ProfileManager,ProfileLaunchDialog} from "./ui/Profiles";
import {ConfigDoctor,applyDoctorFix} from "./ui/ConfigDoctor";
import {useAutoThemeController} from "./pages/AutoThemePanel";
import {useP0Sources} from "./ui/useP0Sources";
import {NativePreviewLab,type NativePreviewOpening} from "./ui/NativePreviewLab";
import {FontDoctor} from "./ui/FontDoctor";
import {closeAllNativePreviews} from "./lib/p0-native";
import type {PageId,PageProps} from "./ui/contracts";

const filters=[{name:"Alacritty configuration",extensions:["toml"]}];
type GuardAction = ()=>Promise<boolean|void>;
type Modal = {kind:"copy";entry:ThemeEntryDto;save:boolean;resolve:(result:boolean)=>void}
  | {kind:"guard"|"launch";action:GuardAction;resolve:(result:boolean)=>void};

function Editor() {
  const store=useConfigStore();
  const {language,setLanguage,mode,setMode,t}=useUiPreferences();
  const [page,setPage]=useState<PageId>(getInitialPage);
  const [previewOpen,setPreviewOpen]=useState(()=>!window.matchMedia("(max-width:999px)").matches);
  const [selected,setSelected]=useState<ThemeEntryDto|null>(null);
  const [invalidFields,setInvalidFields]=useState<Set<string>>(new Set());
  const [modal,setModal]=useState<Modal|null>(null);
  const [copyName,setCopyName]=useState("");
  const [profiles,setProfiles]=useState<ProfileList|null>(null);
  const [activeProfile,setActiveProfile]=useState<Profile|null>(null);
  const [builtin,setBuiltin]=useState<EditorConfig|null>(null);
  const [candidatePath,setCandidatePath]=useState<string|null>(null);
  const [launchId,setLaunchId]=useState<string|null>(null);
  const [nativePreviewOpening,setNativePreviewOpening]=useState<NativePreviewOpening|null>(null);
  const [fontDoctorReveal,setFontDoctorReveal]=useState(0);
  const boundRoot=useRef<string|null>(null);
  const refreshGeneration=useRef(0);
  const pageRef=useRef(page);pageRef.current=page;
  const dialog=useRef<HTMLDialogElement>(null);
  const snapshotRef=useRef<PreviewSnapshot|null>(null);
  const previewRevision=useRef(0);
  const bypassClose=useRef(false);
  const closeRef=useRef<(force?:boolean)=>void>(()=>{});
  const current=store.config;
  const nativeBusy=store.loading||store.saving||store.editing;
  const browsing=page==="themes"&&selected!==null&&selected.path!==current?.activeThemePath;
  const refreshProfiles=async()=>{
    const request=++refreshGeneration.current;
    try { const list=await listProfiles();if(request!==refreshGeneration.current)return;setProfiles(list);setActiveProfile(old=>{const found=old&&list.profiles.find(p=>p.id===old.id);return found&&found.rootPath===old?.rootPath?found:old;}); }
    catch(error){store.setError(String(error));}
  };
  function applySelection(selection:ProfileSelection) {
    boundRoot.current=selection.config?.rootPath??null;
    setActiveProfile(selection.profile);setBuiltin(selection.builtin);
    setCandidatePath(selection.config ? null : selection.profile.rootPath);
    setSelected(null);setInvalidFields(new Set());
  }
  const auto=useAutoThemeController({
    config:current,themes:store.themes,t,busy:nativeBusy,
    beforeDraft:async()=>{
      if(useConfigStore.getState().config?.dirty||browsing){store.setError(t("Save or discard the current configuration draft first.","请先保存或放弃当前配置草稿。"));return false;}
      return store.holdEditor();
    },
    onRefresh:async()=>{
      const latest=useConfigStore.getState();
      if(!latest.config?.dirty&&!latest.loading&&!latest.saving)await latest.reload();
    },
  });
  const busy=nativeBusy||auto.saving;
  const p0Sources=useP0Sources({profile:activeProfile,builtIn:builtin,trial:browsing?selected:null,
    boundRoot:boundRoot.current,auto:auto.previewSources,invalid:invalidFields.size>0,autoBusy:auto.saving},t);
  const controlsBusy=settingControlsBusy(store,page,auto.saving);
  const displayedCurrent=useMemo(()=>current&&store.queuedMerged?{...current,merged:store.queuedMerged}:current,[current,store.queuedMerged]);
  const dirty=!!current?.dirty||browsing||auto.dirty;
  const saveAvailable=!!current&&!current.readOnly&&!busy&&!invalidFields.size&&dirty&&(!auto.dirty||auto.canSave);
  const preview=useMemo(()=>{
    const base=displayedCurrent?.merged??builtin;
    if(!base)return null;
    const config=previewConfig(base,browsing?selected:null);
    return auto.previewColors?{...config,colors:auto.previewColors}:config;
  },[displayedCurrent,builtin,browsing,selected,auto.previewColors]);
  const themeName=auto.following&&auto.previewColors
    ? t(auto.selectedSlot==="light"?"Light slot preview":"Dark slot preview",auto.selectedSlot==="light"?"明亮配色预览":"暗黑配色预览")
    : browsing?selected!.name:(store.themes.find(entry=>entry.path===current?.activeThemePath)?.name??current?.activeThemePath?.split(/[\\/]/).pop()?.replace(/\.toml$/,""))??(builtin?t("Alacritty built-in defaults","Alacritty 内置默认值"):t("Current configuration","当前配置"));
  const snapshot=useMemo(()=>{if(!preview)return null;previewRevision.current=Math.max(previewRevision.current+1,Date.now()*1000);return {revision:previewRevision.current,config:preview,name:themeName,language,mode};},[preview,themeName,language,mode]);
  snapshotRef.current=snapshot;
  useEffect(()=>{
    if(!isTauriRuntime){void store.bootstrap();return;}
    void store.bootstrap(async()=>{
      const list=await listProfiles();setProfiles(list);
      let result:ProfileSelection;
      const id=list.profiles.some(p=>p.id===list.lastOpened)?list.lastOpened!:"system-default";
      try{result=await selectProfile(id);}
      catch(error){
        if(id==="system-default")throw error;
        result=await selectProfile("system-default");
        store.setError(t("The last profile could not be opened. Default is shown; the profile remains registered.","上次的配置档案无法打开，现显示 Default，原档案仍保留。"));
      }
      applySelection(result);return result.config;
    });
  },[]);
  useEffect(()=>{
    if(!dirty&&!busy&&!invalidFields.size)void store.releaseEditor();
  },[dirty,busy,invalidFields.size,current?.rootPath]);
  useEffect(()=>{
    // The existing "create user copy" action stages an independent root.
    // Saving/launching it must not silently rebind the selected profile.
    if(current&&activeProfile&&boundRoot.current!==current.rootPath&&!nativeBusy){
      boundRoot.current=null;setActiveProfile(null);setBuiltin(null);
    }
  },[current?.rootPath,activeProfile?.id,nativeBusy]);
  useEffect(()=>{
    if(!isTauriRuntime)return;
    let disposed=false,unlisten:(()=>void)|undefined;
    void listen<{rootPath:string;config:ConfigStateDto|null}>("auto-theme-changed",event=>{
      if(event.payload.config)useConfigStore.getState().acceptNativeState(event.payload.config);
    }).then(fn=>{if(disposed)fn();else unlisten=fn;}).catch(error=>store.setError(String(error)));
    return ()=>{disposed=true;unlisten?.();};
  },[]);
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

  const invalidate=(key:string,invalid:boolean)=>{
    if(invalid)void store.holdEditor();
    setInvalidFields(previous=>{
    if(previous.has(key)===invalid)return previous;
    const next=new Set(previous);if(invalid)next.add(key);else next.delete(key);return next;
    });
  };
  const navigate=(next:PageId,source:"user"|"guide"="user")=>{
    const latest=useConfigStore.getState();
    if(latest.editing||latest.loading||latest.saving||auto.saving)return;
    if(next!==page&&invalidFields.size){store.setError(t("Fix invalid values before leaving this page.","请先修正当前页面的无效值。"));return;}
    if(page==="themes"&&next!=="themes")setSelected(null);
    setPage(next);rememberPage(next,source);
  };
  const selectTheme=async(entry:ThemeEntryDto|null)=>{
    if(!entry){setSelected(null);return;}
    if(auto.managed||auto.following||auto.dirty){
      if(auto.selectTheme)await auto.selectTheme(entry);
      else store.setError(t("Choose the light or dark slot in Follow system mode.","跟随系统模式请先选择明暗配色槽。"));
      return;
    }
    const requestedRoot=current?.rootPath;
    if(await store.holdEditor()){
      const latest=useConfigStore.getState();
      if(latest.config?.rootPath===requestedRoot&&!latest.loading&&!latest.saving&&pageRef.current==="themes")setSelected(entry);
      else void latest.releaseEditor();
    }
  };
  const patch=(mutate:(draft:EditorConfig)=>void)=>{
    if(auto.dirty && page!=="colors"){store.setError(t("Save or discard automatic theme changes first.","请先保存或放弃自动主题修改。"));return;}
    if(page==="colors"&&(auto.managed||auto.following)){
      void auto.patchColors(mutate);return;
    }
    store.patchConfig(mutate);
  };
  const apply=async(entry:ThemeEntryDto,andSave:boolean):Promise<boolean>=>{
    if(busy||!current||current.readOnly||invalidFields.size||auto.managed||auto.following||auto.dirty)return false;
    if(entry.source==="BundledPreset"||entry.source==="LocalPreset"){
      setCopyName(entry.name+" Custom");
      return new Promise(resolve=>setModal({kind:"copy",entry,save:andSave,resolve}));
    }
    if(await store.applyTheme(entry)){setSelected(null);return andSave?store.save():true;}
    return false;
  };
  async function saveNow():Promise<boolean>{
    if(!saveAvailable)return false;
    if(auto.dirty)return auto.save();
    if(browsing&&selected)return apply(selected,true);
    return store.save();
  }
  const runAction=async(action:GuardAction)=>{
    try{return (await action())!==false;}catch(error){bypassClose.current=false;store.setError(String(error));return false;}
  };
  async function guard(action:GuardAction,kind:"guard"|"launch"="guard"):Promise<boolean> {
    if(busy)return false;
    if(dirty||invalidFields.size)return new Promise(resolve=>setModal({kind,action,resolve}));
    setSelected(null);return runAction(action);
  }
  async function chooseFile(create=false):Promise<boolean>{
    if(!isTauriRuntime){store.setError(t("Open and create are available in the desktop app only.","打开和创建配置仅在桌面应用可用。"));return false;}
    return guard(async()=>{
      const path=create?await saveDialog({defaultPath:"alacritty.toml",filters}):await open({multiple:false,filters:[...filters,{name:"Legacy YAML",extensions:["yaml","yml"]}]});
      if(typeof path!=="string")return false;
      const registered=!create?await resolveProfileForPath(path):null;
      if(registered)return changeProfile(registered,false);
      setCandidatePath(path);
      if(create?await store.createConfig(path):await store.loadConfig(path)){
        boundRoot.current=null;setActiveProfile(null);setBuiltin(null);setCandidatePath(null);setSelected(null);setInvalidFields(new Set());return true;
      }
      // Preserve the earlier session while letting Doctor inspect the failed candidate.
      setPage("config");return false;
    });
  }
  async function changeProfile(id:string,guarded=true):Promise<boolean>{
    const action=async()=>{
      let selection:ProfileSelection|undefined;
      const success=await store.switchConfig(async()=>{selection=await selectProfile(id);boundRoot.current=selection.config?.rootPath??null;return selection.config;});
      if(success&&selection){applySelection(selection);await refreshProfiles();}
      return success;
    };
    return guarded?guard(action):action();
  }
  const requestReload=()=>activeProfile?changeProfile(activeProfile.id):guard(async()=>{if(await store.reload()){setSelected(null);setInvalidFields(new Set());return true;}return false;});
  const createDefault=(path:string)=>guard(async()=>{
    let selection:ProfileSelection|undefined;
    const success=await store.switchConfig(async()=>{selection=await createDefaultProfile(path);boundRoot.current=selection.config?.rootPath??null;return selection.config;});
    if(success&&selection){applySelection(selection);await refreshProfiles();}
    return success;
  });
  const unregister=(id:string)=> (activeProfile?.id===id?guard:runAction)(async()=>{
    await removeProfile(id);
    if(activeProfile?.id===id){setActiveProfile(null);await changeProfile("system-default",false);}
    await refreshProfiles();return true;
  });
  const relocate=(id:string,path:string)=> (activeProfile?.id===id?guard:runAction)(async()=>{
    await relocateProfile(id,path);
    if(activeProfile?.id===id&&!await changeProfile(id,false)){store.setError(t("The registry changed but the new file could not be opened. Reload before editing.","档案登记已调整，但新文件未能打开。请重载后再编辑。"));return false;}
    await refreshProfiles();return true;
  });
  const requestLaunch=(id:string)=>guard(async()=>{setLaunchId(id);return true;},"launch");
  const openMigrated=(path:string)=>guard(async()=>{
    const success=await store.loadConfig(path);
    if(success){boundRoot.current=null;setActiveProfile(null);setBuiltin(null);setCandidatePath(null);setSelected(null);setInvalidFields(new Set());}
    return success;
  });
  const stopDialog=()=>{modal?.resolve(false);setModal(null)};
  closeRef.current=(force=false)=>{void guard(async()=>{
    if(!force&&useConfigStore.getState().config?.dirty){
      // Explicit discard before hiding: do not leave a hidden native draft.
      if(activeProfile)await changeProfile(activeProfile.id,false);
      else await store.reload();
    }
    await useConfigStore.getState().releaseEditor();
    // Even when the application stays in the tray, its preview processes are
    // bounded foreground sessions; never leave them hidden behind the editor.
    await closeAllNativePreviews();
    bypassClose.current=true;
    const other=await WebviewWindow.getByLabel("terminal-preview");await other?.close().catch(()=>undefined);
    if(!force&&await invoke<boolean>("hide_to_tray")){bypassClose.current=false;return true;}
    await invoke("quit_application");return true;
  })};
  useEffect(()=>{
    if(!isTauriRuntime)return;
    let disposed=false,cleanup:(()=>void)|undefined;
    void listen("auto-quit-requested",()=>closeRef.current(true)).then(fn=>{if(disposed)fn();else cleanup=fn;}).catch(e=>store.setError(String(e)));
    return ()=>{disposed=true;cleanup?.()};
  },[]);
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
      if(document.querySelector(".driver-popover, dialog[open]"))return;
      if((e.metaKey||e.ctrlKey)&&e.key.toLowerCase()==="s"){e.preventDefault();if(!modal)void saveNow();}
      if((e.metaKey||e.ctrlKey)&&e.key.toLowerCase()==="o"){e.preventDefault();if(!modal)void chooseFile();}
    };
    document.addEventListener("keydown",listener);
    return ()=>document.removeEventListener("keydown",listener);
  });
  const virtualConfig:ConfigStateDto|null=builtin?{
    merged:builtin,revision:{rootIdentity:{canonicalPath:"",fileIdentity:null},epoch:"virtual-default",draftRevision:"virtual-default",snapshotHashes:{}},
    rootPath:"",basePath:null,activeThemePath:null,dirty:false,readOnly:true,backups:[],warnings:[],
    files:{root:{exists:false,writable:false,staged:false},base:null,theme:null}
  }:null;
  const doctor=<ConfigDoctor key={activeProfile?.id??current?.rootPath??"no-root"} config={current} runtime={store.runtime} busy={busy||auto.dirty}
    t={t} flushDraft={store.flushDraft} stageFix={token=>store.stageExternal(()=>applyDoctorFix(token))}
    openMigrated={openMigrated} onFontDoctor={()=>{navigate("font");setFontDoctorReveal(v=>v+1)}} initialPath={candidatePath} scopeKey={activeProfile?.id??current?.rootPath??"none"}/>;
  const manager=profiles&&<ProfileManager list={profiles} currentId={activeProfile?.id??null} currentRoot={current?.rootPath??null}
    busy={busy} onRefresh={refreshProfiles} onSelect={changeProfile} onRemove={unregister} onRelocate={relocate} onLaunch={async id=>{await requestLaunch(id);}} onCreateDefault={createDefault} t={t}/>;
  const shownConfig=displayedCurrent??(page!=="config"&&page!=="themes"?virtualConfig:null);
  const pageProps:PageProps|null=shownConfig?{config:page==="colors"&&auto.previewColors?{...shownConfig,merged:{...shownConfig.merged,colors:auto.previewColors}}:shownConfig,savedConfig:page==="colors"&&auto.following?(auto.savedSlotColors?{...shownConfig.merged,colors:auto.savedSlotColors}:undefined):store.savedConfig,themes:store.themes,fonts:store.fonts,selectedTheme:auto.following?(store.themes.find(entry=>entry.path===auto.selectedSourcePath)??null):selected,selectTheme:entry=>void selectTheme(entry),patch,t,runtime:store.runtime,busy:controlsBusy,invalid:invalidate,configurationTools:<>{doctor}{manager}</>,autoThemePanel:auto.panel,autoManaged:auto.managed,autoDraftDirty:auto.dirty,
    fontDoctor:<FontDoctor sources={p0Sources} t={t} reveal={fontDoctorReveal}
      openNative={setNativePreviewOpening} stageExternal={store.stageExternal}/>} :null;
  const pages:Record<PageId,(props:PageProps)=>ReactNode>={themes:ThemesPage,colors:ColorsPage,window:WindowPage,font:FontPage,terminal:TerminalPage,config:ConfigurationPage};
  const Page=pages[page];
  const toolbar=<>
    {profiles?<ProfileSelector profiles={profiles.profiles} recentIds={profiles.recentIds??[]} currentId={activeProfile?.id??null} currentRoot={current?.rootPath??activeProfile?.rootPath??null} disabled={busy} onSelect={id=>void changeProfile(id)} onManage={()=>navigate("config")} t={t}/>
      :current&&<button className="filepath" title={current.rootPath} onClick={()=>navigate("config")}><FolderOpen size={15}/><span>{current.rootPath.split(/[\\/]/).pop()}</span></button>}
    <span className={`status ${dirty?"dirty":""}`} role="status" aria-live="polite"><i/><span>{!current?(builtin?t("Built-in defaults","内置默认值"):t("No config","未打开配置")):store.editing?t("Preparing edit…","正在准备编辑…"):browsing?t("Theme not saved","主题未保存"):dirty?t("Unsaved","未保存"):t("Saved","已保存")}</span></span>
    <div className="grow"/>
    <div className="tools">
      <button data-guide="open" disabled={busy} onClick={()=>void chooseFile()} title={t("Open configuration","打开配置")}><FolderOpen size={17}/><span className="hide-small">{t("Open","打开")}</span></button>
      <button disabled={(!current&&!activeProfile)||busy} onClick={()=>void requestReload()} title={t("Reload configuration","重新加载配置")}><RefreshCw size={16}/><span className="hide-small">{t("Reload","重载")}</span></button>
      {activeProfile&&<button data-v13-launch disabled={busy} onClick={()=>void requestLaunch(activeProfile.id)} title={t("Launch this profile","启动此档案")}><Play size={16}/><span className="hide-small">{t("Launch","启动")}</span></button>}
      <button data-guide="save" className="primary" disabled={!saveAvailable} onClick={()=>void saveNow()} title={browsing?t("Apply and save selected theme","应用并保存所选主题"):t("Save","保存")}><Save size={16}/>{(store.saving||auto.saving)?t("Saving…","保存中…"):t("Save","保存")}</button>
    </div>
  </>;
  const previewPane=<>
    <div className="previewhead"><h2>{t("Preview","实时预览")}</h2><div>
      <button title={t("Detach preview","独立预览")} aria-label={t("Detach preview","独立预览")} disabled={!preview} onClick={()=>void openPreviewWindow(language).then(()=>snapshotRef.current&&publishPreview(snapshotRef.current)).catch(e=>store.setError(String(e)))}><ExternalLink size={16}/></button>
      <button title={t("Hide preview","收起预览")} aria-label={t("Hide preview","收起预览")} onClick={()=>setPreviewOpen(false)}><X size={16}/></button>
    </div></div>
    <div className="p0-preview-entry"><span className="muted">{t("Appearance simulation","外观模拟")}</span><button type="button" className="outline" data-testid="npl-open" onClick={()=>setNativePreviewOpening({scene:"colors",scalar:""})}><ExternalLink size={14}/>{t("Try in Alacritty","在 Alacritty 中试览")}</button></div>
    {preview?<TerminalPreview config={preview} themeName={themeName} t={t}/>:<p className="muted">{t("Open a configuration to preview it.","打开配置后可实时预览。")}</p>}
    {page==="themes"&&current&&selected&&browsing&&<div className="applypanel"><code className="muted" style={{overflowWrap:"anywhere"}}>{selected.path}</code><button className="outline" disabled={busy||current.readOnly||invalidFields.size>0} onClick={()=>void apply(selected,false)}>{selected.source==="BundledPreset"||selected.source==="LocalPreset"?t("Copy & apply","复制并应用"):t("Apply theme","应用主题")}</button><button disabled={!saveAvailable} onClick={()=>void saveNow()}>{t("Apply & save","应用并保存")}</button></div>}
  </>;
  return <>
    <Shell page={page} onNavigate={navigate} toolbar={toolbar} language={language} onLanguage={setLanguage} mode={mode} onMode={setMode} previewOpen={previewOpen} onTogglePreview={()=>setPreviewOpen(v=>!v)} t={t} configReady={!!current} configurationKey={current?.rootPath} hasSaved={store.hasSaved} preview={previewPane}>
      {!isTauriRuntime&&<div className="notice" role="status">{t("Development demo · sample data, no local files written.","开发演示 · 示例数据，不写入本机文件。")}</div>}
      {store.error&&<div className="notice error" role="alert" style={{display:"flex",justifyContent:"space-between",gap:8}}><span>{store.error}</span><button onClick={()=>store.setError(null)} aria-label={t("Dismiss error","关闭错误")}><X size={16}/></button></div>}
      {builtin&&!current&&<div className="notice">{t("Alacritty uses native built-in defaults. The editor preview is a model; native values are not independently verified. No configuration file has been created.","Alacritty 正使用内置默认值。预览为编辑器模型，原生数值未经独立确认；尚未创建配置文件。")} <button className="outline" onClick={()=>navigate("config")}>{t("Manage Default","管理 Default")}</button></div>}
      {store.loading&&!current?<div role="status">{t("Loading configuration…","正在加载配置…")}</div>
        :pageProps?<fieldset style={{padding:0,border:0,minWidth:0,margin:0}} disabled={controlsBusy||!!(shownConfig?.readOnly&&page!=="config"&&page!=="themes"&&page!=="font")||!!(auto.dirty&&page!=="themes"&&page!=="colors"&&page!=="config"&&page!=="font")}><Page key={`${current?.rootPath??"virtual"}:${store.sessionKey}`} {...pageProps}/></fieldset>
        :<><section className="section"><h1>{builtin?t("Default profile","默认档案"):t("Open Alacritty configuration","打开 Alacritty 配置")}</h1><p>{builtin?t("Browse the built-in values, or explicitly create a native default configuration in Profiles.","可浏览内置默认值，或在档案管理内明确创建配置。"):t("Choose an existing TOML file or create a new one.","选择已有 TOML 配置或创建新配置。")}</p><div className="control"><button className="primary" disabled={busy} onClick={()=>void chooseFile()}><FolderOpen size={16}/>{t("Open","打开")}</button><button className="outline" disabled={busy} onClick={()=>profiles?navigate("config"):void chooseFile(true)}><FilePlus size={16}/>{t("Manage profiles","管理档案")}</button></div></section>
          {page==="config"?<>{doctor}{manager}</>:page==="themes"?auto.panel:null}</>}
    </Shell>
    <NativePreviewLab opening={nativePreviewOpening} onClose={()=>setNativePreviewOpening(null)}
      sources={p0Sources} runtime={store.runtime} t={t} onDoctor={()=>navigate("config")}/>
    {auto.dialog}
    {launchId&&<ProfileLaunchDialog id={launchId} executable={store.runtime?.executable??undefined} onClose={()=>setLaunchId(null)} t={t}/>}
    <dialog ref={dialog} aria-labelledby="workspace-dialog-title" onCancel={stopDialog}>
      {modal?.kind==="copy"?<>
        <h2 id="workspace-dialog-title">{modal.save?t("Copy & save theme","复制并保存主题"):t("Copy & apply theme","复制并应用主题")}</h2>
        <p>{t("The original preset stays unchanged. Give your custom theme a name.","原始预设保持不变，请为自定义主题命名。")}</p>
        <input type="text" autoFocus aria-label={t("Custom theme name","自定义主题名称")} value={copyName} onChange={e=>setCopyName(e.target.value)}/>
        <div className="actions"><button onClick={stopDialog}>{t("Cancel","取消")}</button><button className="primary" disabled={!copyName.trim()||busy} onClick={async()=>{const next=modal;setModal(null);if(await store.applyTheme(next.entry,copyName.trim())){setSelected(null);next.resolve(next.save?await store.save():true);}else next.resolve(false);}}>{modal.save?t("Copy & save","复制并保存"):t("Copy & apply","复制并应用")}</button></div>
      </>:modal?.kind==="guard"||modal?.kind==="launch"?<>
        <h2 id="workspace-dialog-title">{t("Unsaved changes","未保存的修改")}</h2><p>{modal.kind==="launch"?t("Save before launch, or launch the saved configuration while keeping this draft.","启动前保存，或使用已保存配置启动并保留草稿。"):t("Save your draft before continuing?","继续前是否保存草稿？")}</p>
        <div className="actions"><button onClick={stopDialog}>{t("Cancel","取消")}</button><button className="outline" onClick={async()=>{
          const next=modal;setModal(null);
          if(next.kind==="guard"){setInvalidFields(new Set());setSelected(null);auto.discard();}
          next.resolve(await runAction(next.action));
        }}>{modal.kind==="launch"?t("Launch saved","启动已保存配置"):t("Discard","放弃")}</button><button className="primary" disabled={invalidFields.size>0||!!current?.readOnly||busy} onClick={async()=>{
          const next=modal;setModal(null);
          if(await saveNow()){setSelected(null);next.resolve(await runAction(next.action));}else next.resolve(false);
        }}>{modal.kind==="launch"?t("Save and launch","保存并启动"):t("Save and continue","保存并继续")}</button></div>
      </>:null}
    </dialog>
  </>;
}
export default function App(){return new URLSearchParams(location.search).get("preview")==="1"?<DetachedPreview/>:<Editor/>}
