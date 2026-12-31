// Scoped logic tests. Run with Node 18+ after npm ci. No config files touched.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const ts = require("typescript");
const cwd = path.resolve(__dirname, "..");
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "alacritty-f2-"));
function load(name) {
  const input = fs.readFileSync(path.join(cwd, "src/pages", name + ".ts"), "utf8");
  const js = ts.transpileModule(input, {
    compilerOptions: {module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022}
  }).outputText;
  const output=path.join(tmp,name+".cjs");
  fs.writeFileSync(output,js);
  return require(output);
}
try {
  const s=load("settings-rules"), b=load("binding-rules");
  assert.equal(s.parseNumber("0",{min:0,max:100}),0);
  assert.equal(s.parseNumber("100",{min:0,max:100}),100);
  assert.equal(s.parseNumber("0.5",{min:0,max:100}),0.5);
  assert.equal(s.parseNumber("-1",{min:0,max:100}),null);
  assert.equal(s.parseNumber("NaN",{min:0,max:100}),null);
  assert.equal(s.parseNumber("",{min:0,max:100}),null);
  assert.equal(s.parseNumber("1.5",{min:0,max:100,integer:true}),null);
  assert.equal(s.parseNumber("1",{min:0,max:4294967295,forbidden:[1]}),null);
  assert.equal(s.parseNumber("2",{min:0,max:4294967295,forbidden:[1]}),2);
  assert.equal(s.parseNumber("4294967296",{min:0,max:4294967295}),null);
  assert.equal(s.parseNumber("-128",{min:-128,max:127,integer:true}),-128);
  assert.equal(s.parseNumber("127",{min:-128,max:127,integer:true}),127);
  assert.equal(s.parseNumber("128",{min:-128,max:127,integer:true}),null);
  assert.equal(s.parseNumber("100000",{min:0,max:100000,integer:true}),100000);
  assert.equal(s.parseNumber("100001",{min:0,max:100000,integer:true}),null);
  assert.equal(s.chooseStyle(["Regular","Bold","Italic","Bold Oblique"],"Old","bold_italic"),"Bold Oblique");
  assert.equal(s.chooseStyle(["Regular","Bold"],"Bold","bold"),"Bold");
  assert.equal(s.chooseStyle([],"Old","normal"),"Old");
  assert.equal(b.parseEvent("42","keyboard",true),42);
  assert.equal(b.parseEvent("0","keyboard",false),"0");
  assert.equal(b.parseEvent("Я","keyboard",false),"Я");
  assert.equal(b.parseEvent("NumpadEnter","keyboard",false),"NumpadEnter");
  assert.equal(b.parseEvent("NoSuchKey","keyboard",false),null);
  assert.equal(b.parseEvent("WheelDown","mouse",false),"WheelDown");
  assert.equal(b.parseEvent("65536","mouse",true),null);
  assert.equal(b.parseEvent("-1","mouse",true),null);
  assert.equal(b.validModes("~Vi|Search"),true);
  assert.equal(b.validModes("Vi|~Vi"),false);
  assert.equal(b.validModifiers("Control | Shift"),true);
  assert.equal(b.validModifiers("Unknown"),false);
  assert.equal(b.supportsEvent("WheelUp",null),false);
  assert.equal(b.supportsEvent("WheelUp",{wheelBindings:true}),true);
  assert.equal(b.supportsAction("SemanticSearchForward",{platform:"Linux",viActions:false}),false);
  assert.equal(b.supportsAction("SemanticSearchForward",{platform:"Linux",viActions:true}),true);
  assert.equal(b.supportsAction("ToggleSimpleFullscreen",{platform:"Windows",viActions:true}),false);
  assert.equal(b.supportsAction("ToggleSimpleFullscreen",{platform:"macOS",viActions:true}),true);
  assert.equal(b.isSimple({key:"X",action:"Copy"},"keyboard"),true);
  assert.equal(b.isSimple({key:"X",chars:"\"\\中"},"keyboard"),true);
  assert.equal(b.isSimple({key:"X",command:{program:"fixture"}},"keyboard"),false);
  assert.equal(b.isSimple({key:"X",action:"Copy",custom:"preserve"},"keyboard"),false);
  assert.equal(b.isSimple({key:"X",action:"Unknown"},"keyboard"),false);
  assert.equal(b.conflicts({key:"A",mods:"Shift|Control",mode:"Vi"},{key:"a",mods:"Control|Shift"},"keyboard"),true);
  assert.equal(b.conflicts({key:"A",mods:"Control",mode:"Vi"},{key:"A",mods:"Control",mode:"~Vi"},"keyboard"),false);
  assert.equal(b.conflicts({key:"A",mods:"Control",mode:"Vi"},{key:"A",mods:"Shift",mode:"Vi"},"keyboard"),false);
  assert.equal(b.knownActions("keyboard").includes("ReceiveChar"),true);
  assert.equal(b.knownActions("keyboard").includes("None"),true);
  assert.equal(b.knownActions("keyboard").includes("ExpandSelection"),false);
  assert.equal(b.knownActions("mouse").includes("ExpandSelection"),true);
  console.log("F2 validation: PASS (numeric limits, font style selection, binding parsing, gates, known/unknown preservation, collisions)");
} finally {fs.rmSync(tmp,{recursive:true,force:true});}
