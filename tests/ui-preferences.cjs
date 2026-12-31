// Run the actual pure preference helpers against a session-local storage stub.
// Native relaunch, guide interaction and native window titles still need GUI tests.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const ts = require("typescript");
const source = fs.readFileSync("src/ui/preferences.ts", "utf8");
const compiled = ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS } }).outputText;
const storage = new Map();
let unavailable = false;
const localStorage = {
  getItem(key) {
    if (unavailable) throw new Error("Storage unavailable");
    return storage.get(key) ?? null;
  },
  setItem(key, value) {
    if (unavailable) throw new Error("Storage unavailable");
    storage.set(key, value);
  },
};
function mount() {
  const exports = {};
  vm.runInNewContext(compiled, { exports, require, localStorage, matchMedia: () => ({ matches: false }) });
  return exports;
}

let preferences = mount();
assert.equal(preferences.getInitialPage(), "themes");
for (const page of ["themes", "colors", "window", "font", "terminal", "config"]) {
  preferences.rememberPage(page);
  preferences = mount();
  assert.equal(preferences.getInitialPage(), page);
}
preferences.rememberPage("themes", "guide");
assert.equal(mount().getInitialPage(), "config");
preferences.rememberPage("config", "guide");
assert.equal(mount().getInitialPage(), "config");
preferences.rememberPage("unknown");
assert.equal(mount().getInitialPage(), "config");
storage.set("alacritty.ui.page", "unknown");
assert.equal(mount().getInitialPage(), "themes");
assert.equal(preferences.getInitialLanguage(), "en");
storage.set("alacritty.ui.language", "zh");
assert.equal(preferences.getInitialLanguage(), "zh");
storage.set("alacritty.ui.language", "bad");
assert.equal(preferences.getInitialLanguage(), "en");
unavailable = true;
assert.equal(preferences.getInitialPage(), "themes");
assert.equal(preferences.getInitialLanguage(), "en");
assert.doesNotThrow(() => preferences.rememberPage("config"));
console.log("PASS last-page preference, guide exclusion, invalid values, unavailable storage");

// Check the actual detached-window entry's initial UI, routing and native title option.
// SSR does not execute effects; native title synchronization needs a real window test.
const { createElement } = require("react");
const { renderToStaticMarkup } = require("react-dom/server");
const detachedCode = ts.transpileModule(fs.readFileSync("src/ui/DetachedPreview.tsx", "utf8"), {
  compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022, jsx: ts.JsxEmit.ReactJSX },
}).outputText;
let created;
class FakeWebviewWindow {
  static async getByLabel() { return null; }
  constructor(label, options) { created = { label, ...options }; }
  async once(event, callback) { if (event === "tauri://created") callback(); }
}
function detachedEntry(search) {
  const exports = {};
  vm.runInNewContext(detachedCode, {
    exports, location: { search }, URLSearchParams,
    require: id => {
      if (id === "@tauri-apps/api/event") return {};
      if (id === "@tauri-apps/api/window") return {};
      if (id === "@tauri-apps/api/webviewWindow") return { WebviewWindow: FakeWebviewWindow };
      if (id === "../lib/commands") return { isTauriRuntime: true };
      if (id === "./TerminalPreview") return {};
      if (id === "./preferences") return mount();
      return require(id);
    },
  });
  return exports;
}
(async () => {
  unavailable = false;
  storage.set("alacritty.ui.language", "en");
  const zh = detachedEntry("?preview=1&lang=zh");
  assert.match(renderToStaticMarkup(createElement(zh.DetachedPreview)), /正在等待当前配置/);
  await zh.openPreviewWindow("zh");
  assert.equal(created.url, "index.html?preview=1&lang=zh");
  assert.equal(created.title, "Alacritty 预览");
  assert.equal(created.label, "terminal-preview");
  storage.set("alacritty.ui.language", "zh");
  const en = detachedEntry("?preview=1&lang=en");
  assert.match(renderToStaticMarkup(createElement(en.DetachedPreview)), /Waiting for current configuration/);
  const fallback = detachedEntry("?preview=1&lang=unknown");
  assert.match(renderToStaticMarkup(createElement(fallback.DetachedPreview)), /正在等待当前配置/);
  await en.openPreviewWindow("en");
  assert.equal(created.url, "index.html?preview=1&lang=en");
  assert.equal(created.title, "Alacritty Preview");
  const cap = JSON.parse(fs.readFileSync("src-tauri/capabilities/detached-preview-title.json"));
  const generated = JSON.parse(fs.readFileSync("src-tauri/gen/schemas/capabilities.json"))[cap.identifier];
  assert.deepEqual(cap.windows, ["terminal-preview"]);
  assert.deepEqual(cap.permissions, ["core:window:allow-set-title"]);
  assert.deepEqual(generated.windows, cap.windows);
  assert.deepEqual(generated.permissions, cap.permissions);
  console.log("PASS detached preview initial language, title and scoped capability");
})().catch(error => { console.error(error); process.exitCode = 1; });
