const ts=require('typescript'),vm=require('node:vm'),fs=require('node:fs'),assert=require('node:assert/strict');
const output=ts.transpileModule(fs.readFileSync('src/pages/runtime-compare.ts','utf8'),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.CommonJS}}).outputText;
const exportsObj={};vm.runInNewContext(output,{exports:exportsObj});
const result=exportsObj.compareRuntimeSection({primary:{fg:'#aabbcc',bg:'#000000'},size:12,keyboard:[],unset:null},{primary:{fg:'0xAABBCC',bg:'#000000'},size:13,unset:null},'config');
assert.equal(result[0].status,'match');assert.equal(result[1].status,'match');assert.equal(result[2].status,'different');assert.equal(result[3].status,'missing');assert.equal(result[4].status,'match');
assert.equal(exportsObj.compareRuntimeSection({bindings:[{a:1,b:2}]},{bindings:[{b:2,a:1}]},'keyboard')[0].status,'match');
console.log('PASS: runtime comparison distinguishes actual differences, missing values, explicit null, HEX spelling and object ordering');
