// Real store entry point with deterministic native replies: coordination tests,
// not native file I/O or OS appearance verification.
const assert=require('node:assert/strict');
const fs=require('node:fs');
const ts=require('typescript');
const vm=require('node:vm');
const compiled=ts.transpileModule(fs.readFileSync('src/store/config.ts','utf8'),{compilerOptions:{module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022}}).outputText;
function config(root,epoch,font=12,background='#000000'){
  return {rootPath:root,basePath:null,activeThemePath:null,dirty:false,readOnly:false,backups:[],warnings:[],files:{},revision:{rootIdentity:{canonicalPath:root,fileIdentity:'fixture'},epoch:String(epoch),draftRevision:String(epoch),snapshotHashes:{}},merged:{font:{size:font},colors:{primary:{background}}}};
}
let native=config('/fixture/default.toml',1),saved=structuredClone(native),gate=false,race=true,stale=false,calls=[],writes=0;
const api={
  isTauriRuntime:true,
  async loadDefaultConfig(){return structuredClone(native)},
  async listThemes(){return []},async listThemeDiagnostics(){return []},async listSystemFontFaces(){return []},async detectRuntime(){return null},
  async setEditorActivity(busy){calls.push('gate:'+busy);if(busy&&race){race=false;native=config(native.rootPath,2,12,'#ffffff');saved=structuredClone(native);}gate=busy;return busy?structuredClone(native):null;},
  async updateConfig(merged){assert(gate);if(stale)throw Error('Profile binding changed');calls.push('stage');native={...native,dirty:true,merged:structuredClone(merged)};return structuredClone(native)},
  async saveConfig(){assert(gate);writes++;native={...native,dirty:false};saved=structuredClone(native);return structuredClone(native)},
  async copyToUser(path,merged){assert(gate);calls.push('copy');native={...config(path,5,merged.font.size,merged.colors.primary.background),dirty:true};return structuredClone(native)},
  async loadConfig(path){if(path==='/bad')throw Error('Failed load');native=config(path,7);saved=structuredClone(native);return structuredClone(native)},
};
const exp={};
vm.runInNewContext(compiled,{exports:exp,require:id=>id==='../lib/commands'?api:require(id),structuredClone,console,Date,JSON,Error,Promise,BigInt});
const state=()=>exp.useConfigStore.getState();
async function settled(){for(let i=0;i<50&&state().editing;i++)await new Promise(r=>setTimeout(r,1));assert(!state().editing);}
(async()=>{
  assert(await state().bootstrap());
  state().patchConfig(d=>{d.font.size=17});
  await settled();
  assert(gate);
  assert.equal(state().config.merged.colors.primary.background,'#ffffff','first draft adopts watcher state before editing');
  assert.equal(state().config.merged.font.size,17);
  assert(await state().save());
  assert.equal(saved.merged.colors.primary.background,'#ffffff');
  assert.equal(writes,1);
  await state().releaseEditor();assert(!gate);
  assert(await state().loadConfig('/fixture/work.toml'));
  assert.equal(state().acceptNativeState(config('/fixture/work.toml',2,99)),false,'late same-root native event ignored');
  assert.equal(state().config.merged.font.size,12);
  state().patchConfig(d=>{d.font.size=19});await settled();stale=true;
  assert.equal(await state().save(),false);assert.equal(state().config.merged.font.size,19);
  assert.equal(await state().loadConfig('/bad'),false);assert.equal(state().config.rootPath,'/fixture/work.toml');
  assert(await state().copyUser('/fixture/independent.toml'),'explicit rescue copies local draft despite stale old binding');
  assert.equal(state().config.rootPath,'/fixture/independent.toml');assert.equal(state().config.merged.font.size,19);
  assert.equal(writes,1,'copy staged only, no save on source');assert(calls.includes('copy'));
  console.log('PASS: gate acquisition after watcher, stale event rejection, failed switch and stale binding, independent draft rescue');
})().catch(e=>{console.error(e);process.exitCode=1});
