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
assert.deepEqual(plan(ig, { tag: "IMG", src: "https://cdn.example/a.jpg" }), { kind: "direct", url: "https://cdn.example/a.jpg", referer: ig, title: "Historia de ana" });
// Video sin archivo (blob): la aplicación lo pide con la dirección de esa historia.
assert.deepEqual(plan(ig, { tag: "VIDEO", src: "blob:https://www.instagram.com/x" }), { kind: "video", url: ig, referer: ig, title: "Historia de ana" });
// TikTok: la historia se pide como video normal.
assert.equal(plan("https://www.tiktok.com/@ana/story/70", { tag: "VIDEO", src: "blob:x" }).url, "https://www.tiktok.com/@ana/video/70");
// Facebook no permite pedir el video de una historia: se ofrece grabar.
assert.match(plan("https://www.facebook.com/stories/1/a/", { tag: "VIDEO", src: "blob:x" }).error, /Grabar/);
// Sin nada a la vista, o fuera de una historia.
assert.ok(plan(ig, null).error);
assert.ok(plan("https://www.instagram.com/p/abc/", { tag: "IMG", src: "https://cdn.example/a.jpg" }).error);
console.log("historias: ok");
