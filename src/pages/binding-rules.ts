import type { Binding } from "../types/config";
import type { RuntimeInfo } from "../ui/contracts";

export type BindingKind="keyboard"|"mouse";
export const ordinaryActions = [
  "ReceiveChar","None","Paste","Copy","IncreaseFontSize","DecreaseFontSize","ResetFontSize",
  "ScrollPageUp","ScrollPageDown","ScrollHalfPageUp","ScrollHalfPageDown","ScrollLineUp","ScrollLineDown","ScrollToTop",
  "ScrollToBottom","ClearHistory","Hide","Minimize","Quit","ClearLogNotice","SpawnNewInstance","CreateNewWindow","ToggleFullscreen",
  "ToggleMaximized","ClearSelection","ToggleViMode","SearchForward","SearchBackward"
];
export const viActions=[
  "Up","Down","Left","Right","First","Last","FirstOccupied","High","Middle","Low","SemanticLeft","SemanticRight","SemanticLeftEnd",
  "SemanticRightEnd","WordLeft","WordRight","WordLeftEnd","WordRightEnd","Bracket","ParagraphUp","ParagraphDown","ToggleNormalSelection",
  "ToggleLineSelection","ToggleBlockSelection","ToggleSemanticSelection","SearchNext","SearchPrevious","SearchStart","SearchEnd",
  "Open","CenterAroundViCursor","InlineSearchForward","InlineSearchBackward","InlineSearchForwardShort","InlineSearchBackwardShort",
  "InlineSearchNext","InlineSearchPrevious","SemanticSearchForward","SemanticSearchBackward"
];
export const newerViActions=["ParagraphUp","ParagraphDown","SemanticSearchForward","SemanticSearchBackward"];
export const searchActions=["SearchFocusNext","SearchFocusPrevious","SearchConfirm","SearchCancel","SearchClear","SearchDeleteWord","SearchHistoryPrevious","SearchHistoryNext"];
export const macActions=["ToggleSimpleFullscreen","HideOtherApplications","CreateNewTab","SelectNextTab","SelectPreviousTab","SelectTab1","SelectTab2","SelectTab3","SelectTab4","SelectTab5","SelectTab6","SelectTab7","SelectTab8","SelectTab9","SelectLastTab"];
export const unixActions=["CopySelection","PasteSelection"];
export const mouseActions=["ExpandSelection"];
export const mouseEvents=["Left","Right","Middle","Back","Forward","WheelUp","WheelDown"];
export const modifiers=["Command","Control","Option","Super","Shift","Alt"];
export const modes=["AppCursor","AppKeypad","Search","Alt","Vi"];
// Named keys commonly used with Winit, and its documented function/numpad names.
// Unknown existing names are left untouched rather than coerced into another key.
export const namedKeys=["Alt","AltGraph","CapsLock","Control","Fn","FnLock","NumLock","ScrollLock","Shift","Symbol","SymbolLock","Meta","Hyper","Super",
  "Enter","Tab","Space","ArrowDown","ArrowLeft","ArrowRight","ArrowUp","End","Home","PageDown","PageUp","Backspace","Clear","Copy","CrSel","Cut",
  "Delete","EraseEof","ExSel","Insert","Paste","Redo","Undo","Accept","Again","Attn","Cancel","ContextMenu","Escape","Execute","Find","Help","Pause",
  "Play","Props","Select","ZoomIn","ZoomOut","BrightnessDown","BrightnessUp","Eject","LogOff","Power","PowerOff","PrintScreen","Hibernate","Standby",
  "WakeUp","AllCandidates","Alphanumeric","CodeInput","Compose","Convert","FinalMode","GroupFirst","GroupLast","GroupNext","GroupPrevious","ModeChange",
  "NextCandidate","NonConvert","PreviousCandidate","Process","SingleCandidate","HangulMode","HanjaMode","JunjaMode","Eisu","Hankaku","Hiragana",
  "HiraganaKatakana","KanaMode","KanjiMode","Katakana","Romaji","Zenkaku","ZenkakuHankaku","AudioVolumeDown","AudioVolumeMute","AudioVolumeUp",
  "MediaPlayPause","MediaStop","MediaTrackNext","MediaTrackPrevious","MediaPlay","MediaPause","MediaFastForward","MediaRewind","BrowserBack",
  "BrowserFavorites","BrowserForward","BrowserHome","BrowserRefresh","BrowserSearch","BrowserStop","LaunchMail","LaunchMediaPlayer","LaunchApplication1",
  "LaunchApplication2",...Array.from({length:35},(_,i)=>"F"+(i+1)),...Array.from({length:10},(_,i)=>"Numpad"+i),"NumpadEnter","NumpadAdd","NumpadComma",
  "NumpadDecimal","NumpadDivide","NumpadEquals","NumpadSubtract","NumpadMultiply"];
function isUInt(value:unknown,max:number):boolean {
  return typeof value==="number"&&Number.isInteger(value)&&value>=0&&value<=max;
}
export function validEvent(event:unknown,kind:BindingKind):boolean {
  if(kind==="mouse")return isUInt(event,65535)||typeof event==="string"&&mouseEvents.includes(event);
  return isUInt(event,4294967295)||typeof event==="string"&&(
    [...event].length===1&&!/\p{C}/u.test(event)||namedKeys.includes(event)||/^Dead\(.\)$/u.test(event)
  );
}
export function parseEvent(raw:string,kind:BindingKind,numeric:boolean):string|number|null {
  if(numeric) {
    if(!/^\d+$/.test(raw.trim()))return null;
    const value=Number(raw);return validEvent(value,kind)?value:null;
  }
  const value=raw.trim()===""&&raw===" "?"Space":raw.trim();
  return validEvent(value,kind)?value:null;
}
export function splitTokens(value:unknown):string[]|null {
  if(value===undefined||value==="")return [];
  if(typeof value!=="string")return null;
  const parts=value.split("|").map(s=>s.trim());
  return parts.some(s=>!s)?null:parts;
}
export function validModifiers(value:unknown):boolean {
  const parts=splitTokens(value);
  return !!parts&&parts.every(x=>modifiers.includes(x));
}
export function validModes(value:unknown):boolean {
  const parts=splitTokens(value);
  return !!parts&&parts.every(x=>modes.includes(x.replace(/^~/,""))&&!parts.includes(x.startsWith("~")?x.slice(1):"~"+x));
}
export function knownActions(kind:BindingKind) {
  return [...ordinaryActions,...viActions,...searchActions,...macActions,...unixActions,...(kind==="mouse"?mouseActions:[])];
}
export function supportsAction(action:string,runtime:RuntimeInfo|null):boolean {
  const platform=runtime?.platform.toLowerCase()??"";
  if(newerViActions.includes(action)&&!runtime?.viActions)return false;
  if(macActions.includes(action)&&!(/mac|darwin/.test(platform)))return false;
  if(unixActions.includes(action)&&!(/linux|bsd|x11|wayland/.test(platform)))return false;
  return true;
}
export function supportsEvent(event:string|number,runtime:RuntimeInfo|null):boolean {
  return !["WheelUp","WheelDown"].includes(String(event))||!!runtime?.wheelBindings;
}
export function isSimple(binding:Binding,kind:BindingKind) {
  const allowed=new Set([kind==="keyboard"?"key":"mouse","mods","mode","action","chars"]);
  if(Object.keys(binding).some(k=>!allowed.has(k)))return false;
  if(!validEvent(kind==="keyboard"?binding.key:binding.mouse,kind)||!validModes(binding.mode)||!validModifiers(binding.mods))return false;
  const action=typeof binding.action==="string"&&knownActions(kind).includes(binding.action);
  const chars=typeof binding.chars==="string";
  return (action&&!Object.hasOwn(binding,"chars"))||(chars&&!Object.hasOwn(binding,"action"));
}
function canonicalMods(value:unknown) {
  return [...new Set((splitTokens(value)??[]).map(s=>s==="Command"?"Super":s==="Option"?"Alt":s))].sort().join("|");
}
export function conflicts(a:Binding,b:Binding,kind:BindingKind):boolean {
  const ea=kind==="keyboard"?a.key:a.mouse, eb=kind==="keyboard"?b.key:b.mouse;
  const normalize=(event:unknown)=>typeof event==="string"&&kind==="keyboard"&&[...event].length===1?event.toLocaleUpperCase():event;
  if(normalize(ea)!==normalize(eb)||canonicalMods(a.mods)!==canonicalMods(b.mods))return false;
  const x=splitTokens(a.mode),y=splitTokens(b.mode);
  if(!x||!y)return false;
  return !x.some(v=>y.includes(v.startsWith("~")?v.slice(1):"~"+v));
}
