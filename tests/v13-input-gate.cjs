// Render the real Numeric field and use the real Zustand store with delayed IPC
// responses. This is deterministic UI coordination evidence, not native GUI/file I/O.
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const ts=require('typescript');
const vm=require('node:vm');
const React=require('react');
const {create,act}=require('react-test-renderer');
const copy=structuredClone;
let epoch=0;
const work='/fixture/work.toml',system='/fixture/default.toml';
function config(root,font,background){return {rootPath:root,basePath:null,activeThemePath:null,dirty:false,readOnly:false,backups:[],warnings:[],files:{},revision:{rootIdentity:{canonicalPath:root,fileIdentity:root},epoch:String(++epoch),draftRevision:'0',snapshotHashes:{}},merged:{font:{size:font},colors:{primary:{background}}}};}
const fixtures=new Map([[system,config(system,12,'#000000')],[work,config(work,18,'#112233')]]);
let native=copy(fixtures.get(system)),gate=false,pauseGate=false,resolveGate=null,writes=0;
const api={
  isTauriRuntime:true,
  async loadDefaultConfig(){return this.loadConfig(system)},
  async loadConfig(root){native=copy(fixtures.get(root));native.revision.epoch=String(++epoch);return copy(native)},
  async listThemes(){return []},async listThemeDiagnostics(){return []},async listSystemFontFaces(){return []},async detectRuntime(){return null},
  async setEditorActivity(busy){
    if(busy&&pauseGate){pauseGate=false;await new Promise(resolve=>{resolveGate=resolve});}
    gate=busy;return busy?copy(native):null;
  },
  async updateConfig(merged){assert(gate,'native update must hold edit gate');native={...native,merged:copy(merged),dirty:true};return copy(native)},
  async saveConfig(){assert(gate,'native save must hold edit gate');writes++;native={...native,dirty:false};fixtures.set(native.rootPath,copy(native));return copy(native)},
};
const cache=new Map();
function loadTs(relative){
  const file=path.resolve(relative);if(cache.has(file))return cache.get(file);
  const out={};cache.set(file,out);
  const compiled=ts.transpileModule(fs.readFileSync(file,'utf8'),{compilerOptions:{module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022,jsx:ts.JsxEmit.ReactJSX}}).outputText;
  vm.runInNewContext(compiled,{exports:out,require:id=>{
    if(id==='../lib/commands')return api;
    if(id.endsWith('.css'))return {};
    if(id.startsWith('.'))return loadTs(path.resolve(path.dirname(file),id+'.ts'));
    return require(id);
  },structuredClone,console,Date,JSON,Error,Promise,BigInt});return out;
}
const {useConfigStore,settingControlsBusy}=loadTs('src/store/config.ts');
const {Numeric}=loadTs('src/pages/setting-fields.tsx');
const state=()=>useConfigStore.getState();
function Editor(){
  const store=useConfigStore();const [invalid,setInvalid]=React.useState(false);
  if(!store.config)return null;
  const config=store.queuedMerged??store.config.merged;
  const controlsBusy=settingControlsBusy(store,'font',false);
  return React.createElement('fieldset',{disabled:controlsBusy},
    React.createElement(Numeric,{key:store.sessionKey,field:'font.size',label:'Font size',value:config.font.size,
      onChange:value=>store.patchConfig(draft=>{draft.font.size=value}),
      invalid:(_,bad)=>{if(bad)void store.holdEditor();setInvalid(bad)},
      t:english=>english,rule:{min:0.5,max:65535},slider:{min:8,max:36,step:0.5},disabled:controlsBusy}),
    React.createElement('button',{disabled:invalid||store.editing||store.loading||store.saving||!store.config.dirty},'Save'));
}
let rendered;
function text(){return rendered.root.findByProps({'aria-label':'Font size'});}
function slider(){return rendered.root.findByProps({'aria-label':'Font size slider'});}
function saveButton(){return rendered.root.findAllByType('button').find(n=>n.props.children==='Save');}
function input(raw){act(()=>text().props.onChange({target:{value:raw}}));}
async function settled(){await act(async()=>{for(let i=0;i<100&&state().editing;i++)await new Promise(r=>setTimeout(r,1));});assert(!state().editing,'edit queue settled');}
(async()=>{
  await state().bootstrap(()=>api.loadConfig(system));
  await state().loadConfig(work);
  act(()=>{rendered=create(React.createElement(Editor));});
  // First edit, then explicit discard and switch away/back (matching Linux smoke).
  act(()=>text().props.onFocus());input('');input('1');input('19');await settled();
  assert.equal(state().config.merged.font.size,19);assert(!saveButton().props.disabled);
  await act(async()=>{assert(await state().loadConfig(system));await state().releaseEditor();assert(await state().loadConfig(work));});
  assert.equal(text().props.value,'18');assert.equal(fixtures.get(work).merged.font.size,18);assert.equal(writes,0);
  // Deliberately hold the first edit gate until BOTH digits arrive. Neither
  // disabling the field nor resetting its raw value is allowed during this interval.
  pauseGate=true;act(()=>text().props.onFocus());input('');input('2');
  assert(state().editing);assert.equal(text().props.value,'2');assert.equal(text().props.disabled,false);
  assert.equal(rendered.root.findByType('fieldset').props.disabled,false);
  assert.equal(slider().props.value,2);assert.equal(state().config.merged.font.size,18,'tentative projected input is not accepted native draft');
  assert(saveButton().props.disabled);assert.equal(await state().save(),false);assert.equal(await state().loadConfig(system),false,'must not switch target while typing');
  input('20');assert.equal(text().props.value,'20');assert.equal(slider().props.value,20);assert.equal(state().config.merged.font.size,18);
  // Blur before IPC acknowledgement must not restore the old 18 either.
  act(()=>text().props.onBlur());assert.equal(text().props.value,'20');
  for(let i=0;i<100&&!resolveGate;i++)await new Promise(r=>setTimeout(r,1));assert(resolveGate);
  // A watcher update that won the race BEFORE the gate is fresh native state.
  native.merged.colors.primary.background='#445566';native.revision.epoch=String(++epoch);
  resolveGate();await settled();
  assert.equal(text().props.value,'20');assert.equal(slider().props.value,20);assert(!text().props['aria-invalid']);assert(!saveButton().props.disabled);
  assert.equal(state().config.merged.colors.primary.background,'#445566');
  await act(async()=>{assert(await state().save());});
  assert.equal(fixtures.get(work).merged.font.size,20);assert.equal(fixtures.get(system).merged.font.size,12);assert.equal(writes,1);
  // Fast valid edits that return to the original value must not leave a stale
  // earlier key in the queue if the native gate has not acknowledged yet.
  await act(async()=>{await state().releaseEditor();});resolveGate=null;pauseGate=true;
  act(()=>text().props.onFocus());input('2');input('20');
  for(let i=0;i<100&&!resolveGate;i++)await new Promise(r=>setTimeout(r,1));assert(resolveGate);resolveGate();await settled();
  assert.equal(state().config.merged.font.size,20);assert.equal(state().config.dirty,false);assert(saveButton().props.disabled);
  act(()=>rendered.unmount());
  // Isolate Numeric's own stale-prop effect, independent of the store's visual
  // projection. Delayed parent echoes must not replace the raw focused value.
  const submitted=[];
  const numeric=prop=>React.createElement(Numeric,{field:'font.size',label:'Font size',value:prop,
    onChange:n=>submitted.push(n),invalid:()=>{},t:english=>english,rule:{min:0.5,max:65535},disabled:false});
  act(()=>{rendered=create(numeric(18));});
  act(()=>text().props.onFocus());input('');input('2');
  assert.equal(text().props.value,'2','invalid→valid typing must not echo old prop 18');
  input('20');assert.equal(text().props.value,'20');assert.deepEqual(submitted,[2,20]);
  act(()=>rendered.update(numeric(2)));assert.equal(text().props.value,'20','earlier parent echo cannot overwrite later keystroke');
  act(()=>text().props.onBlur());assert.equal(text().props.value,'20','blur cannot restore older prop 2');
  act(()=>rendered.update(numeric(20)));assert.equal(text().props.value,'20');
  act(()=>rendered.unmount());
  console.log('PASS: rapid multi-key Numeric entry survives delayed editor gate, discard/return, focus blur, native watcher rebase, exact save and revert');
})().catch(error=>{console.error(error);process.exitCode=1});
