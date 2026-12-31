// Guardar la página en un solo HTML y en Markdown, sobre un Chromium real.
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const source = readFileSync(new URL("../../extension/page.js", import.meta.url), "utf8");
const { snapshotPage, assemblePage, markdownPage } = new Function("module", `${source}; return module.exports;`)({});
const respond = (type, body, ok = true) => ({ ok, headers: { get: () => type }, blob: async () => new Blob([body], { type }) });

// El armado no necesita navegador: hojas ajenas, rutas relativas y contenido que no toca.
const out = await assemblePage(
  { html: '<style>dlres:0:</style><img src="dlres:1:"><img src="dlres:2:">', resources: [{ url: "https://cdn.example/css/a.css", kind: "css" }, { url: "https://cdn.example/a.png", kind: "asset" }, { url: "http://router.example/", kind: "asset" }] },
  async (url) => {
    if (url.endsWith(".css")) return respond("text/css", "body{background:url(../f.png)}</style><script>");
    if (url.endsWith(".png")) return respond("image/png", "png");
    return respond("text/html", "<h1>panel privado</h1>");
  },
);
assert.ok(out.html.includes('src="data:image/png;base64,cG5n"'));
assert.ok(out.html.includes('url("data:image/png;base64,cG5n")'), "recurso dentro de la hoja");
assert.ok(!out.html.includes("</style><script>") && !out.html.includes("panel privado") && !out.html.includes("dlres:"));
assert.equal(out.missing, 1);
assert.equal((await assemblePage({ html: "dlres:0:", resources: [{ url: "https://a.example/big", kind: "asset" }] }, async () => respond("image/png", "12345"), { each: 2, total: 9 })).missing, 1);

let chromium;
try { ({ chromium } = createRequire(import.meta.url)("playwright")); } catch { console.log("pagina: armado correcto (sin Playwright, no se probó en navegador)"); process.exit(0); }
const browser = await chromium.launch();
const page = await browser.newPage();
await page.setContent(`<!doctype html><title>Prueba</title><style>h1{color:rgb(255,0,0)}</style>
<nav>menú</nav><article><h1 onclick="alert(1)">Título</h1><p>Texto <b>fuerte</b> y <a href="https://ejemplo.com/a (1)">enlace</a>.</p>
<ul><li>uno</li><li>dos</li></ul><table><tr><th>a</th></tr><tr><td>1</td></tr></table><pre>x = 1</pre>
<form><input type="password" value="secreta"><input type="hidden" value="token-csrf"><input type="text" value="mi dato"><textarea>borrador</textarea></form>
<a href="javascript:alert(2)">js</a><script>window.x=1</script></article>`);
const snap = await page.evaluate(snapshotPage);
for (const bad of ["<script", "onclick", "javascript:", "secreta", "token-csrf", "mi dato", "borrador"]) assert.ok(!snap.html.includes(bad), bad);
assert.ok(snap.html.includes("Content-Security-Policy") && snap.html.includes("rgb(255, 0, 0)"));
const md = await page.evaluate(markdownPage);
for (const part of ["# Título", "Texto **fuerte** y [enlace](https://ejemplo.com/a%20%281%29).", "- uno\n- dos", "| a |\n| --- |\n| 1 |", "```\nx = 1\n```"]) assert.ok(md.includes(part), `${part}\n---\n${md}`);
assert.ok(!md.includes("menú") && !md.includes("secreta"));
await browser.close();
console.log("pagina: correcto");
