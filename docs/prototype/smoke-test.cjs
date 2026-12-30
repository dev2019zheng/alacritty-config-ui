// Offline design-prototype state smoke test. These DOM stubs do not verify native Tauri.
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const assert = require('node:assert/strict');
const markup = fs.readFileSync(path.join(__dirname, 'index.html'), 'utf8');
const script = markup.match(/<script>([\s\S]*?)<\/script>/)[1];
let exported;
const nodes = {}, listeners = {}, prefs = new Map();
function node(selector) {
  return nodes[selector] ??= {
    innerHTML: '', value: '', style: {}, hidden: false, dataset: {},
    classList: { toggle() {}, remove() {} }, setAttribute() {}, removeAttribute() {},
    showModal() { this.open = true; }, close() { this.open = false; }, checkValidity() { return true; }, remove() { this.removed = true; }, focus() { this.focused = true; }
  };
}
let context = {
  document: { querySelector: node, querySelectorAll: () => [], documentElement: { dataset: {} }, addEventListener: (event, fn) => listeners[event] = fn, createElement: () => ({ click() {} }) },
  window: { addEventListener() {} }, innerWidth: 1480, structuredClone,
  localStorage: { getItem(key) { return prefs.get(key) ?? null; }, setItem(key, value) { prefs.set(key,value); } }, matchMedia: () => ({ matches: false }),
  setTimeout: () => 0, clearTimeout() {}, Blob: class { constructor(parts) { exported = parts.join(''); } },
  URL: { createObjectURL() { return 'blob:demo'; }, revokeObjectURL() {} }, console
};
vm.createContext(context);
vm.runInContext(script, context);
const evaluate = expression => vm.runInContext(expression, context);
const click = (act, props = {}) => listeners.click({ target: { closest: () => ({ dataset: { act, ...props }, disabled: false, setAttribute() {} }) } });
assert.equal(evaluate('themes().length'), 174);
assert(node('#main').innerHTML.includes('quickstart'));
assert.equal(JSON.parse(prefs.get('alacritty-quick-start-v1')), 'offered');
// Simulate an embedded preview mounting again with the same persisted preference.
context = vm.createContext({ ...context });
vm.runInContext(script, context);
assert(node('#main').innerHTML.includes('quickstart'));
assert(node('#toolbar').innerHTML.includes('Guide'));
// New tour anchors are real controls, not simulated actions.
assert(script.includes("title:t('Open your config','打开配置')"));
assert(script.includes("title:t('Make it yours','探索其他设置')"));
const preGuide = evaluate('JSON.stringify(draft)');
click('guide-dismiss');
assert.equal(JSON.parse(prefs.get('alacritty-quick-start-v1')), 'skipped');
assert.equal(evaluate('JSON.stringify(draft)'), preGuide);
evaluate('renderPage()'); assert(!node('#main').innerHTML.includes('class="quickstart"'));
assert(node('#toolbar').innerHTML.includes('helpbutton'));
click('mode'); assert.equal(context.document.documentElement.dataset.theme, 'dark');
const saveEnabled = () => !/<button[^>]*data-act="save"[^>]*disabled/.test(node('#toolbar').innerHTML);
assert(!saveEnabled()); // Appearance mode changes an app preference only.
const original = evaluate('JSON.stringify(draft)');
click('theme', { id: 'github_light' });
assert(saveEnabled()); assert(node('#toolbar').innerHTML.includes('Theme not saved'));
assert.equal(evaluate('JSON.stringify(draft)'),original);
click('save'); assert(node('#modal').open); assert(node('#modal').innerHTML.includes('Copy & save theme'));
click('cancel'); assert(saveEnabled()); assert.equal(evaluate('JSON.stringify(draft)'),original);
click('theme', { id: 'tokyo_night' }); assert(!saveEnabled());
click('theme', { id: 'github_light' }); click('nav',{page:'colors'}); assert(!saveEnabled());
click('nav',{page:'themes'}); assert.equal(evaluate('selected'),evaluate('draft.theme'));
click('theme',{id:'sample_local_theme'}); assert(saveEnabled()); click('save');
assert.equal(evaluate('saved.theme'),'sample_local_theme'); assert(!saveEnabled());
click('theme',{id:'github_light'}); click('save'); node('#copyName').value='Direct save test'; click('confirm-copy-save');
assert.equal(evaluate('saved.themeName'),'Direct save test'); assert(!saveEnabled());
evaluate('draft.bg="#123456";sync()'); assert(saveEnabled()); click('save');
assert.equal(evaluate('saved.bg'),'#123456'); assert(!saveEnabled());
click('theme', { id: 'github_light' }); click('apply'); assert(node('#modal').open);
node('#copyName').value = 'Review sample'; click('confirm-copy'); assert(evaluate('dirty()'));
click('save'); assert(!evaluate('dirty()'));
for (const page of ['colors', 'window', 'font', 'terminal', 'config']) {
  click('nav', { page });
  assert(node('#main').innerHTML.includes('<h1>'));
  assert(node('#preview').innerHTML.includes('terminal-wrap'));
}
click('nav', { page: 'terminal' });
click('binding-add'); assert(node('#modal').open);
Object.assign(node('#bindingType'), { value: 'mouse' });
Object.assign(node('#bindingEvent'), { value: 'WheelUp' });
Object.assign(node('#bindingMods'), { value: 'Control' });
Object.assign(node('#bindingMode'), { value: '' });
Object.assign(node('#bindingAction'), { value: 'IncreaseFontSize' });
Object.assign(node('#bindingBehavior'), { value: 'action' });
Object.assign(node('#bindingChars'), { value: '' });
click('binding-confirm', { index: '-1' });
assert(evaluate('draft.bindings.some(x=>x.event==="WheelUp"&&x.action==="IncreaseFontSize")'));
click('binding-add');
for (const [key, value] of Object.entries({ bindingType: 'keyboard', bindingEvent: 'K', bindingMods: 'Control|Shift', bindingMode: '~Vi|Search', bindingBehavior: 'chars', bindingChars: 'sample text', bindingAction: 'Copy' })) node('#'+key).value = value;
click('binding-confirm', { index: '-1' }); assert(evaluate('draft.bindings.some(x=>x.chars==="sample text")'));
evaluate('draft.offsetX=2;draft.targetColumns=100;draft.dimAnsi[0]="#111111";draft.resizeIncrements=true;draft.startupMode="Maximized";draft.blinkInterval=300;draft.searchBg="#ffcc00"');
click('export'); assert(exported.includes('mouse = "WheelUp"')); assert(exported.includes('chars = "sample text"'));
if (process.argv[2]) fs.writeFileSync(process.argv[2], exported);
evaluate('scenarioVersion="0.15.1";scenarioPlatform="Linux Wayland"'); assert(!evaluate('ipcSupported()')); assert(!evaluate('resizeSupported()'));
evaluate('scenarioVersion="0.17.0"'); assert(evaluate('resizeSupported()')); assert(evaluate('ipcSupported()'));
click('runtime'); assert(node('#modal').innerHTML.includes('font.size')); click('cancel');
evaluate('draft.root="/etc/alacritty/alacritty.toml"'); assert(!evaluate('saveDemo()'));
click('copy-system'); assert(evaluate('draft.root.startsWith("~")'));
console.log('PASS: first-run invitation/dismissal and unchanged draft, six pages, two modes, selection/copy/save, binding actions/chars, version gates, read-only demo comparison and system copy, sample TOML export.');
