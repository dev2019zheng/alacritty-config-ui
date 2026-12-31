import { useEffect, useRef, useState, type ReactNode } from "react";
import type { Translate } from "../ui/contracts";
import { parseNumber, type NumberRule } from "./settings-rules";
import "./settings.css";

export function PageHeading({title}:{title:string}) {
  return <header className="pagehead"><h1>{title}</h1></header>;
}
export function Group({title, children}:{title:string; children:ReactNode}) {
  return <section className="section"><h2>{title}</h2>{children}</section>;
}
export function AdvancedGroup({title, children}:{title:string; children:ReactNode}) {
  return <details className="advanced"><summary>{title}</summary><div className="advanced-body">{children}</div></details>;
}
export function Row({title, hint, children}:{title:string; hint?:string; children:ReactNode}) {
  return <div className="row"><div className="settings-label">{title}{hint&&<div className="muted">{hint}</div>}</div><div className="control settings-control">{children}</div></div>;
}
export type Option<T extends string> = {value:T; label:string; disabled?:boolean};
export function Choice<T extends string>({value, onChange, options, label, disabled}:{
  value:T; onChange:(value:T)=>void; options:readonly Option<T>[]; label:string; disabled?:boolean
}) {
  return <select aria-label={label} value={value} disabled={disabled} onChange={e=>onChange(e.target.value as T)}>
    {!options.some(x=>x.value===value)&&<option value={value} disabled>{value}</option>}
    {options.map(x=><option key={x.value} value={x.value} disabled={x.disabled}>{x.label}</option>)}
  </select>;
}
export function Toggle({value,onChange,label,disabled}:{value:boolean;onChange:(value:boolean)=>void;label:string;disabled?:boolean}) {
  return <button type="button" aria-label={label} className="switch" role="switch" aria-checked={value} disabled={disabled} onClick={()=>onChange(!value)} />;
}

export function Numeric({field,label,value,onChange,invalid,t,rule,slider,unit,disabled}:{
  field:string;label:string;value:number;onChange:(v:number)=>void;
  invalid:(field:string,invalid:boolean)=>void;t:Translate;rule:NumberRule;
  slider?:{min:number;max:number;step:number};unit?:string;disabled?:boolean;
}) {
  const [raw,setRaw]=useState(()=>String(value)), [bad,setBad]=useState(false);
  const callback=useRef(invalid); callback.current=invalid;
  const priorProp=useRef(value), desired=useRef(value), pending=useRef<number|null>(null), focused=useRef(false);
  useEffect(()=>{
    // React may deliver old value props while the first keystroke waits for the
    // native gate. An invalid→valid transition alone isn't a prop change, and
    // acknowledgement of an earlier digit must not rewrite the focused text.
    if(priorProp.current===value)return;
    priorProp.current=value;
    if(pending.current!==null){
      if(pending.current!==value)return;
      pending.current=null;
    }
    desired.current=value;
    if(!bad&&!focused.current)setRaw(String(value));
  },[value,bad]);
  useEffect(()=>()=>callback.current(field,false),[field]);
  function set(valueText:string) {
    setRaw(valueText);
    const next=parseNumber(valueText,rule);
    const error=next===null;
    setBad(error); callback.current(field,error);
    if(next!==null && next!==desired.current){desired.current=next;pending.current=next;onChange(next);}
  }
  function revert() {setRaw(String(desired.current));setBad(false);callback.current(field,false);}
  const errorId=field.replace(/\./g,"-")+"-error";
  const rangeLabel=label+" "+t("slider","滑杆");
  return <div className="settings-number">
    <div className="settings-number-entry">
      {slider&&<input type="range" aria-label={rangeLabel} min={Math.min(slider.min,value)} max={Math.max(slider.max,value)} step={slider.step}
        value={value} disabled={disabled} onChange={e=>set(e.target.value)}/>}
      <input type="text" className="settings-numeric-input" inputMode={rule.integer?"numeric":"decimal"} aria-label={label} value={raw}
        aria-invalid={bad||undefined} aria-describedby={bad?errorId:undefined} disabled={disabled}
        onChange={e=>set(e.target.value)} onKeyDown={e=>{if(e.key==="Escape"){e.preventDefault();revert();}else if(e.key==="ArrowUp"||e.key==="ArrowDown"){e.preventDefault();const n=desired.current+(e.key==="ArrowUp"?1:-1)*(slider?.step??1);if(parseNumber(String(n),rule)!==null)set(String(n));}}} onFocus={()=>{focused.current=true;}} onBlur={()=>{focused.current=false;if(!bad)setRaw(String(desired.current));}}/>
      {unit&&<span className="muted settings-unit">{unit}</span>}
    </div>
    {bad&&<div id={errorId} role="alert" className="settings-field-error">{rule.integer?t("Enter an integer","请输入整数"):t("Enter a number","请输入数字")} {rule.min}–{rule.max}{rule.forbidden?.length?"; "+t("not allowed:","不允许：")+" "+rule.forbidden.join(", "):""}. <button type="button" onClick={revert}>{t("Revert","还原")}</button></div>}
  </div>;
}
