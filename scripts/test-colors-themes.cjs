// Scoped F1 logic/markup test. No native file I/O or browser interactions.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const ts = require("typescript");
const React = require("react");
const { renderToStaticMarkup } = require("react-dom/server");
const compile = (module, filename) => module._compile(ts.transpileModule(fs.readFileSync(filename, "utf8"), {
  compilerOptions: { module: ts.ModuleKind.CommonJS, jsx: ts.JsxEmit.ReactJSX, esModuleInterop: true }
}).outputText, filename);
require.extensions[".ts"] = compile;
require.extensions[".tsx"] = compile;
require.extensions[".css"] = () => {};

const { normalizeHex, automaticDim, automaticDimPalette, resolveCell, themePalette, isCurrentTheme } = require("../src/pages/color-utils.ts");
const { ThemesPage } = require("../src/pages/ThemesPage.tsx");
const { ColorsPage } = require("../src/pages/ColorsPage.tsx");

assert.equal(normalizeHex(" #ABCdef "), "#abcdef");
assert.equal(normalizeHex("0xFaB001"), "#fab001");
assert.equal(normalizeHex("#12345"), null);
assert.equal(normalizeHex("#abcdef00"), null);
assert.equal(normalizeHex("red"), null);
assert.equal(automaticDim("#ffffff"), "#a8a8a8");
assert.equal(automaticDim("#000000"), "#000000");
const normal = { black: "#090909", red: "#aa2222", green: "#2daa2d", yellow: "#cccc44", blue: "#5050cc", magenta: "#aa44aa", cyan: "#50bcbc", white: "#aaaaaa" };
const bright = { ...normal, red: "#ff3333" };
const cursor = { text: "CellBackground", cursor: "CellForeground" };
const colors = {
  primary: { background: "#111111", foreground: "#eeeeee", dim_foreground: null, bright_foreground: null },
  normal, bright, dim: null, cursor, selection: { text: "CellForeground", background: "#123456" },
  vi_mode_cursor: cursor, search: {
    matches: { foreground: "CellBackground", background: "#eeeeee" },
    focused_match: { foreground: "CellForeground", background: "#334455" }
  }, draw_bold_text_with_bright_colors: false, transparent_background_colors: true,
};
assert.equal(automaticDimPalette(normal).green, automaticDim(normal.green));
assert.notEqual(automaticDimPalette(normal).green, normal.green);
assert.equal(resolveCell("CellForeground", colors), "#eeeeee");
assert.equal(resolveCell("CellBackground", colors), "#111111");
assert.equal(resolveCell("#112233", colors), "#112233");
const full = {
  name: "Same name", path: "/themes/one.toml", source: "BundledPreset", fragment: { colors, font: null, window: null }
};
const partial = {
  name: "Same name", path: "/custom/two.toml", source: "CustomTheme",
  explicitFields: ["colors.primary.foreground"],
  fragment: { colors: { ...colors, primary: { ...colors.primary, foreground: "#123456", background: "#ffffff" } }, font: null, window: null },
};
assert(isCurrentTheme(full, full.path));
assert(!isCurrentTheme(partial, full.path));
assert.equal(themePalette(full, colors).inherited, false);
const inherited = themePalette(partial, colors);
assert.equal(inherited.inherited, true);
assert.equal(inherited.foreground, "#123456");
assert.equal(inherited.background, colors.primary.background);
assert.deepEqual(inherited.normal, colors.normal);
const missing = { ...full, fragment: { ...full.fragment, colors: null } };
assert.equal(themePalette(missing, colors).inherited, true);
assert.deepEqual(themePalette(missing, colors).normal, colors.normal);

const original = JSON.stringify(colors);
const props = {
  config: { merged: { colors }, rootPath: "/fixture/alacritty.toml", basePath: null, activeThemePath: full.path, dirty: false },
  themes: [full, partial], fonts: [], selectedTheme: partial, selectTheme: () => assert.fail("render must not select"),
  patch: () => assert.fail("render must not mutate"), invalid: () => {}, runtime: null, busy: false, t: (english) => english
};
const themesMarkup = renderToStaticMarkup(React.createElement(ThemesPage, props));
assert(themesMarkup.includes("data-guide-invite-slot"));
assert(themesMarkup.includes("2 themes"));
assert(themesMarkup.includes("Includes inherited colors"));
assert.match(themesMarkup, /class="tile" aria-pressed="false"[^>]*one\.toml/);
assert.match(themesMarkup, /class="tile selected" aria-pressed="true"[^>]*two\.toml/);
assert.equal((themesMarkup.match(/class="current"/g) || []).length, 1);
assert(renderToStaticMarkup(React.createElement(ThemesPage, { ...props, themes: [] })).includes("No themes available"));
const english = renderToStaticMarkup(React.createElement(ColorsPage, props));
const chinese = renderToStaticMarkup(React.createElement(ColorsPage, { ...props, t: (_, zh) => zh }));
for (const name of ["Dim foreground", "Bright foreground", "Cursor text", "Selection background", "Vi cursor text", "Focused match background", "Draw bold text with bright colors"]) {
  assert(english.includes(name), name);
}
assert.equal((english.match(/class="palette-swatch/g) || []).length, 24);
assert(english.includes("CellForeground"));
assert(english.includes("CellBackground"));
assert(english.includes("Automatic dim colors"));
assert(chinese.includes("高级配色"));
assert(chinese.includes("自动计算暗淡颜色"));
assert(chinese.includes("Vi 光标文字"));
assert.equal(JSON.stringify(colors), original);

console.log("PASS: F1 HEX, aliases, automatic dim, exact paths, partial palette inheritance, real-data theme markup, colors controls (EN/ZH), no render mutation; native tests not run");
