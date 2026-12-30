import { useEffect,useRef,useState } from "react";
import { ArrowDown,ArrowUp,Plus,Search,Trash2,Undo2,Pencil } from "lucide-react";
import type { Binding } from "../types/config";
import type { PageProps } from "../ui/contracts";
import {
  type BindingKind, conflicts,isSimple,knownActions,modifiers,modes,mouseEvents,namedKeys,parseEvent,
  searchActions,supportsAction,supportsEvent,validModes,validModifiers,viActions
} from "./binding-rules";

type Form = {index:number,kind:BindingKind,event:string,numeric:boolean,mods:string,mode:string,behavior:"action"|"chars",action:string,chars:string};
type Undo={kind:BindingKind,before:Binding[],after:string};
const event = (row:Binding,kind:BindingKind)=>kind==="keyboard"?row.key:row.mouse;
const rowLabel=(row:Binding,kind:BindingKind)=>[row.mods,String(event(row,kind)??"?")].filter(Boolean).join(" + ");
const newForm=(kind:BindingKind):Form=>({index:-1,kind,event:kind==="keyboard"?"":"Left",numeric:false,mods:"",mode:"",behavior:"action",action:"Copy",chars:""});
const encode=(rows:Binding[])=>JSON.stringify(rows);

export function BindingEditor({config,patch,t,runtime,busy}:PageProps) {
  const [kind,setKind]=useState<BindingKind>("keyboard"),[query,setQuery]=useState("");
  const [form,setForm]=useState<Form|null>(null),[error,setError]=useState(""),[warning,setWarning]=useState(false);
  const [undo,setUndo]=useState<Undo|null>(null);
  const dialog=useRef<HTMLDialogElement>(null);
  const rows=config.merged[kind].bindings;
  const source=(k:BindingKind)=>config.merged[k].bindings;
  useEffect(()=>{const el=dialog.current;if(form&&el&&!el.open)el.showModal();else if(!form&&el?.open)el.close();},[form]);
  useEffect(()=>{setForm(null);setUndo(null);},[config.rootPath]);
  function commit(k:BindingKind,next:Binding[]) {
    setUndo({kind:k,before:structuredClone(source(k)),after:encode(next)});
    patch(c=>{c[k].bindings=next});
  }
  function update<K extends keyof Form>(key:K,value:Form[K]) {
    setForm(f=>f?{...f,[key]:value}:f);setError("");setWarning(false);
  }
  function close(){setForm(null);setError("");setWarning(false);}
  function openEdit(index:number) {
    const row=rows[index],key=event(row,kind);
    if(!isSimple(row,kind))return;
    setError("");setWarning(false);setForm({
      index,kind,event:String(key??""),numeric:typeof key==="number",mods:row.mods??"",mode:row.mode??"",
      behavior:typeof row.chars==="string"?"chars":"action",action:row.action??"Copy",chars:row.chars??""
    });
  }
  function submit(e:React.FormEvent) {
    e.preventDefault();if(!form||busy)return;
    const trigger=parseEvent(form.event,form.kind,form.numeric);
    if(trigger===null){setError(t("Enter a valid key, scancode, or mouse event.","请输入合法按键、扫描码或鼠标事件。"));return;}
    if(!validModifiers(form.mods)){setError(t("Use valid modifiers separated by |.","使用有效修饰键，以 | 分隔。"));return;}
    if(!validModes(form.mode)){setError(t("Use valid mode names; ~ excludes a mode.","请输入合法模式名；~ 表示排除模式。"));return;}
    if(!supportsEvent(trigger,runtime)){setError(t("Wheel bindings require Alacritty 0.17 or later.","滚轮绑定需要 Alacritty 0.17 或更高版本。"));return;}
    if(form.behavior==="action") {
      if(!knownActions(form.kind).includes(form.action)||!supportsAction(form.action,runtime)){setError(t("Action is unavailable for the detected version or platform.","当前检测到的版本或平台不支持此动作。"));return;}
      if(viActions.includes(form.action)&&!form.mode.split("|").some(s=>s.trim()==="Vi")){setError(t("This action requires Vi mode.","此动作需要 Vi 模式。"));return;}
      if(searchActions.includes(form.action)&&!form.mode.split("|").some(s=>s.trim()==="Search")){setError(t("This action requires Search mode.","此动作需要 Search 模式。"));return;}
    }
    const binding:Binding={
      [form.kind==="keyboard"?"key":"mouse"]:trigger,
      ...(form.mods.trim()?{mods:form.mods.split("|").map(s=>s.trim()).join("|")}:{}),
      ...(form.mode.trim()?{mode:form.mode.split("|").map(s=>s.trim()).join("|")}:{}),
      ...(form.behavior==="action"?{action:form.action}:{chars:form.chars})
    };
    const current=source(form.kind);
    if(current.some((row,i)=>i!==form.index&&conflicts(row,binding,form.kind))&&!warning){setWarning(true);return;}
    const next=current.slice();
    if(form.index<0)next.push(binding);else next[form.index]=binding;
    commit(form.kind,next);close();
  }
  const readonlyRow=(row:Binding)=>!isSimple(row,kind)||!supportsEvent(event(row,kind) as string|number,runtime)||(typeof row.action==="string"&&!supportsAction(row.action,runtime));
  function move(index:number,delta:number) {
    const target=index+delta;
    if(target<0||target>=rows.length||readonlyRow(rows[index])||readonlyRow(rows[target]))return;
    const next=rows.slice();[next[index],next[target]]=[next[target],next[index]];commit(kind,next);
  }
  function remove(index:number) {if(!readonlyRow(rows[index])) commit(kind,rows.filter((_,i)=>i!==index));}
  function undoEdit() {
    if(!undo||encode(source(undo.kind))!==undo.after)return;
    patch(c=>{c[undo.kind].bindings=undo.before});setUndo(null);
  }
  const matches=rows.map((row,index)=>({row,index})).filter(({row})=>!query.trim()||JSON.stringify(row).toLowerCase().includes(query.toLowerCase().trim()));
  const labelKind=kind==="keyboard"?t("Keyboard","键盘"):t("Mouse","鼠标");
  return <section className="settings-bindings" aria-label={t("Keyboard and mouse bindings","键盘和鼠标绑定")}>
    <div className="settings-binding-toolbar">
      <div className="tabs" role="group" aria-label={t("Binding type","绑定类型")}>
        <button type="button" className={kind==="keyboard"?"active":""} aria-pressed={kind==="keyboard"} onClick={()=>{setKind("keyboard");setQuery("")}}>{t("Keyboard","键盘")}</button>
        <button type="button" className={kind==="mouse"?"active":""} aria-pressed={kind==="mouse"} onClick={()=>{setKind("mouse");setQuery("")}}>{t("Mouse","鼠标")}</button>
      </div>
      <div className="settings-binding-search"><Search size={15} aria-hidden="true"/><input type="search" aria-label={t("Search bindings","搜索绑定")} placeholder={t("Search bindings","搜索绑定")} value={query} onChange={e=>setQuery(e.target.value)}/></div>
      <button type="button" className="outline" disabled={busy||!undo||encode(source(undo.kind))!==undo.after} onClick={undoEdit}><Undo2 size={15}/>{t("Undo","撤销")}</button>
      <button type="button" className="outline" disabled={busy} onClick={()=>{setError("");setWarning(false);setForm(newForm(kind));}}><Plus size={15}/>{t("Add","添加")}</button>
    </div>
    {config.merged.general.import.length>0&&<p className="muted">{t("Imported bindings run in import order. Reorder within the original file; use Configuration to change file order. Save binding edits before changing imports.","导入的绑定按文件导入顺序执行；行排序保留原文件归属。跨文件顺序请在配置管理调整。修改导入前先保存绑定。")}</p>}
    <div className="settings-binding-list" aria-label={labelKind}>
      {!matches.length&&<p className="muted">{rows.length?t("No matching bindings.","没有匹配的绑定。"):t("No custom bindings. Alacritty uses default bindings.","暂无自定义绑定，Alacritty 使用默认绑定。")}</p>}
      {matches.map(({row,index})=>{
        const locked=readonlyRow(row);
        return <div className="bindingline settings-binding-row" key={index}>
          <div><code className="mono">{rowLabel(row,kind)}</code><small className="muted">{row.mode||t("All modes","全部模式")}</small></div>
          <div className="settings-binding-action"><code className="mono">{typeof row.chars==="string"?JSON.stringify(row.chars):row.action??("command" in row?t("External command","外部命令"):t("Custom","自定义"))}</code>
            {locked&&<small className="compat-message">{t("Read-only · original retained","只读 · 保留原值")}</small>}
            {locked&&<details><summary className="muted">{t("View original","查看原值")}</summary><pre>{JSON.stringify(row,null,2)}</pre></details>}
          </div>
          <div className="bindingactions">
            <button type="button" disabled={busy||locked} aria-label={t("Edit binding","编辑绑定")+" "+(index+1)} title={t("Edit","编辑")} onClick={()=>openEdit(index)}><Pencil size={15}/></button>
            <button type="button" disabled={busy||locked||index===0||readonlyRow(rows[index-1])} aria-label={t("Move up","上移")+" "+(index+1)} onClick={()=>move(index,-1)}><ArrowUp size={15}/></button>
            <button type="button" disabled={busy||locked||index===rows.length-1||readonlyRow(rows[index+1])} aria-label={t("Move down","下移")+" "+(index+1)} onClick={()=>move(index,1)}><ArrowDown size={15}/></button>
            <button type="button" disabled={busy||locked} aria-label={t("Remove binding","移除绑定")+" "+(index+1)} onClick={()=>remove(index)}><Trash2 size={15}/></button>
          </div>
        </div>;
      })}
    </div>
    <dialog ref={dialog} className="settings-binding-dialog" onCancel={e=>{e.preventDefault();close()}} onClick={e=>{if(e.target===dialog.current)close()}}>
      {form&&<form className="bindingform" onSubmit={submit}>
        <h2>{form.index<0?t("Add binding","新增绑定"):t("Edit binding","编辑绑定")}</h2>
        <div className="settings-binding-form-grid">
          <label>{t("Input type","输入类型")}<select value={form.numeric?"number":"name"} onChange={e=>{setForm(f=>f?{...f,numeric:e.target.value==="number",event:""}:f);setError("");setWarning(false);}}>
            <option value="name">{form.kind==="keyboard"?t("Named or character key","命名键或字符键"):t("Mouse event","鼠标事件")}</option>
            <option value="number">{form.kind==="keyboard"?t("Scancode","扫描码"):t("Numeric mouse event","数字鼠标事件")}</option>
          </select></label>
          <label>{t("Input","输入")}
            {form.kind==="mouse"&&!form.numeric?<select value={form.event} onChange={e=>update("event",e.target.value)}><option value="" disabled>{t("Choose event","选择事件")}</option>{mouseEvents.map(v=><option key={v} value={v} disabled={!supportsEvent(v,runtime)}>{v}{!supportsEvent(v,runtime)?" (0.17+)":""}</option>)}</select>:
              <input type="text" list={!form.numeric?"settings-named-keys":undefined} inputMode={form.numeric?"numeric":"text"} value={form.event} onChange={e=>update("event",e.target.value)} placeholder={form.numeric?"42":"F1, A, Я"} />}
            <datalist id="settings-named-keys">{namedKeys.map(v=><option key={v} value={v}/>)}</datalist>
          </label>
          <label>{t("Modifiers","修饰键")}<input value={form.mods} onChange={e=>update("mods",e.target.value)} placeholder="Control|Shift"/><small className="muted">{modifiers.join(" · ")}</small></label>
          <label>{t("Mode","模式")}<input value={form.mode} onChange={e=>update("mode",e.target.value)} placeholder="~Vi|Search"/><small className="muted">{modes.join(" · ")}; {t("~ excludes","~ 排除")}</small></label>
          <label>{t("Behavior","行为")}<select value={form.behavior} onChange={e=>update("behavior",e.target.value as Form["behavior"])}>
            <option value="action">{t("Built-in action","内建动作")}</option><option value="chars">{t("Characters","发送字符")}</option></select></label>
          {form.behavior==="action"?<label>{t("Action","动作")}<select value={form.action} onChange={e=>update("action",e.target.value)}>
              {knownActions(form.kind).map(action=><option key={action} value={action} disabled={!supportsAction(action,runtime)}>{action==="ReceiveChar"?"ReceiveChar · "+t("allow input","允许输入"):action==="None"?"None · "+t("block input","禁止动作"):action}{!supportsAction(action,runtime)?" · "+t("Unavailable","不可用"):""}</option>)}
            </select></label>:<label>{t("Characters","字符")}<textarea rows={2} value={form.chars} onChange={e=>update("chars",e.target.value)} /></label>}
        </div>
        {error&&<p role="alert" className="settings-field-error">{error}</p>}
        {warning&&<p role="alert" className="notice">{t("This shortcut overlaps an existing binding. Alacritty can run both in order. Apply again to keep both.","此快捷键与已有绑定重叠。Alacritty 可能依次执行全部动作，再次应用以保留。")}</p>}
        <div className="settings-binding-dialog-actions"><button type="button" className="outline" onClick={close}>{t("Cancel","取消")}</button><button type="submit" className="outline" disabled={busy}>{warning?t("Apply anyway","仍然应用"):t("Apply","应用")}</button></div>
      </form>}
    </dialog>
  </section>;
}
