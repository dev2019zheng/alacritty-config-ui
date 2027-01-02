import {useRef} from "react";
import type {Profile} from "../lib/profiles";
import type {ConfigStateDto,EditorConfig,ThemeEntryDto,Colors} from "../types/config";
import {useConfigStore} from "../store/config";
import type {Translate} from "./contracts";
import type {SourceAccess,SourceKey,SourceOption,SourceRequest,SlotMode} from "../lib/p0-native";
import {isTauriRuntime} from "../lib/commands";
import {ANSI_NAMES,normalizeHex} from "../pages/color-utils";

export interface AutoPreviewSources {
  managed:boolean;selectedSlot:SlotMode;diskSlot:SlotMode|null;
  saved:Partial<Record<SlotMode,Colors>>;
  draft:Partial<Record<SlotMode,Colors>>;
  pending:boolean;dirty:boolean;policyKey:string;
}
interface Input {
  profile:Profile|null; builtIn:EditorConfig|null; trial:ThemeEntryDto|null;
  auto:AutoPreviewSources;
  invalid:boolean; autoBusy:boolean; boundRoot:string|null;
}
function optionsFor(input:Input,config:ConfigStateDto|null,t:Translate):SourceOption[] {
  if(!config)return input.builtIn&&input.profile?.id==="system-default"
    ?[{key:"builtin",label:t("Built-in values model","内置值模型"),source:{kind:"builtin"}}]:[];
  const out:SourceOption[]=[];
  if(config.files.root.exists)out.push({key:"saved",label:t("Saved configuration","已保存配置"),source:{kind:"saved"}});
  out.push({key:"draft",label:t("Current draft","当前草稿"),source:{kind:"draft"}});
  if(input.trial)out.push({key:"themeTrial",label:t("Theme trial","主题试览")+" · "+input.trial.name,source:{kind:"themeTrial",path:input.trial.path}});
  for(const slot of ["light","dark"] as const){
    const suffix=slot==="light"?"Light":"Dark";
    const name=slot==="light"?t("Light","明亮"):t("Dark","暗黑");
    const state=input.auto.diskSlot===null?t("no active disk slot","无活动磁盘槽"):input.auto.diskSlot===slot?t("active on disk","磁盘活动槽"):t("non-active on disk","磁盘非活动槽");
    const selected=input.auto.selectedSlot===slot?t("selected","已选中"):"";
    if(input.auto.saved[slot])out.push({key:("autoSaved"+suffix) as SourceKey,label:[name,t("saved slot","已保存槽"),state,selected].filter(Boolean).join(" · "),source:{kind:"autoSlot",slot}});
    if(input.auto.draft[slot])out.push({key:("autoDraft"+suffix) as SourceKey,label:[name,t("draft slot","草稿槽"),state,selected].filter(Boolean).join(" · "),source:{kind:"autoSlot",slot,draftColors:input.auto.draft[slot]}});
  }
  return out;
}
/**
 * Native Rgb serialization is #RRGGBB uppercase; the UI HEX parser produces
 * lowercase. Native f32 fields also round at the DTO boundary. These are
 * representation changes, not different visual intent. Normalize only known
 * typed leaves, never arbitrary strings (e.g. a user binding's chars or
 * command), and keep array order and all other values intact.
 */
function colorFields<T extends object>(section:T|null|undefined,keys:readonly string[]):T|null|undefined {
  if(!section)return section;
  const result={...section} as Record<string,unknown>;
  for(const key of keys){
    if(typeof result[key]==="string"){
      const canonical=normalizeHex(result[key] as string);
      if(canonical!==null)result[key]=canonical;
    }
  }
  return result as T;
}
function canonicalColors(colors:Colors|null|undefined){
  if(!colors)return colors;
  return {...colors,
    primary:colorFields(colors.primary,["background","foreground","dim_foreground","bright_foreground"]),
    normal:colorFields(colors.normal,ANSI_NAMES),bright:colorFields(colors.bright,ANSI_NAMES),dim:colorFields(colors.dim,ANSI_NAMES),
    cursor:colorFields(colors.cursor,["text","cursor"]),vi_mode_cursor:colorFields(colors.vi_mode_cursor,["text","cursor"]),
    selection:colorFields(colors.selection,["text","background"]),
    search:colors.search&&{...colors.search,matches:colorFields(colors.search.matches,["foreground","background"]),focused_match:colorFields(colors.search.focused_match,["foreground","background"])}
  };
}
function canonicalModel(model:EditorConfig|null|undefined){
  if(!model)return model;
  const f32=(value:number)=>typeof value==="number"&&Number.isFinite(value)?Math.fround(value):value;
  return {...model,
    colors:canonicalColors(model.colors),
    font:model.font&&{...model.font,size:f32(model.font.size)},
    cursor:model.cursor&&{...model.cursor,thickness:f32(model.cursor.thickness)},
    window:model.window&&{...model.window,opacity:f32(model.window.opacity)}
  };
}
function canonicalAuto(auto:AutoPreviewSources){
  const slots=(values:AutoPreviewSources["saved"])=>Object.fromEntries(Object.entries(values).map(([key,value])=>[key,canonicalColors(value)]));
  return {...auto,saved:slots(auto.saved),draft:slots(auto.draft)};
}
// JSON maps may emerge in a different insertion order after Rust serde. Sort
// object keys only; don't reorder bindings or import arrays, or relax revision
// checks for a prepared/confirmed native request.
function intentJson(value:unknown):string {
  return JSON.stringify(value,(_key,v)=>v&&typeof v==="object"&&!Array.isArray(v)?
    Object.fromEntries(Object.keys(v).sort().map(key=>[key,v[key]])):v);
}
/** Generation is editor-local and changes with scope, pending visual changes,
 * theme trial and both Auto palettes. The graph revision remains native's
 * independent disk/draft identity; it is read after the memory-only flush. */
export function useP0Sources(input:Input,t:Translate):SourceAccess {
  const context=useRef(input);context.current=input;
  const translate=useRef(t);translate.current=t;
  const generation=useRef({key:"",value:0});
  const compute=()=>{
    const latest=useConfigStore.getState(),scope=context.current,config=latest.config;
    const currentProfile=config?scope.profile&&(scope.boundRoot===config.rootPath)?scope.profile.id:null:scope.builtIn?scope.profile?.id??null:null;
    const intent=intentJson([
      latest.sessionKey,currentProfile,config?.rootPath,config?.revision.rootIdentity,
      canonicalModel(latest.queuedMerged??config?.merged),config?.basePath,config?.activeThemePath,canonicalModel(scope.builtIn),
      scope.trial?.path,scope.trial?.fragment,scope.trial?.explicitFields,canonicalAuto(scope.auto),scope.invalid,latest.runtime?.executable,latest.runtime?.version
    ]);
    // A native memory-only flush can legitimately change the revision. Keep
    // generation accurate for existing frozen plans, but compare user intent
    // separately when preparing a *new* plan with that fresh revision.
    const key=JSON.stringify([intent,config?.revision,config?.dirty]);
    if(generation.current.key!==key)generation.current={key,value:generation.current.value+1};
    return {latest,scope,config,currentProfile,intent,generation:generation.current.value,
      options:optionsFor(scope,config,translate.current)};
  };
  const current=(key:SourceKey):SourceRequest|null=>{
    const now=compute();
    const option=now.options.find(value=>value.key===key);
    if(!option||now.scope.invalid||now.scope.auto.pending||now.scope.autoBusy||now.latest.editing||now.latest.loading)return null;
    return {source:structuredClone(option.source),revision:now.config?.revision?structuredClone(now.config.revision):null,
      profileId:now.currentProfile,editorGeneration:now.generation};
  };
  const draftIdentity=()=>{
    const n=compute();
    // A temporarily disabled input or pending view must not drop the token.
    // This still includes the full local (even not-yet-flushed) draft content,
    // revision and root/session/profile identity and relevant theme source.
    return JSON.stringify([n.latest.sessionKey,n.currentProfile,n.config?.revision,n.latest.queuedMerged??n.config?.merged,
      n.config?.basePath,n.config?.activeThemePath,n.config?.dirty,n.scope.trial?.path,n.scope.auto.draft,n.scope.auto.policyKey]);
  };
  const now=compute();
  const preferred:[SourceKey|null,SourceKey|null,SourceKey|null]=[
    now.scope.auto.selectedSlot==="light"?(now.scope.auto.draft.light?"autoDraftLight":now.scope.auto.saved.light?"autoSavedLight":null):(now.scope.auto.draft.dark?"autoDraftDark":now.scope.auto.saved.dark?"autoSavedDark":null),
    now.scope.trial?"themeTrial":null,now.config?"draft":null];
  const fallback=preferred.find(x=>now.options.some(o=>o.key===x))??now.options[0]?.key??null;
  const blocked=!isTauriRuntime?t("This feature requires the native desktop app. The appearance model stays available.","此功能需要原生桌面应用，外观模拟仍可使用。"):
    input.invalid?t("Fix invalid values before checking or trying them in Alacritty.","请先修正无效值，再检查或试览。"):
    input.auto.pending||now.latest.editing||now.latest.loading||now.latest.saving||input.autoBusy?t("Wait for the current editor operation to finish.","请等待当前编辑操作完成。"):
    !now.options.length?t("Open a configuration or choose the built-in Default model.","请打开配置或选择 Default 内置值模型。"):null;
  async function prepare(keys:SourceKey[]) {
    const before=compute(),tr=translate.current;
    if(!isTauriRuntime||before.latest.loading||before.latest.saving||before.latest.editing||before.scope.invalid||before.scope.auto.pending||before.scope.autoBusy)
      throw Error(tr("The current source is not ready.","当前来源尚未就绪。"));
    if(keys.some(key=>!before.options.some(o=>o.key===key)))throw Error(tr("Source no longer available. Choose again.","来源已不可用，请重新选择。"));
    // Saved and Draft alike freeze at the same fresh revision for A/B. This does
    // not call Save; the watcher/editor gate owns dirty state independently.
    if(before.config&&!(await before.latest.flushDraft()))throw Error(tr("Could not prepare the native draft.","无法准备原生草稿。"));
    const after=compute();
    if(after.intent!==before.intent||after.latest.loading||after.latest.saving||after.scope.autoBusy)
      throw Error(tr("Source changed while preparing. Review and try again.","准备时来源已改变，请复核并重试。"));
    const requests=keys.map(current);
    if(requests.some(x=>!x))throw Error(tr("Source changed. Review and try again.","来源已变化，请复核并重试。"));
    return requests as SourceRequest[];
  }
  return {options:now.options,preferred:fallback,generation:now.generation,blocked,profileName:now.currentProfile&&now.scope.profile?.id===now.currentProfile?now.scope.profile.name:null,
    writableDraft:!!now.config&&!now.config.readOnly&&!input.auto.dirty&&!input.trial,current,prepare,draftIdentity};
}
