// Capturas y copias de la página. Corre en el segundo plano: sigue aunque se cierre el panel.

/** Posiciones de desplazamiento para cubrir la página sin huecos; la última se solapa. */
function slicePlan(pageHeight, viewHeight, maxSlices = 25) {
  const out = [];
  for (let y = 0; out.length < maxSlices; y += viewHeight) {
    const top = Math.max(0, Math.min(y, pageHeight - viewHeight));
    out.push(top);
    if (top + viewHeight >= pageHeight) break;
  }
  return out;
}

const pause = (ms) => new Promise((r) => setTimeout(r, ms));
const run = async (tabId, func, ...args) => (await chrome.scripting.executeScript({ target: { tabId }, func, args }))[0].result;

async function dataUrl(blob) {
  const bytes = new Uint8Array(await blob.arrayBuffer());
  let text = "";
  for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return `data:${blob.type};base64,${btoa(text)}`;
}

function fileName(title, ext) {
  const clean = (title || "pagina").replace(/[<>:"\/\\|?*~\x00-\x1f]/g, "_").replace(/^[. ]+|[. ]+$/g, "").slice(0, 120) || "pagina";
  return `Descargalo/${clean}.${ext}`;
}

const save = (url, title, ext) => chrome.downloads.download({ url, filename: fileName(title, ext), conflictAction: "uniquify", saveAs: false });

/** Solo se fotografía la pestaña pedida: si la persona cambia de pestaña, se detiene. */
const sameDocument = (tab, active) => active?.id === tab.id && active.url === tab.url;

async function shot(tab) {
  const check = async () => {
    const [active] = await chrome.tabs.query({ active: true, windowId: tab.windowId });
    if (!sameDocument(tab, active)) throw new Error(t("La página cambió: captura cancelada"));
  };
  await check();
  const image = await chrome.tabs.captureVisibleTab(tab.windowId, { format: "png" });
  await check();
  return image;
}

async function captureVisible(tab) {
  await save(await shot(tab), `${tab.title} captura`, "png");
  return { ok: true, message: t("Captura guardada") };
}

async function captureFull(tab) {
  const page = await run(tab.id, () => {
    const d = document.documentElement;
    return { height: Math.max(d.scrollHeight, document.body?.scrollHeight || 0), view: innerHeight, x: scrollX, y: scrollY };
  });
  const tops = slicePlan(page.height, page.view);
  let canvas, context, scale;
  try {
    for (const [i, top] of tops.entries()) {
      // Las barras fijas solo salen en el primer tramo.
      await run(tab.id, (y, hide) => {
        document.documentElement.style.scrollBehavior = "auto";
        if (hide) {
          for (const e of document.querySelectorAll("body *")) {
            const position = getComputedStyle(e).position;
            if ((position === "fixed" || position === "sticky") && !e.dataset.dlHidden) {
              e.dataset.dlHidden = e.style.visibility || "-";
              e.style.setProperty("visibility", "hidden", "important");
            }
          }
        }
        scrollTo(0, y);
      }, top, i > 0);
      // El navegador permite como mucho dos capturas por segundo.
      await pause(550);
      const image = await createImageBitmap(await (await fetch(await shot(tab))).blob());
      if (!canvas) {
        scale = image.height / page.view;
        const height = Math.min(Math.round((tops.at(-1) + page.view) * scale), 30000);
        canvas = new OffscreenCanvas(image.width, height);
        context = canvas.getContext("2d");
      }
      context.drawImage(image, 0, Math.round(top * scale));
      image.close();
    }
  } finally {
    await run(tab.id, (x, y) => {
      for (const e of document.querySelectorAll("[data-dl-hidden]")) {
        e.style.visibility = e.dataset.dlHidden === "-" ? "" : e.dataset.dlHidden;
        delete e.dataset.dlHidden;
      }
      document.documentElement.style.scrollBehavior = "";
      scrollTo(x, y);
    }, page.x, page.y).catch(() => {});
  }
  await save(await dataUrl(await canvas.convertToBlob({ type: "image/png" })), `${tab.title} pagina completa`, "png");
  const cut = tops.at(-1) + page.view < page.height || canvas.height >= 30000;
  return { ok: true, message: cut ? "Guardada. La página era muy larga y se recortó" : t("Página completa guardada") };
}

async function saveHtml(tab) {
  const snap = await run(tab.id, snapshotPage);
  const origin = new URL(tab.url).origin;
  // La sesión solo viaja al mismo sitio: así no se guardan cosas privadas de otros dominios.
  const load = (url) => fetch(url, { credentials: new URL(url).origin === origin ? "include" : "omit", signal: AbortSignal.timeout(15000) });
  const { html, missing } = await assemblePage(snap, load);
  await save(await dataUrl(new Blob([html], { type: "text/html" })), tab.title, "html");
  return { ok: true, message: missing ? t("Página guardada. Algunos recursos no se pudieron incluir") : t("Página guardada") };
}

async function saveMarkdown(tab) {
  const text = await run(tab.id, markdownPage);
  await save(await dataUrl(new Blob([text], { type: "text/markdown" })), tab.title, "md");
  return { ok: true, message: t("Página guardada") };
}

let busy = false;
/** Una captura a la vez: dos a la vez se pisarían el desplazamiento. */
async function capture(mode, tabId) {
  if (busy) return { ok: false, error: t("Ya hay una captura en curso") };
  busy = true;
  try {
    const tab = await chrome.tabs.get(tabId);
    const action = { visible: captureVisible, full: captureFull, html: saveHtml, markdown: saveMarkdown }[mode];
    return await action(tab);
  } catch (e) {
    return { ok: false, error: t("No se pudo: ") + e.message };
  } finally {
    busy = false;
  }
}

if (typeof module !== "undefined") module.exports = { slicePlan, fileName };
