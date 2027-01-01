// El botón sobre los videos respeta la posición, el estilo y el texto elegidos, dentro y fuera del video.
import { createRequire } from "node:module";
import assert from "node:assert";

const { chromium } = createRequire(import.meta.url)("playwright");
const file = (f) => new URL(`../../extension/${f}`, import.meta.url).pathname;
const browser = await chromium.launch();

async function open(prefs, video = "left:200px;top:80px;width:640px;height:360px", viewport = { width: 1280, height: 720 }) {
  const page = await browser.newPage({ viewport });
  await page.setContent(`<body style="margin:0;background:#fff"><video style="position:absolute;background:#123;${video}"></video></body>`);
  await page.evaluate((p) => {
    window.chrome = {
      storage: { local: { get: async (d) => ({ ...d, ...p }), set: async () => {} }, onChanged: { addListener: () => {} } },
      runtime: { sendMessage: async () => ({ ok: true, qualities: [] }) },
    };
    window.t = (s) => s;
  }, prefs);
  for (const f of ["trim.js", "content.js"]) await page.addScriptTag({ path: file(f) });
  const v = await page.locator("video").boundingBox();
  await page.mouse.move(v.x + v.width / 2, v.y + v.height / 2);
  const button = page.locator("#descargalo-boton button.main");
  await button.waitFor();
  return { page, button, v, box: await button.boundingBox() };
}

for (const position of ["xl", "xc", "xr"]) {
  const { page, v, box } = await open({ buttonPosition: position });
  assert.ok(box.y >= v.y + v.height, `${position}: debe quedar debajo del video`);
  if (position === "xl") assert.ok(Math.abs(box.x - v.x) < 2);
  if (position === "xr") assert.ok(Math.abs(box.x + box.width - (v.x + v.width)) < 2);
  await page.close();
}
{
  const { page, v, box, button } = await open({ buttonPosition: "sd" });
  assert.ok(box.x >= v.x + v.width, "al costado: fuera del video, a la derecha");
  await button.click();
  const menu = await page.locator("#descargalo-boton .menu").boundingBox();
  assert.ok(menu.x >= 0 && menu.x + menu.width <= 1280 && menu.y >= 0 && menu.y + menu.height <= 720, "el menú cabe en la ventana");
  await page.close();
}
{
  // Sin sitio debajo (video a pantalla completa) entra en el video en vez de salirse de la ventana.
  const { page, box } = await open({ buttonPosition: "xl" }, "left:0;top:0;width:1280px;height:720px");
  assert.ok(box.y + box.height <= 720 && box.y > 500);
  await page.close();
}
{
  const { page, v, box } = await open({ buttonPosition: "tl" });
  assert.ok(box.x === v.x + 10 && box.y === v.y + 10, "la posición de siempre no cambia");
  await page.close();
}
{
  const { page, button } = await open({ buttonText: "Bajar", buttonStyle: "ghost" });
  assert.match(await button.textContent(), /^Bajar/);
  assert.equal(await button.evaluate((b) => getComputedStyle(b).opacity), "0.35");
  await page.close();
}
{
  const { page, button } = await open({ buttonColor: "#f8fafc" });
  assert.equal(await button.evaluate((b) => getComputedStyle(b).color), "rgb(11, 17, 32)", "texto oscuro sobre color claro");
  await page.close();
}
if (process.env.CAPTURAS) {
  for (const [name, prefs] of [["debajo", { buttonPosition: "xr" }], ["costado", { buttonPosition: "sd", buttonStyle: "icon", buttonColor: "#dc2626" }]]) {
    const { page, button } = await open(prefs);
    if (name === "debajo") await button.click();
    await page.screenshot({ path: `${process.env.CAPTURAS}/${name}.png` });
    await page.close();
  }
}
await browser.close();
console.log("botón: ok");
