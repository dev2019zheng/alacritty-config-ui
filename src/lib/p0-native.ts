import {invoke} from "@tauri-apps/api/core";
import type {Colors,ConfigStateDto,GraphRevision} from "../types/config";
import type {Translate} from "../ui/contracts";
import {isTauriRuntime} from "./commands";

export type SlotMode="light"|"dark";
export type SourceKey="saved"|"draft"|"themeTrial"|"builtin"|"autoSavedLight"|"autoSavedDark"|"autoDraftLight"|"autoDraftDark";
export type PreviewSource =
  | {kind:"saved"|"draft"|"builtin"}
  | {kind:"themeTrial";path:string}
  | {kind:"autoSlot";slot:SlotMode;draftColors?:Colors|null};
export interface SourceRequest {
  source:PreviewSource;
  revision:GraphRevision|null;
  profileId:string|null;
  editorGeneration:number;
}
export interface SourceStamp {
  kind:PreviewSource["kind"]; revision:GraphRevision|null; profileId:string|null;
  editorGeneration:number; sourceFingerprint:string; label:string;
  autoSlot:SlotMode|null; diskSlot:SlotMode|null; autoDraft:boolean;
}
export interface SourceOption {key:SourceKey;label:string;source:PreviewSource}
export interface SourceAccess {
  options:SourceOption[];
  preferred:SourceKey|null;
  generation:number;
  blocked:string|null;
  writableDraft:boolean;
  profileName:string|null;
  /** Build a current request without a native write or flush. */
  current:(key:SourceKey)=>SourceRequest|null;
  /** Opaque browser-only fingerprint for an exact post-adopt undo point. */
  draftIdentity:()=>string;
  /** Serialize a local draft to native memory only; return fresh immutable requests. */
  prepare:(keys:SourceKey[])=>Promise<SourceRequest[]>;
}
export function keyForStamp(stamp:SourceStamp):SourceKey {
  if(stamp.kind!=="autoSlot")return stamp.kind;
  return stamp.autoDraft?(stamp.autoSlot==="dark"?"autoDraftDark":"autoDraftLight"):(stamp.autoSlot==="dark"?"autoSavedDark":"autoSavedLight");
}
export function sameRequest(a:SourceRequest|null,b:SourceRequest|null):boolean {
  return !!a&&!!b&&JSON.stringify(a)===JSON.stringify(b);
}
export function sameScope(stamp:SourceStamp,request:SourceRequest|null):boolean {
  return !!request&&stamp.kind===request.source.kind&&
    (request.source.kind!=="autoSlot"||stamp.autoSlot===request.source.slot&&stamp.autoDraft===!!request.source.draftColors)&&
    stamp.editorGeneration===request.editorGeneration&&stamp.profileId===request.profileId&&JSON.stringify(stamp.revision)===JSON.stringify(request.revision);
}
export function stampLabel(stamp:SourceStamp,t:Translate):string {
  switch(stamp.kind) {
    case "saved":return t("Saved configuration","已保存配置");
    case "draft":return t("Current draft","当前草稿");
    case "themeTrial":return t("Theme trial","主题试览")+" · "+stamp.label;
    case "builtin":return t("Built-in values model","内置值模型");
    case "autoSlot":{
      const slot=stamp.autoSlot==="light"?t("Light","明亮"):t("Dark","暗黑");
      const kind=stamp.autoDraft?t("draft slot","草稿槽"):t("saved slot","已保存槽");
      const disk=stamp.diskSlot===null?t("no active disk slot","无活动磁盘槽"):stamp.autoSlot===stamp.diskSlot?t("active on disk","磁盘活动槽"):t("non-active on disk","磁盘非活动槽");
      return `${slot} · ${kind} · ${disk}`;
    }
    default:return t("Unrecognized source","无法识别的来源");
  }
}
/** No arbitrary input or control sequences are ever sent to native. Empty is
 * optional; an actual Unicode scalar (including a surrogate pair) or U+hex. */
export function parseSampleScalar(raw:string):{value:number|null;valid:boolean} {
  if(raw==="")return {value:null,valid:true};
  if(raw.length>8)return {value:null,valid:false};
  const match=/^U\+([0-9a-fA-F]{1,6})$/i.exec(raw);
  const points=Array.from(raw);
  const value=match?Number.parseInt(match[1],16):points.length===1?points[0].codePointAt(0)!:-1;
  if(value<0||value>0x10ffff||value>=0xd800&&value<=0xdfff||value>=0xfdd0&&value<=0xfdef||value>=0x2060&&value<=0x206f||(value&0xffff)>=0xfffe)return {value:null,valid:false};
  return /[\p{Cc}\p{Cf}\p{Cs}\p{Zl}\p{Zp}]/u.test(String.fromCodePoint(value))?{value:null,valid:false}:{value,valid:true};
}
export const codePointLabel=(point:number)=>"U+"+point.toString(16).toUpperCase().padStart(4,"0");
export function nativeError(error:unknown,t:Translate):string {
  const raw=error instanceof Error?error.message:typeof error==="string"?error:t("Native operation could not be completed.","原生操作未能完成。");
  // Keep errors local and bounded. Native operations return controlled messages;
  // never dump a process log/object into the UI, even in an unexpected failure.
  const text=raw.replace(/[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]/gu," ").replace(/\s+/g," ").trim().slice(0,180);
  const chinese=[
    [/stale|expired|source changed|revision|identity|changed while/i,"来源或身份已变化，请重新检查并准备。"],
    [/unsupported|version|not supported/i,"原生版本、平台或能力不受支持。"],
    [/executable|not found|binary|not installed/i,"无法验证所需的本机可执行程序。"],
    [/busy|another worker/i,"原生操作正在进行，请稍后再试。"],
    [/cancel/i,"操作已取消或取消尚未确认。"],
    [/timeout|timed out|limit/i,"原生操作超时或达到限额。"],
    [/permission|writab|access denied/i,"权限或文件归属无法安全确认。"],
    [/cleanup|close|ownership/i,"无法确认会话归属或清理，请检查自有会话。"],
    [/font|glyph|face/i,"原生字体检查未完成，请复查字体及来源。"],
    [/launch|spawn|start|helper/i,"原生试览未启动或样本未就绪。"],
  ] as const;
  if(/[\u3400-\u9fff]/u.test(text))return text;
  return t(text||"Native operation failed.",chinese.find(([pattern])=>pattern.test(text))?.[1]??"原生操作未完成，请重新检查来源后重试。");
}
function call<T>(name:string,args:Record<string,unknown>={}):Promise<T> {
  if(!isTauriRuntime)return Promise.reject(Error("The native desktop application is required."));
  return invoke<T>(name,args);
}
export type PreviewScene="colors"|"font"|"grid"|"cursor"|"search";
export type PreviewScenario="ordinary"|"configuredDimensions"|"configuredMode";
export type PreviewSide="single"|"a"|"b";
export interface NativePreviewPlan {
  id:string;stamp:SourceStamp;title:string;side:PreviewSide;executable:string;version:string;platform:string;scene:PreviewScene;scalar:number|null;
  scenario:PreviewScenario;visual:Record<string,unknown>;forced:string[];expiresAt:number;
}
export interface NativePreviewSession {
  id:string;stamp:SourceStamp;title:string;side:PreviewSide;version:string;platform:string;
  phase:"spawned"|"helperReady"|"windowUnconfirmed"|"failed"|"closed"|"expired";
  helperReady:boolean;windowVerified:boolean;stale:boolean;userObserved:boolean;cleanupPending:boolean;startedAt:number;expiresAt:number;error:string|null;
  pid:number|null;helperPid:number|null;
}
export const prepareNativePreview=(request:SourceRequest,scene:PreviewScene,scalar:number|null,scenario:PreviewScenario,executable:string|null,side:PreviewSide)=>
  call<NativePreviewPlan>("native_preview_prepare",{request,scene,scalar,scenario,executable,side});
export const startNativePreview=(planId:string,request:SourceRequest)=>call<NativePreviewSession>("native_preview_start",{planId,request});
export const cancelNativePreview=(planId:string)=>call<void>("native_preview_cancel",{planId});
export const statusNativePreview=(request:SourceRequest|null)=>call<NativePreviewSession[]>("native_preview_status",{request});
export const closeNativePreview=(sessionId:string)=>call<void>("native_preview_close",{sessionId});
export const observeNativePreview=(sessionId:string)=>call<void>("native_preview_observe",{sessionId});
export const closeAllNativePreviews=()=>call<void>("native_preview_close_all");

export type FaceRole="normal"|"bold"|"italic"|"boldItalic";
export interface FontRequest {
  role:FaceRole;family:string;style:string|null;familyOrigin:"explicit"|"inherited"|"default";styleOrigin:"explicit"|"automatic";
}
export interface FaceIdentity {id:string;family:string;style:string|null;postscriptName:string|null;fullName:string;index:number;variable:boolean|null;adoptable:boolean;fingerprint:string;contentSha256:string;evidence:string}
export interface GlyphCoverage {scalar:number;state:"present"|"missing"|"unknown";glyphId:number|null;builtinEligibility:"eligible"|"disabled"|"unknown"|"notApplicable"}
export interface FontFaceReport {
  requested:FontRequest;status:"exact"|"candidate"|"ambiguous"|"unknown"|"notInstalled";reason:string;
  selected:FaceIdentity|null;candidates:FaceIdentity[];coverage:GlyphCoverage[];covered:number;checked:number;unknown:number;
  mono:{metadata:boolean|null;unitsPerEm:number|null;advances:{scalar:number;em:number|null}[];toleranceEm:number;state:"monospaced"|"proportional"|"unknown"};
  fallback:"unknown";
}
export interface FontDoctorReport {reportId:string;sourceStamp:SourceStamp;checkedAtEpochMs:number;version:string|null;builtinBoxDrawing:boolean;faces:FontFaceReport[];sampleVersion:string;builtinEvidence:string;inventoryEvidence:string;scalar:number|null}
export const checkFontDoctor=(request:SourceRequest,scalar:number|null,jobId:string)=>call<FontDoctorReport>("font_doctor_check",{request,scalar,jobId});
export const cancelFontDoctor=(jobId:string)=>call<void>("font_doctor_cancel",{jobId});
export const validateFontDoctor=(reportId:string,request:SourceRequest)=>call<boolean>("font_doctor_validate",{reportId,request});
export const adoptFontDoctor=(reportId:string,candidateId:string,request:SourceRequest)=>call<{config:ConfigStateDto;undoId:string}>("font_doctor_adopt",{reportId,candidateId,request});
export const undoFontDoctor=(undoId:string,request:SourceRequest)=>call<ConfigStateDto>("font_doctor_undo",{undoId,request});

export function roleLabel(role:FaceRole,t:Translate) {
  return ({normal:t("Regular","常规"),bold:t("Bold","粗体"),italic:t("Italic","斜体"),boldItalic:t("Bold italic","粗斜体")})[role];
}
export function previewIsLive(session:NativePreviewSession):boolean {
  return session.cleanupPending===true||session.phase!=="closed"&&session.phase!=="expired"&&session.phase!=="failed";
}
