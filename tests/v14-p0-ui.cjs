// Actual React components and Zustand store; controlled IPC fixtures exercise
// frontend coordination only. They do not prove Alacritty/font/native behavior.
const assert=require("node:assert/strict");
const fs=require("node:fs");
const path=require("node:path");
const ts=require("typescript");
const vm=require("node:vm");
const React=require("react");
const {create,act}=require("react-test-renderer");

let epoch=1,gate=false,waitGate=false,resumeGate,waitUpdate=false,resumeUpdate,nativeMutation=null,writes=0,updates=0;
const root="/scratch/profile.toml";
const face=(family,style)=>({family,style});
const fixture={rootPath:root,basePath:null,activeThemePath:null,dirty:false,readOnly:false,backups:[],warnings:[],
  revision:{rootIdentity:{canonicalPath:root,fileIdentity:"owned-fixture"},epoch:"1",draftRevision:"initial",snapshotHashes:{[root]:"saved"}},
  files:{root:{exists:true,writable:true,staged:false},base:null,theme:null},
  merged:{font:{size:12,normal:face("Mono","Regular"),bold:face("Mono","Bold"),italic:face("Mono","Italic"),bold_italic:face("Mono","Bold Italic")},
    keyboard:{bindings:[{key:"F12",chars:"#a95f25"}]},
    colors:{primary:{background:"#284059",foreground:"#F6F5F4"},selection:{text:"CellForeground",background:"#AABBCC"}}}};
let native=structuredClone(fixture);
const commands={
  isTauriRuntime:true,async loadDefaultConfig(){return structuredClone(native)},async listThemes(){return []},
  async listThemeDiagnostics(){return []},async listSystemFontFaces(){return []},async detectRuntime(){return null},
  async setEditorActivity(held){if(held&&waitGate){waitGate=false;await new Promise(r=>resumeGate=r)}gate=held;return held?structuredClone(native):null},
  async updateConfig(merged){
    assert(gate);updates++;
    if(waitUpdate){waitUpdate=false;await new Promise(r=>resumeUpdate=r);}
    // Reproduce native Rgb::Serialize exactly for the edited colors and serde's
    // possible map key ordering. User character/shell text is not normalized.
    const next=structuredClone(merged);
    next.colors.primary.background=next.colors.primary.background.toUpperCase();
    next.colors.selection.background=next.colors.selection.background.toUpperCase();
    next.keyboard.bindings=next.keyboard.bindings.map(row=>Object.fromEntries(Object.entries(row).sort(([a],[b])=>a.localeCompare(b))));
    if(nativeMutation){const mutate=nativeMutation;nativeMutation=null;mutate(next);}
    native={...native,dirty:true,merged:next,revision:{...native.revision,epoch:String(++epoch),draftRevision:"draft-"+updates}};
    return structuredClone(native);
  },
  async saveConfig(){writes++;throw Error("P0 must not Save")},
};
let calls=[],sessions=[],plans=new Map(),planCounter=0,sessionCounter=0,failSide=null,failCleanup=false,adoptPrevious=null;
function stamp(req){return {kind:req.source.kind,revision:req.revision,profileId:req.profileId,editorGeneration:req.editorGeneration,sourceFingerprint:"fixture",label:req.source.kind,autoSlot:null,diskSlot:null,autoDraft:false}}
const ipc=async(name,args)=>{
  calls.push({name,args:structuredClone(args)});
  if(name==="native_preview_status")return structuredClone(sessions);
  if(name==="native_preview_prepare"){
    const id="plan-"+ ++planCounter;
    const p={id,stamp:stamp(args.request),title:"Fixture "+id,side:args.side,executable:"/safe/alacritty",version:"0.17.0",platform:"Linux",scene:args.scene,scalar:args.scalar,scenario:args.scenario,
      forced:["Test fixture"],visual:{font:{size:args.request.source.kind==="saved"?12:native.merged.font.size}},expiresAt:Date.now()+60000};
    plans.set(id,p);return structuredClone(p);
  }
  if(name==="native_preview_cancel"){plans.delete(args.planId);return}
  if(name==="native_preview_start"){
    const p=plans.get(args.planId);assert(p);
    if(p.side===failSide)throw Error("fixture second launch refusal");
    const s={id:"session-"+ ++sessionCounter,stamp:p.stamp,title:p.title,side:p.side,version:p.version,platform:p.platform,phase:"helperReady",helperReady:true,windowVerified:false,stale:false,userObserved:false,cleanupPending:false,pid:100+sessionCounter,helperPid:200+sessionCounter,startedAt:Date.now(),expiresAt:Date.now()+60000,error:null};
    sessions.push(s);plans.delete(p.id);return structuredClone(s);
  }
  if(name==="native_preview_close"){
    sessions=sessions.map(s=>s.id===args.sessionId?{...s,phase:failCleanup?"failed":"closed",cleanupPending:failCleanup}:s);
    if(failCleanup)throw Error("Preview cleanup pending; retry Close");return
  }
  if(name==="font_doctor_check"){
    return {reportId:"r1",sourceStamp:stamp(args.request),checkedAtEpochMs:Date.now(),version:null,builtinBoxDrawing:true,
      faces:["normal","bold","italic","boldItalic"].map(role=>({
        requested:{role,family:"Mono",style:"Regular",familyOrigin:"explicit",styleOrigin:"explicit"},status:"candidate",reason:"automaticStyle",
        selected:null,candidates:[{id:"cand-"+role,family:"Resolved "+role,style:"Regular",postscriptName:"Resolved",fullName:"Resolved "+role,index:0,variable:false,adoptable:true}],
        coverage:[{scalar:65,state:"present",glyphId:1,builtinEligibility:"notApplicable"}],covered:1,checked:1,unknown:0,
        mono:{metadata:true,unitsPerEm:1000,advances:[{scalar:65,em:0.6}],toleranceEm:0.02,state:"monospaced"},fallback:"unknown"
      }))};
  }
  if(name==="font_doctor_validate")return true;
  if(name==="font_doctor_cancel")return;
  if(name==="font_doctor_adopt"){
    assert(gate);assert.equal(args.candidateId,"cand-bold");
    adoptPrevious=structuredClone(native);native=structuredClone(native);native.merged.font.bold=face("Resolved bold","Regular");native.dirty=true;native.revision={...native.revision,epoch:String(++epoch),draftRevision:"adopt"};
    return {config:structuredClone(native),undoId:"undo-token"};
  }
  if(name==="font_doctor_undo"){
    assert(gate);assert.equal(args.undoId,"undo-token");native={...structuredClone(adoptPrevious),revision:{...adoptPrevious.revision,epoch:String(++epoch),draftRevision:"undo"}};
    return structuredClone(native);
  }
  throw Error("Unexpected invoke "+name);
};
const cache=new Map(),windowFixture={setInterval:()=>1,clearInterval:()=>{},addEventListener:()=>{},removeEventListener:()=>{}};
class ElementStub{};
const documentFixture={activeElement:null};
function load(relative){
  const file=path.resolve(relative);if(cache.has(file))return cache.get(file);
  const out={};cache.set(file,out);
  const compiled=ts.transpileModule(fs.readFileSync(file,"utf8"),{compilerOptions:{module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022,jsx:ts.JsxEmit.ReactJSX}}).outputText;
  vm.runInNewContext(compiled,{exports:out,require:id=>{
    if(id.endsWith("/lib/commands")||id==="./commands")return commands;
    if(id==="@tauri-apps/api/core")return {invoke:ipc};
    if(id.endsWith(".css"))return {};
    if(id.startsWith(".")){let base=path.resolve(path.dirname(file),id);return load(fs.existsSync(base+".ts")?base+".ts":base+".tsx")}
    return require(id)
  },structuredClone,console,Date,JSON,Error,Promise,BigInt,Map,Set,globalThis,window:windowFixture,document:documentFixture,HTMLElement:ElementStub});return out;
}
const {useConfigStore}=load("src/store/config.ts");
const {useP0Sources}=load("src/ui/useP0Sources.ts");
const {parseSampleScalar}=load("src/lib/p0-native.ts");
const {NativePreviewLab}=load("src/ui/NativePreviewLab.tsx");
const {FontDoctor}=load("src/ui/FontDoctor.tsx");
const state=()=>useConfigStore.getState();
const t=en=>en;
const auto={managed:false,selectedSlot:"light",diskSlot:null,saved:{},draft:{},pending:false,dirty:false,policyKey:""};
let access,app,invalid=false,opening={scene:"font",scalar:""},profile={id:"p1"},builtin=null,stageMode="preview";
function Harness(){
  useConfigStore();
  access=useP0Sources({profile,builtIn:builtin,trial:null,auto,invalid,boundRoot:root,autoBusy:false},t);
  return stageMode==="preview"?React.createElement(NativePreviewLab,{opening,onClose:()=>{},sources:access,runtime:{version:"0.17.0",executable:"/safe/alacritty"},t,onDoctor:()=>{}}):
    React.createElement(FontDoctor,{sources:access,t,openNative:()=>{},stageExternal:state().stageExternal,reveal:1});
}
let reviewBodyFocus=0;
const node=element=>({open:false,showModal(){this.open=true},close(){this.open=false},scrollIntoView(){},focus(){if(element.props.className==="npl-scroll-body")reviewBodyFocus++}});
const find=(id)=>app.root.findByProps({"data-testid":id});
const all=(id)=>app.root.findAllByProps({"data-testid":id});
const click=async(id)=>{await act(async()=>{await find(id).props.onClick()})};
const choose=(id,value)=>act(()=>find(id).props.onChange({target:{value}}));
const waitFor=async(fn)=>{for(let i=0;i<30&&!fn();i++)await act(async()=>{await new Promise(r=>setTimeout(r,2))});assert(fn());};
const refresh=()=>act(()=>app.update(React.createElement(Harness)));
(async()=>{
  for(const v of ["😀","U+1F600","A","U+0041",""]){assert(parseSampleScalar(v).valid,v)}
  for(const v of ["\u001b","\u0085","\u202e","\u200d","\u2028","\ud800","\udc00","AA","U+110000","U+D800","U+FDD0","U+10FFFF","U+2065"]){assert(!parseSampleScalar(v).valid)}
  await state().bootstrap();
  act(()=>{app=create(React.createElement(Harness),{createNodeMock:node});});
  waitGate=true;act(()=>state().patchConfig(d=>{
    d.font.size=19;d.colors.primary.background="#a95f25";d.colors.selection.background="#c0ffee";
  }));
  await waitFor(()=>resumeGate);
  assert(access.blocked,"pending gate cannot freeze local projection");
  assert.equal(state().config.merged.font.size,12);
  assert.equal(state().queuedMerged.font.size,19);
  await act(async()=>{resumeGate();});
  await waitFor(()=>!state().editing);
  assert.equal(state().config.merged.font.size,19);
  assert.equal(native.merged.font.size,12);
  assert.equal(state().config.merged.colors.primary.background,"#a95f25","optimistic UI HEX case");
  assert.equal(native.merged.colors.primary.background,"#284059","disk/native saved source not changed");
  const originalRev=state().config.revision.epoch;
  let requests;
  await act(async()=>{requests=await access.prepare(["saved","draft"])});
  assert.equal(updates,1);assert.notEqual(requests[1].revision.epoch,originalRev);
  assert.equal(requests[0].revision.epoch,native.revision.epoch);
  assert.equal(requests[1].revision.draftRevision,"draft-1");
  assert.equal(requests[0].editorGeneration,requests[1].editorGeneration);
  assert.equal(state().config.merged.colors.primary.background,"#A95F25","native serialization acknowledged");
  assert.equal(state().config.merged.colors.selection.background,"#C0FFEE","CellColor also normalized by native");
  assert.equal(state().config.merged.keyboard.bindings[0].chars,"#a95f25","user binding text must not be case-normalized");
  assert.equal(writes,0);
  choose("npl-source","ab");await click("npl-prepare");
  assert.equal(all("npl-plan").length,2);assert.equal(calls.filter(c=>c.name==="native_preview_start").length,0);
  assert(reviewBodyFocus>0,"frozen review details receive accessible focus");
  assert.equal(find("npl-cancel-plan").parent.parent.type,"footer","cancel is outside the scrollable review content");
  assert.equal(find("npl-confirm").parent.parent.type,"footer","explicit start is outside the scrollable review content");
  assert.equal(calls.filter(c=>c.name==="native_preview_prepare").length,2);
  await click("npl-confirm");await waitFor(()=>all("npl-session").length===2);
  assert.equal(all("npl-session").filter(x=>x.props["data-phase"]==="helperReady").length,2);
  assert(find("npl-prepare").props.disabled,"capacity is enforced");
  act(()=>state().patchConfig(d=>{d.font.size=20}));
  assert(all("npl-session").every(x=>x.props["data-stale"]===true),"local unflushed edit marks old sessions stale");
  failCleanup=true;
  await act(async()=>{await all("npl-session-close")[0].props.onClick()});
  await waitFor(()=>all("npl-session").some(s=>s.props["data-cleanup-pending"]===true));
  assert(find("npl-prepare").props.disabled,"unresolved failed cleanup still occupies capacity");
  assert.equal(all("npl-session-close").length,2,"failed owned cleanup retains retry");
  failCleanup=false;
  await act(async()=>{await all("npl-session-close")[0].props.onClick()});
  await waitFor(()=>sessions.filter(s=>s.phase==="helperReady").length===1);
  await act(async()=>{await all("npl-session-close")[0].props.onClick()});
  await waitFor(()=>sessions.every(s=>s.phase==="closed"));
  choose("npl-source","draft");await click("npl-prepare");assert.equal(all("npl-plan").length,1);
  act(()=>state().patchConfig(d=>{d.font.size=21}));
  assert(find("npl-confirm").props.disabled,"stale review cannot start");
  await click("npl-cancel-plan");assert.equal(plans.size,0);
  const priorStarts=calls.filter(c=>c.name==="native_preview_start").length;
  choose("npl-source","ab");await click("npl-prepare");failSide="b";await click("npl-confirm");failSide=null;
  assert.equal(calls.filter(c=>c.name==="native_preview_start").length,priorStarts+2);
  assert(sessions.every(s=>s.phase==="closed"),"partial pair cleaned its own child only");
  assert.equal(plans.size,0);
  // Real changes during the memory-only roundtrip must still reject: a
  // genuinely different RGB, binding literal case change, and profile change
  // while the asynchronous update is in flight. No plan or launch is requested.
  const prepareCount=calls.filter(c=>c.name==="native_preview_prepare").length;
  act(()=>state().patchConfig(d=>{d.colors.primary.background="#112233"}));
  nativeMutation=d=>{d.colors.primary.background="#FF0000"};
  await act(async()=>{await assert.rejects(access.prepare(["saved","draft"]),/Source changed while preparing/)});
  act(()=>state().patchConfig(d=>{d.font.size=22}));
  nativeMutation=d=>{d.keyboard.bindings[0].chars="#A95F25"};
  await act(async()=>{await assert.rejects(access.prepare(["draft"]),/Source changed while preparing/)});
  waitUpdate=true;act(()=>state().patchConfig(d=>{d.font.size=23}));
  let pending;
  act(()=>{pending=access.prepare(["draft"]).then(()=>null,error=>error)});
  await waitFor(()=>resumeUpdate);
  profile={id:"different-profile"};refresh();
  await act(async()=>{resumeUpdate();assert.match(String(await pending),/Source changed while preparing/)});
  profile={id:"p1"};refresh();
  assert.equal(calls.filter(c=>c.name==="native_preview_prepare").length,prepareCount);
  assert.equal(writes,0);
  invalid=true;refresh();assert(access.blocked);assert.equal(access.current("draft"),null);invalid=false;refresh();
  act(()=>{stageMode="font";app.update(React.createElement(Harness))});
  await click("fd-run");await waitFor(()=>all("fd-face").length===4);
  assert.equal(all("fd-face-status").length,4);assert.equal(all("fd-coverage").length,4);
  assert.equal(calls.filter(c=>c.name==="font_doctor_adopt").length,0);
  const bold=all("fd-candidate").find(x=>x.props["data-face"]==="bold");
  await act(async()=>{bold.findByProps({"data-testid":"fd-adopt"}).props.onClick()});
  assert.equal(calls.filter(c=>c.name==="font_doctor_adopt").length,0);
  await click("fd-adopt-confirm");
  await waitFor(()=>all("fd-undo").length===1);
  assert.equal(state().config.merged.font.bold.family,"Resolved bold");
  assert.equal(state().config.merged.font.normal.family,"Mono");assert.equal(state().config.merged.font.italic.family,"Mono");
  assert.equal(writes,0);assert(!find("fd-undo").props.disabled);
  await click("fd-undo");assert.equal(state().config.merged.font.bold.family,"Mono");assert.equal(writes,0);
  // Builtin and transient identity are distinct, and no source is created.
  await act(async()=>{await state().switchConfig(async()=>null)});
  profile={id:"system-default"};builtin=fixture.merged;refresh();
  assert.deepEqual(Array.from(access.options,o=>o.key),["builtin"]);
  const built=(await access.prepare(["builtin"]))[0];assert.equal(built.profileId,"system-default");assert.equal(built.revision,null);
  act(()=>app.unmount());
  console.log("PASS: actual React P0 UI + store gate/flush native RGB normalization and fresh revision, genuine RGB/binding/profile changes rejected, explicit A/B confirmation, stale cancellation, pair cleanup, FD single-face confirm/undo, protected built-in source and Unicode validation. Mock IPC only, no native acceptance.");
})().catch(e=>{console.error(e);process.exitCode=1});
