import {useEffect,useRef,useState} from "react";
import {listen, emitTo, type UnlistenFn} from "@tauri-apps/api/event";
import {getCurrentWindow} from "@tauri-apps/api/window";
import {WebviewWindow} from "@tauri-apps/api/webviewWindow";
import type {EditorConfig} from "../types/config";
import type {Language} from "./contracts";
import {TerminalPreview} from "./TerminalPreview";
import {getInitialLanguage} from "./preferences";
import {isTauriRuntime} from "../lib/commands";
export interface PreviewSnapshot { revision:number; config:EditorConfig; name:string; language:Language; mode:"light"|"dark" }
const UPDATE="alacritty-draft-preview";
const READY="alacritty-preview-ready";
export async function publishPreview(snapshot:PreviewSnapshot) {
  if(isTauriRuntime){
    const pane=await WebviewWindow.getByLabel("terminal-preview");
    if(pane)await emitTo("terminal-preview",UPDATE,snapshot);
  }else{
    const channel=new BroadcastChannel(UPDATE);channel.postMessage(snapshot);channel.close();
  }
}
export async function connectPreview(getSnapshot:()=>PreviewSnapshot|null):Promise<UnlistenFn> {
  const send=()=>{const snapshot=getSnapshot();if(snapshot)void publishPreview(snapshot).catch(console.error);};
  if(isTauriRuntime)return listen(READY,send);
  const channel=new BroadcastChannel(READY);channel.onmessage=send;return ()=>channel.close();
}
function previewTitle(language:Language) {
  return language==="zh"?"Alacritty 预览":"Alacritty Preview";
}
function initialPreviewLanguage():Language {
  const language=new URLSearchParams(location.search).get("lang");
  return language==="zh"||language==="en"?language:getInitialLanguage();
}
export async function openPreviewWindow(language:Language) {
  const query=`?preview=1&lang=${language}`;
  if(isTauriRuntime){
    const existing=await WebviewWindow.getByLabel("terminal-preview");
    if(existing){await existing.setFocus();return;}
    const win=new WebviewWindow("terminal-preview",{url:`index.html${query}`,title:previewTitle(language),width:420,height:720,minWidth:320,minHeight:450});
    await new Promise<void>((resolve,reject)=>{void win.once("tauri://created",()=>resolve());void win.once("tauri://error",event=>reject(new Error(String(event.payload))))});
  }else{
    const win=window.open(query,"alacritty-preview","width=420,height=720");
    if(!win)throw new Error("Allow pop-up windows to open preview.");
  }
}
export function DetachedPreview(){
  const [snapshot,setSnapshot]=useState<PreviewSnapshot|null>(null);
  const [initialLanguage]=useState(initialPreviewLanguage);
  const language=snapshot?.language??initialLanguage;
  // Serialize native title updates so an older asynchronous request never wins.
  const titleUpdates=useRef<Promise<void>>(Promise.resolve());
  const receive=(next:PreviewSnapshot)=>setSnapshot(prior=>prior&&prior.revision>next.revision?prior:next);
  const [error,setError]=useState("");
  useEffect(()=>{
    let cleanup:UnlistenFn|undefined,disposed=false;
    if(isTauriRuntime){void listen<PreviewSnapshot>(UPDATE,e=>receive(e.payload)).then(async fn=>{if(disposed)fn();else{cleanup=fn;await emitTo("main",READY,{});}}).catch(e=>setError(String(e)));}
    else{const channel=new BroadcastChannel(UPDATE);channel.onmessage=e=>receive(e.data);cleanup=()=>channel.close();const ready=new BroadcastChannel(READY);ready.postMessage({});ready.close();}
    return ()=>{disposed=true;cleanup?.()};
  },[]);
  useEffect(()=>{
    const title=previewTitle(language);
    document.title=title;
    document.documentElement.lang=language==="zh"?"zh-CN":"en";
    if(isTauriRuntime)titleUpdates.current=titleUpdates.current
      .then(()=>getCurrentWindow().setTitle(title))
      .catch(e=>console.error("Could not update preview title:",e));
  },[language]);
  useEffect(()=>{
    if(snapshot){
      document.documentElement.dataset.theme=snapshot.mode;
      document.documentElement.style.colorScheme=snapshot.mode;
    }
  },[snapshot?.mode]);
  return <main style={{height:"100vh",overflow:"auto",padding:20,background:"var(--surface)"}}>{error?<p role="alert">{error}</p>:snapshot?<TerminalPreview config={snapshot.config} themeName={snapshot.name} t={(en,zh)=>snapshot.language==="zh"?zh:en} detached/>:<p role="status">{language==="zh"?"正在等待当前配置…":"Waiting for current configuration…"}</p>}</main>
}
