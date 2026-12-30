import {useState, type CSSProperties} from "react";
import type {CellColor, EditorConfig, ThemeEntryDto} from "../types/config";
import type {PreviewProps} from "./contracts";
import {automaticDimPalette} from "../pages/color-utils";

export function previewConfig(config:EditorConfig, selection:ThemeEntryDto|null):EditorConfig {
  if(!selection)return config;
  const {fragment}=selection;
  const draft=structuredClone(config);
  // A preset's omitted values inherit the current draft; never replace them with
  // default values merely because its typed DTO supplies defaults.
  if(selection.explicitFields){
    const walk=(target:Record<string,unknown>,source:Record<string,unknown>,prefix:string)=>{
      for(const [key,value] of Object.entries(source)){
        const path=prefix?prefix+"."+key:key;
        if(selection.explicitFields!.includes(path)){target[key]=structuredClone(value);}
        else if(value&&typeof value==="object"&&!Array.isArray(value)&&selection.explicitFields!.some(field=>field.startsWith(path+"."))){
          const obj=target[key];
          const nested=obj&&typeof obj==="object"&&!Array.isArray(obj)?obj as Record<string,unknown>:structuredClone(value) as Record<string,unknown>;
          walk(nested,value as Record<string,unknown>,path);target[key]=nested;
        }
      }
    };
    walk(draft as unknown as Record<string,unknown>,fragment as unknown as Record<string,unknown>,"");
  }else{
    if(fragment.window)draft.window={...draft.window,...fragment.window};
    if(fragment.font)draft.font={...draft.font,...fragment.font};
    if(fragment.colors)draft.colors={...draft.colors,...fragment.colors};
  }
  return draft;
}
export function TerminalPreview({config:c,themeName,t,detached}:PreviewProps) {
  const [focused,setFocused]=useState(true);
  const [vi,setVi]=useState(false);
  const [search,setSearch]=useState(false);
  const colors=c.colors, fg=colors.primary.foreground,bg=colors.primary.background;
  const resolve=(value:CellColor)=>value==="CellForeground"?fg:value==="CellBackground"?bg:value;
  const cursor=vi&&c.cursor.vi_mode_style!=="None"?c.cursor.vi_mode_style:c.cursor.style;
  const cc=vi?colors.vi_mode_cursor:colors.cursor;
  const fontSize=c.font.size*4/3;
  const thickness=Math.max(1,fontSize*c.cursor.thickness);
  const cycle=Math.max(10,c.cursor.blink_interval)*2;
  const face=(name:"normal"|"bold"|"italic"|"bold_italic"):CSSProperties=>{
    const f=c.font[name];
    const s=f.style.toLowerCase();
    return {fontFamily:`${JSON.stringify(f.family)}, ui-monospace, monospace`,fontWeight:s.includes("bold")?700:s.includes("light")?300:400,fontStyle:s.includes("italic")||s.includes("oblique")?"italic":"normal"};
  };
  const cursorStyle:CSSProperties={
    background:!focused&&c.cursor.unfocused_hollow&&cursor.shape==="Block"?"transparent":resolve(cc.cursor),
    border:!focused&&c.cursor.unfocused_hollow&&cursor.shape==="Block"?`1px solid ${resolve(cc.cursor)}`:undefined,
    width:cursor.shape==="Beam"?thickness:fontSize*.64,height:cursor.shape==="Underline"?thickness:fontSize,
    display:"inline-block",verticalAlign:"baseline",
    animation:cursor.blinking==="Always"||cursor.blinking==="On"?`terminal-cursor-blink ${cycle}ms step-end ${c.cursor.blink_timeout?Math.max(1,Math.ceil(c.cursor.blink_timeout*1000/cycle)):"infinite"}`:undefined,
  };
  const surface=(color:string)=>colors.transparent_background_colors?`color-mix(in srgb, ${color} ${c.window.opacity*100}%, transparent)`:color;
  const swatches=(palette:object)=><div className="ansi" style={{display:"grid",gridTemplateColumns:"repeat(8,1fr)",gap:3,margin:"5px 0"}}>{Object.entries(palette).map(([key,value])=><i key={key} title={`${key}: ${value}`} style={{height:15,background:value,borderRadius:2}}/>)}</div>;
  const dim=colors.dim??automaticDimPalette(colors.normal);
  return <div className="preview-body" style={{minWidth:0}}>
    <style>{"@keyframes terminal-cursor-blink{50%{opacity:0}}@media(prefers-reduced-motion:reduce){.preview-body i{animation:none!important}}"}</style>
    <div className="previewtitle"><strong>{themeName}</strong>{detached&&<small>{t("Detached preview","独立预览")}</small>}</div>
    <div className="terminal-wrap" style={{overflow:"hidden",borderRadius:8}}>
      {c.window.decorations!=="None"&&<div className="termbar" style={{display:"flex",justifyContent:"space-between",alignItems:"center",padding:"8px 12px",background:c.window.decorations==="Transparent"?bg:undefined,color:c.window.decorations==="Transparent"?fg:undefined}}><span>{c.window.decorations!=="Buttonless"?"● ● ●":""}</span><span>{c.window.dynamic_title?"~/project — zsh":c.window.title}</span><span/></div>}
      <div className="terminal" style={{background:`color-mix(in srgb, ${bg} ${c.window.opacity*100}%, transparent)`,color:fg,padding:`${c.window.padding.y}px ${c.window.padding.x}px`,fontSize,letterSpacing:c.font.offset.x,lineHeight:Math.max(1.1,1.55+c.font.offset.y/fontSize),...face("normal"),overflowX:"auto"}}>
        <div style={{whiteSpace:"nowrap"}}><b style={{color:colors.normal.green}}>~/project</b> <b style={{color:colors.normal.blue}}>main</b></div>
        <div>$ git status</div><div style={{color:colors.normal.green}}>✓ Working tree clean</div>
        <div style={{marginTop:14,color:colors.normal.blue}}>src/ <span style={{color:fg}}>Cargo.toml</span></div>
        <div><b style={{color:colors.normal.yellow}}>warning:</b> unused variable</div>
        <div style={{marginTop:12,position:"relative",left:c.font.glyph_offset.x,top:-c.font.glyph_offset.y}}>Normal text 0123</div>
        <div style={{...face("bold"),color:colors.draw_bold_text_with_bright_colors?(colors.primary.bright_foreground??fg):fg}}>Bold text 4567</div>
        <div style={face("italic")}>Italic text abcd</div><div style={face("bold_italic")}>Bold italic efgh</div>
        <div style={{marginTop:12}}>{swatches(colors.normal)}{swatches(colors.bright)}{swatches(dim)}</div>
        <div style={{color:colors.normal.cyan,marginTop:10}}>▁▂▃▄▅▆▇█ 🮂🮃</div>
        <span style={{color:resolve(colors.selection.text),background:surface(resolve(colors.selection.background))}}> selected text </span>
        {search&&<div style={{marginTop:8}}><span style={{color:resolve(colors.search.matches.foreground),background:surface(resolve(colors.search.matches.background))}}>match</span> <span style={{color:resolve(colors.search.focused_match.foreground),background:surface(resolve(colors.search.focused_match.background))}}>focused</span></div>}
        <pre style={{whiteSpace:"pre",lineHeight:1.15,fontFamily:c.font.builtin_box_drawing?"monospace":undefined,margin:"12px 0"}}>{"┌──────────┐\n│ Alacritty│\n└──────────┘"}</pre>
        <div><b style={{color:colors.normal.green}}>❯ </b><i aria-label={t("Cursor sample","光标样例")} style={cursorStyle}/></div>
      </div>
    </div>
    <div className="previewfooter">
      <button className="outline" aria-pressed={focused} onClick={()=>setFocused(v=>!v)}>{focused?t("Focused","已聚焦"):t("Unfocused","失焦")}</button>
      <button className="outline" aria-pressed={vi} onClick={()=>setVi(v=>!v)}>Vi: {vi?t("On","开启"):t("Off","关闭")}</button>
      <button className="outline" aria-pressed={search} onClick={()=>setSearch(v=>!v)}>{search?t("Hide search","隐藏搜索"):t("Search sample","搜索示例")}</button>
    </div>
    <p className="muted">{t("Appearance simulation • not a running terminal","外观模拟 · 非运行中的终端")}</p>
  </div>;
}
