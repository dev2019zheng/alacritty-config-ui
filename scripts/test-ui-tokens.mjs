// Contrast regression for semantic light/dark application tokens.
// This checks colors only; real native keyboard and assistive-tech tests remain separate.
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
const css = readFileSync(new URL("../src/styles.css", import.meta.url), "utf8");
const themesCss = readFileSync(new URL("../src/pages/colors-themes.css", import.meta.url), "utf8");
assert.match(themesCss, /\.themes-page \.tile:not\(:disabled\):hover \.tilemeta small\s*\{\s*color:\s*var\(--secondary\)/);
// A flex summary suppresses the browser's default marker; retain an explicit,
// semantic-token disclosure icon in both states and a visible keyboard focus ring.
const doctorCss = readFileSync(new URL("../src/ui/doctor.css", import.meta.url), "utf8");
const doctorTsx = readFileSync(new URL("../src/ui/ConfigDoctor.tsx", import.meta.url), "utf8");
assert.match(doctorTsx, /<ChevronDown\s+aria-hidden="true"[^>]+className="doctor-disclosure"/);
assert.match(doctorCss, /\.doctor-disclosure\{[^}]*color:var\(--secondary\)/);
assert.match(doctorCss, /\.doctor-item\[open\] \.doctor-disclosure\{[^}]*rotate\(180deg\)/);
assert.match(doctorCss, /\.doctor-item summary:focus-visible\{[^}]*outline:2px solid var\(--ring\)/);
const pairs = [
  ["text", "surface", 4.5], ["secondary", "surface", 4.5], ["muted", "surface", 4.5],
  ["secondary", "hover", 4.5], ["muted", "side", 4.5], ["muted", "app", 4.5], ["accent", "selected", 4.5],
  ["on", "accent", 4.5], ["stroke", "input", 3], ["ring", "surface", 3],
  ["danger", "surface", 4.5], ["success", "surface", 4.5], ["warn", "surface", 4.5],
];
function luminance(hex) {
  let value = hex.slice(1);
  if (value.length === 3) value = [...value].map(x => x + x).join("");
  assert.match(value, /^[0-9a-f]{6}$/i);
  return [0, 2, 4].map(offset => Number.parseInt(value.slice(offset, offset + 2), 16) / 255)
    .map(n => n <= .04045 ? n / 12.92 : ((n + .055) / 1.055) ** 2.4)
    .reduce((result, n, i) => result + n * [.2126, .7152, .0722][i], 0);
}
for (const [mode, selector] of [["light", ":root{"], ["dark", "[data-theme=dark]{"]]) {
  const block = css.split(selector)[1].split("}")[0];
  const tokens = Object.fromEntries(Array.from(block.matchAll(/--([\w-]+):\s*(#[0-9a-f]+)/gi), match => [match[1], match[2]]));
  for (const [fg, bg, min] of pairs) {
    assert(tokens[fg] && tokens[bg], `${mode}: missing token`);
    const [a, b] = [luminance(tokens[fg]), luminance(tokens[bg])].sort((a, b) => a - b);
    const contrast = (b + .05) / (a + .05);
    assert(contrast >= min, `${mode} ${fg}/${bg}: ${contrast.toFixed(2)} < ${min}`);
  }
}
console.log(`PASS: ${pairs.length * 2} core light/dark semantic token contrast checks`);
