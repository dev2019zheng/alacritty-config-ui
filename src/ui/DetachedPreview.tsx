import {useEffect,useState} from "react";
import {listen, emitTo, type UnlistenFn} from "@tauri-apps/api/event";
import {WebviewWindow} from "@tauri-apps/api/webviewWindow";
import type {EditorConfig} from "../types/config";
import type {Language} from "./contracts";
import {TerminalPreview} from "./TerminalPreview";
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
export async function openPreviewWindow() {
  if(isTauriRuntime){
    const existing=await WebviewWindow.getByLabel("terminal-preview");
    if(existing){await existing.setFocus();return;}
    const win=new WebviewWindow("terminal-preview",{url:"index.html?preview=1",title:"Alacritty Preview",width:420,height:720,minWidth:320,minHeight:450});
    await new Promise<void>((resolve,reject)=>{void win.once("tauri://created",()=>resolve());void win.once("tauri://error",event=>reject(new Error(String(event.payload))))});
  }else{
    const win=window.open("?preview=1","alacritty-preview","width=420,height=720");
    if(!win)throw new Error("Allow pop-up windows to open preview.");
  }
}
export function DetachedPreview(){
  const [snapshot,setSnapshot]=useState<PreviewSnapshot|null>(null);
  const receive=(next:PreviewSnapshot)=>setSnapshot(prior=>prior&&prior.revision>next.revision?prior:next);
  const [error,setError]=useState("");
  useEffect(()=>{
    let cleanup:UnlistenFn|undefined,disposed=false;
    if(isTauriRuntime){void listen<PreviewSnapshot>(UPDATE,e=>receive(e.payload)).then(async fn=>{if(disposed)fn();else{cleanup=fn;await emitTo("main",READY,{});}}).catch(e=>setError(String(e)));}
    else{const channel=new BroadcastChannel(UPDATE);channel.onmessage=e=>receive(e.data);cleanup=()=>channel.close();const ready=new BroadcastChannel(READY);ready.postMessage({});ready.close();}
    return ()=>{disposed=true;cleanup?.()};
  },[]);
  useEffect(()=>{if(snapshot){document.documentElement.dataset.theme=snapshot.mode;document.documentElement.lang=snapshot.language}},[snapshot]);
  return <main style={{height:"100vh",overflow:"auto",padding:20,background:"var(--surface)"}}>{error?<p role="alert">{error}</p>:snapshot?<TerminalPreview config={snapshot.config} themeName={snapshot.name} t={(en,zh)=>snapshot.language==="zh"?zh:en} detached/>:<p role="status">Waiting for current configuration…</p>}</main>
}
