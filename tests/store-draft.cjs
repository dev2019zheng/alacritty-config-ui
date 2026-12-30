// Exercises the actual Zustand store entrypoint with deterministic, isolated IPC responses;
// does not count as native file I/O verification.
const assert=require('node:assert/strict');
const fs=require('node:fs');
const ts=require('typescript');
const vm=require('node:vm');
const file='src/store/config.ts';
const compiled=ts.transpileModule(fs.readFileSync(file,'utf8'),{compilerOptions:{module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022}}).outputText;
let disk={rootPath:'/fixture/alacritty.toml',basePath:null,activeThemePath:null,readOnly:false,dirty:false,backups:[],warnings:[],merged:{font:{size:12},window:{opacity:1}}};
let native=structuredClone(disk),calls=[],failLoad=false,failSave=false,failUpdate=false;
const api={
  async loadDefaultConfig(){return structuredClone(disk)},
  async loadConfig(){if(failLoad)throw Error('bad path');return structuredClone(disk)},
  async createConfig(){return structuredClone(disk)},
  async reloadConfig(){native=structuredClone(disk);return structuredClone(disk)},
  async listThemes(){return []},async listThemeDiagnostics(){return []},
  async listSystemFontFaces(){return []},async detectRuntime(){return null},
  async updateConfig(merged){calls.push('update');if(failUpdate)throw Error('invalid native value');native={...native,merged:structuredClone(merged),dirty:true};return structuredClone(native)},
  async saveConfig(){calls.push('save');if(failSave)throw Error('disk write failure');disk={...native,dirty:false};return structuredClone(disk)},
  async applyThemeEntry(entry){calls.push('stage');native={...native,activeThemePath:entry.path,dirty:true};return structuredClone(native)}
};
const exportsObj={};
vm.runInNewContext(compiled,{exports:exportsObj,require:id=>id==='../lib/commands'?api:require(id),structuredClone,console,Date,JSON,Error,Promise});
const store=exportsObj.useConfigStore;
(async()=>{
  assert.equal(await store.getState().bootstrap(),true);
  store.getState().patchConfig(d=>{d.font.size=15});
  store.getState().patchConfig(d=>{d.window.opacity=.75});
  assert.equal(store.getState().config.merged.font.size,15);
  assert.deepEqual(calls,[]); // no native writes while editing
  failLoad=true;
  assert.equal(await store.getState().loadConfig('/bad'),false);
  assert.equal(store.getState().config.merged.window.opacity,.75);
  failSave=true;
  assert.equal(await store.getState().save(),false);
  assert.equal(store.getState().config.dirty,true);
  assert.deepEqual(calls,['update','save']);
  failSave=false;
  assert.equal(await store.getState().save(),true);
  assert.equal(disk.merged.font.size,15);assert.equal(disk.merged.window.opacity,.75);
  assert.equal(store.getState().config.dirty,false);
  await store.getState().save();assert.deepEqual(calls,['update','save','save']);
  store.getState().patchConfig(d=>{d.font.size=16});
  store.getState().patchConfig(d=>{d.font.size=15});assert.equal(store.getState().config.dirty,false);
  store.getState().patchConfig(d=>{d.font.size=17});
  failUpdate=true;assert.equal(await store.getState().applyTheme({path:'/fixture/t.toml'}),false);assert(!calls.includes('stage'));
  failUpdate=false;assert.equal(await store.getState().applyTheme({path:'/fixture/t.toml'}),true);
  assert.equal(store.getState().config.activeThemePath,'/fixture/t.toml');assert.equal(disk.activeThemePath,null);
  assert.equal(await store.getState().save(),true);assert.equal(disk.activeThemePath,'/fixture/t.toml');assert.equal(disk.merged.font.size,17);
  console.log('PASS: local editing, load failure, failed native update/save, retry, revert/no-op, staged theme + explicit save');
})().catch(error=>{console.error(error);process.exitCode=1});
