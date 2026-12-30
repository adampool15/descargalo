// Cada texto visible de la extensión tiene traducción al inglés.
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
import assert from "node:assert";

const dir = new URL("../../extension/", import.meta.url);
const { EN } = createRequire(import.meta.url)("../../extension/i18n.js");
const read = (f) => readFileSync(new URL(f, dir), "utf8");
const missing = new Set();
for (const file of ["popup.js", "options.js", "content.js", "background.js", "capture.js"]) {
  for (const [, key] of read(file).matchAll(/\bt\("((?:[^"\\]|\\.)*)"/g)) if (!(key in EN)) missing.add(key);
}
const sameInBoth = /^(Descárgalo|MP3|Video|Video 720p|Español|English|0:00|Audio|1080p|720p|480p|chrome:\/\/.*|brave:\/\/.*|[\d\W]*)$/;
for (const file of ["popup.html", "options.html"]) {
  const html = read(file).replace(/<(style|script)[\s\S]*?<\/\1>/g, "");
  const texts = [...html.matchAll(/>([^<]+)</g)].map((m) => m[1]).concat([...html.matchAll(/(?:title|aria-label|placeholder|alt)="([^"]+)"/g)].map((m) => m[1]));
  for (const text of texts.map((x) => x.replace(/\s+/g, " ").trim())) if (text && !sameInBoth.test(text) && !(text in EN)) missing.add(text);
}
assert.deepEqual([...missing], [], "faltan traducciones");
console.log("idiomas: ok");
