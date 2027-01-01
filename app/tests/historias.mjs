// Qué páginas son una historia y cómo se descarga lo que se ve en ellas.
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";

const scope = {};
new Function("self", readFileSync(new URL("../../extension/stories-core.js", import.meta.url), "utf8"))(scope);
const { storyOf, plan } = scope.dlStories;

const at = (u) => storyOf(u)?.network ?? null;
assert.equal(at("https://www.instagram.com/stories/ana/3570766765028588805/"), "instagram");
assert.equal(at("https://www.instagram.com/stories/highlights/18090946048123978/"), "instagram");
assert.equal(at("https://www.facebook.com/stories/123456/UzpfSVNDOjE=/"), "facebook");
assert.equal(at("https://www.tiktok.com/@ana/story/7000000000000000000"), "tiktok");
for (const no of [
  "https://www.instagram.com/p/abc/",
  "https://www.instagram.com/stories/",
  "https://instagram.com.malo.example/stories/ana/1/",
  "https://www.tiktok.com/@ana/video/7000000000000000000",
  "https://www.linkedin.com/feed/",
  "https://www.reddit.com/r/x/",
  "no es una dirección",
]) assert.equal(at(no), null, no);

const ig = "https://www.instagram.com/stories/ana/357/";
// Archivo a la vista: se baja tal cual.
assert.deepEqual(plan(ig, { tag: "IMG", src: "https://cdn.example/a.jpg" }), { kind: "direct", url: "https://cdn.example/a.jpg", referer: ig, title: "Historia de ana", filename: "Historia de ana 357.jpg" });
// Instagram no deja que la aplicación lea historias: sin archivo no se le pide.
assert.ok(plan(ig, { tag: "VIDEO", src: "blob:https://www.instagram.com/x" }).error);
// TikTok: la historia se pide como video normal.
assert.equal(plan("https://www.tiktok.com/@ana/story/70", { tag: "VIDEO", src: "blob:x" }).url, "https://www.tiktok.com/@ana/video/70");
// Facebook no permite pedir el video de una historia: se ofrece grabar.
assert.match(plan("https://www.facebook.com/stories/1/a/", { tag: "VIDEO", src: "blob:x" }).error, /Grabar/);
// Sin nada a la vista, o fuera de una historia.
assert.ok(plan(ig, null).error);
assert.ok(plan("https://www.instagram.com/p/abc/", { tag: "IMG", src: "https://cdn.example/a.jpg" }).error);
// Instagram: el archivo se pide a Instagram desde la propia pestaña, sin yt-dlp ni cookies copiadas.
new Function("self", readFileSync(new URL("../../extension/stories-ig.js", import.meta.url), "utf8"))(scope);
const igm = scope.dlInstagram;
const cdn = (n) => `https://scontent.cdninstagram.com/v/${n}?sig=1`;
const video = (pk, n, secs) => ({ pk, video_duration: secs, video_versions: [{ width: 360, url: cdn(n + "_low.mp4") }, { width: 1080, url: cdn(n + ".mp4") }], image_versions2: { candidates: [{ width: 1080, url: cdn(n + ".jpg") }] } });
const photo = (pk, n) => ({ pk, image_versions2: { candidates: [{ width: 320, url: cdn(n + ".jpg") + "&s=320" }, { width: 1080, url: cdn(n + ".jpg") }] } });
const calls = [];
const server = (bodies) => async (url, init) => {
  calls.push({ url, init });
  const hit = Object.entries(bodies).find(([k]) => url.includes(k));
  if (!hit) return { ok: false, status: 404, json: async () => ({}) };
  if (typeof hit[1] === "number") return { ok: false, status: hit[1], json: async () => ({}) };
  return { ok: true, status: 200, json: async () => hit[1] };
};
const origin = "https://www.instagram.com";

// El video que se ve: su dirección la tiene la propia página; no se pide nada a Instagram.
const none = () => "";
calls.length = 0;
let r = await igm.find(origin + "/stories/ana/", { tag: "VIDEO", src: "blob:x" }, server({}), () => cdn("v.mp4"));
assert.deepEqual(r, { tag: "VIDEO", src: cdn("v.mp4") });
// Una imagen: la versión más grande de las que ofrece la página.
r = await igm.find(origin + "/stories/highlights/181/", { tag: "IMG", src: cdn("f_s.jpg"), set: `${cdn("f_s.jpg")} 320w, ${cdn("f.jpg")} 1080w` }, server({}), none);
assert.deepEqual(r, { tag: "IMG", src: cdn("f.jpg") });
assert.equal((await igm.find(origin + "/stories/ana/", { tag: "IMG", src: cdn("g.jpg") }, server({}), none)).src, cdn("g.jpg"));
assert.equal(calls.length, 0);

// Si la página no la tiene y la dirección trae número, se pide ese elemento.
const get = (path, seen, bodies, page = none) => igm.find(origin + path, seen, server(bodies), page);
r = await get("/stories/ana/357/", { tag: "VIDEO", src: "blob:x" }, { "/api/v1/media/357/info/": { items: [video("357", "a", 9)] } });
assert.deepEqual(r, { tag: "VIDEO", src: cdn("a.mp4") });
assert.equal(calls.at(-1).init.credentials, "include");
assert.equal(calls.at(-1).init.headers["X-IG-App-ID"], "936619743392459");
assert.ok(calls.every((c) => c.url.startsWith(origin + "/api/v1/")));

// Errores claros, sin inventar un archivo.
const one = { tag: "VIDEO", src: "blob:x" };
assert.match((await get("/stories/ana/357/", one, { "/media/357/": 401 })).error, /Inicia sesión/);
assert.match((await get("/stories/ana/357/", one, { "/media/357/": 429 })).error, /Espera/);
assert.match((await get("/stories/ana/357/", one, { "/media/357/": { items: [] } })).error, /Grabar/);
assert.match((await get("/stories/ana/", one, {})).error, /Grabar/);
assert.match((await igm.find(origin + "/stories/ana/357/", one, async () => ({ ok: true, status: 200, json: async () => { throw new SyntaxError(); } }), none)).error, /Inicia sesión/);
// Una dirección que apunte fuera de Instagram no se descarga, venga de donde venga.
assert.ok((await get("/stories/ana/", one, {}, () => "https://malo.example/x.mp4")).error);
assert.ok((await get("/stories/ana/357/", one, { "/media/357/": { items: [{ pk: "357", video_versions: [{ width: 1, url: "https://malo.example/x.mp4" }] }] } })).error);

// La parte que mira dentro de la página: encuentra el archivo en los datos del reproductor.
const pageScope = {};
new Function("self", readFileSync(new URL("../../extension/stories-ig-page.js", import.meta.url), "utf8"))(pageScope);
const player = (data) => ({ "__reactFiber$x": { memoizedProps: {}, return: { memoizedProps: { implementations: [{ data: {} }, { data }] }, return: null } } });
assert.equal(pageScope.dlInstagramPage.sourceOf(player({ hdSrc: cdn("hd.mp4"), sdSrc: cdn("sd.mp4") })), cdn("hd.mp4"));
assert.equal(pageScope.dlInstagramPage.sourceOf(player({ sdSrc: cdn("sd.mp4") })), cdn("sd.mp4"));
assert.equal(pageScope.dlInstagramPage.sourceOf({}), "");

// El archivo lleva nombre propio para que dos historias no se pisen.
assert.equal(plan(ig, { tag: "VIDEO", src: cdn("a.mp4") }).filename, "Historia de ana 357.mp4");
console.log("historias: ok");
// Las versiones de la extensión y del instalador siguen a la de la aplicación.
const read = (p) => readFileSync(new URL("../../" + p, import.meta.url), "utf8");
const version = /^version = "([^"]+)"/m.exec(read("app/Cargo.toml"))[1];
assert.equal(JSON.parse(read("extension/manifest.json")).version, version);
assert.ok(read("installer/setup.nsi").includes(version));
assert.ok(!/\d+\.\d+\.\d+/.test(read("app/app.rc")), "app.rc no debe llevar la versión escrita a mano");
