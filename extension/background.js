importScripts("i18n.js", "capture.js", "page.js", "stories-core.js");

const APP = "http://127.0.0.1:47800";
const DEFAULTS = { cookies: true, youtubeCookies: false, capture: false, button: true, languages: "es,en", buttonClick: "menu" };

const settings = async () => ({ ...DEFAULTS, ...(await chrome.storage.local.get(DEFAULTS)) });

async function app(path, body) {
  const r = await fetch(APP + path, { method: "POST", body: JSON.stringify(body || {}) });
  const data = await r.json();
  if (!r.ok) throw new Error(data.error || r.status);
  return data;
}

function notify(message) {
  chrome.notifications.create({ type: "basic", iconUrl: "icon128.png", title: "Descárgalo", message });
}

const isHttp = (u) => /^https?:\/\//i.test(u || "");
const isYouTube = (u) => /^https?:\/\/([^/]+\.)?(youtube\.com|youtu\.be|googlevideo\.com)\//i.test(u || "");

// ---------- Envío a la aplicación ----------
async function cookiesFor(urls) {
  const seen = new Map();
  for (const url of urls.filter(isHttp)) {
    for (const c of await chrome.cookies.getAll({ url })) {
      seen.set(`${c.domain}|${c.path}|${c.name}`, {
        domain: c.domain, hostOnly: c.hostOnly, path: c.path, secure: c.secure,
        expirationDate: c.expirationDate, name: c.name, value: c.value,
      });
    }
  }
  return [...seen.values()];
}

async function prepare(job) {
  const s = await settings();
  const full = { userAgent: navigator.userAgent, ...job };
  if (full.kind !== "text") {
    const yt = isYouTube(full.url) || isYouTube(full.referer);
    if (s.cookies && (!yt || s.youtubeCookies)) {
      // Para video, yt-dlp también necesita la sesión de la página y del manifiesto.
      const urls = full.kind === "direct" ? [full.url, full.referer] : [full.url, full.referer, full.fallback];
      full.cookies = await cookiesFor(urls);
    }
  }
  return full;
}

const offline = (e) => (e instanceof TypeError ? "Abre la aplicación Descárgalo e inténtalo de nuevo." : e.message);

async function send(job) {
  // En una historia de Instagram el único camino que funciona es el botón propio.
  if (job.kind !== "direct" && dlStories.storyOf(job.url)?.network === "instagram") {
    const error = "En historias de Instagram usa el botón «Guardar historia»";
    notify(error);
    return { ok: false, error };
  }
  try {
    const { id } = await app("/add", await prepare(job));
    return { ok: true, id };
  } catch (e) {
    // Sin la aplicación, el navegador se encarga de lo que puede.
    if (e instanceof TypeError) {
      // Sin la aplicación no hay carpeta privada: mejor no descargar que guardarlo a la vista.
      if (job.private) {
        const error = "Las descargas privadas necesitan la aplicación abierta";
        notify(error);
        return { ok: false, error };
      }
      const result = await standalone(job);
      if (!result.ok) notify(result.error);
      return result;
    }
    notify(e.message);
    return { ok: false, error: e.message };
  }
}

async function sendBatch(jobs) {
  if (!jobs.length) return { ok: false, error: t("No hay nada seleccionado") };
  try {
    // La sesión se reúne una sola vez para todo el grupo.
    const s = await settings();
    const urls = jobs.flatMap((j) => [j.url, j.referer]).filter((u) => isHttp(u) && (s.youtubeCookies || !isYouTube(u)));
    const cookies = s.cookies ? await cookiesFor([...new Set(urls)]) : [];
    const items = jobs.map((j) => ({ userAgent: navigator.userAgent, ...j }));
    const { ids, failed } = await app("/batch", { items, cookies });
    return { ok: true, count: ids.length, failed };
  } catch (e) {
    if (!(e instanceof TypeError)) return { ok: false, error: e.message };
    let count = 0, error = "";
    for (const job of jobs) {
      const r = await standalone(job);
      if (r.ok) count++;
      else error = r.error;
    }
    return count ? { ok: true, count, failed: jobs.length - count, browser: true } : { ok: false, error };
  }
}

// ---------- Modo sin aplicación: descargas del propio navegador ----------
const NEEDS_APP = t("Para esto abre la aplicación Descárgalo (streaming, YouTube, MP3, recortes y listas).");
const safe = (name) => name.replace(/[<>:"\/\\|?*~\x00-\x1f]/g, "_").replace(/^[. ]+|[. ]+$/g, "").slice(0, 150) || "descarga";

async function standalone(job) {
  if (job.start || job.end) return { ok: false, error: NEEDS_APP };
  let url = job.url, name = job.filename || "";
  if (job.kind === "text") {
    url = "data:text/markdown;charset=utf-8," + encodeURIComponent(job.text);
    name = `${job.title || "pagina"}.md`;
  } else {
    const path = isHttp(url) ? new URL(url).pathname.toLowerCase() : "";
    const media = /\.(mp4|webm|mkv|mov|mp3|m4a)$/.test(path);
    const audio = /\.(mp3|m4a)$/.test(path) && (job.quality !== "mp3" || path.endsWith(".mp3"));
    const possible = job.kind === "direct" || (job.kind === "video" && media && !isYouTube(url)) || (job.kind === "audio" && audio);
    if (!possible || /\.(m3u8|mpd)$/.test(path)) return { ok: false, error: NEEDS_APP };
    if (!name) {
      let last = path.split("/").pop();
      try { last = decodeURIComponent(new URL(url).pathname.split("/").pop()); } catch {}
      const ext = /\.[a-z0-9]{2,4}$/i.exec(last)?.[0];
      if (ext) name = job.kind !== "direct" && job.title ? job.title + ext : last;
    }
  }
  const options = { url, conflictAction: "uniquify", saveAs: false };
  if (name) options.filename = ["Descargalo", job.folder ? safe(job.folder) : "", safe(name)].filter(Boolean).join("/");
  try {
    await chrome.downloads.download(options);
    return { ok: true, browser: true };
  } catch (e) {
    return { ok: false, error: t("El navegador no pudo descargarlo: ") + e.message };
  }
}

async function browserDownloads() {
  const items = await chrome.downloads.search({ orderBy: ["-startTime"], limit: 100 });
  return items.filter((d) => d.byExtensionId === chrome.runtime.id).map((d) => ({
    id: "b" + d.id,
    name: d.filename.split(/[\\/]/).pop() || "descarga",
    label: t("Navegador"),
    state: d.state === "complete" ? "done" : d.state === "interrupted" ? "failed" : d.paused ? "paused" : "running",
    done: d.bytesReceived,
    total: Math.max(d.totalBytes, 0),
    speed: 0,
    message: d.error || "",
  }));
}

const status = () => app("/status").catch(async () => ({ offline: true, jobs: await browserDownloads() }));

// Calidades disponibles; se recuerdan 5 minutos por dirección.
const infoCache = new Map();
function info(job) {
  const hit = infoCache.get(job.url);
  if (hit && Date.now() - hit.at < 300000) return hit.promise;
  const ask = async (url) => app("/info", await prepare({ ...job, url, kind: "video" }));
  // Si la página no da calidades, se consulta el manifiesto que ella cargó.
  const best = async () => {
    const page = await ask(job.url).catch((e) => e);
    if (!(page instanceof Error) && page.qualities.length) return page;
    const manifest = job.fallback ? await ask(job.fallback).catch(() => null) : null;
    if (manifest?.qualities.length) {
      const from = page instanceof Error ? {} : page;
      return { ...manifest, title: from.title || "", uploader: from.uploader, thumbnail: from.thumbnail };
    }
    if (page instanceof Error) throw page;
    return page;
  };
  const promise = best()
    .then((data) => ({ ok: true, ...data }))
    .catch((e) => {
      infoCache.delete(job.url);
      return { ok: false, error: offline(e) };
    });
  infoCache.set(job.url, { at: Date.now(), promise });
  return promise;
}

const DIRECT = /\.(mp4|webm|mkv|mov|mp3|m4a)(\?|#|$)/i;

/** Qué se descargaría desde el botón que está sobre un video. */
async function fromVideo(msg, sender) {
  // sender.url puede quedarse atrás en sitios que cambian de video sin recargar.
  const current = isHttp(msg.page) && isHttp(sender.url) && new URL(msg.page).origin === new URL(sender.url).origin;
  const page = current ? msg.page : isHttp(sender.url) ? sender.url : sender.tab.url;
  const title = sender.tab.title || "";
  const thumbnail = isHttp(msg.poster) ? msg.poster : "";
  if (isHttp(msg.src) && DIRECT.test(msg.src) && !isYouTube(msg.src)) {
    return { direct: true, url: msg.src, referer: page, title, thumbnail };
  }
  const found = (await list(sender.tab.id)).find((i) => i.type === "HLS" || i.type === "DASH");
  return { direct: false, url: page, referer: isHttp(msg.page) && sender.frameId === 0 ? page : sender.tab.url, title, thumbnail, fallback: found?.url || "" };
}

// ---------- Detección de medios por pestaña ----------
let chain = Promise.resolve();
const locked = (fn) => (chain = chain.then(fn).catch(console.error));
const key = (tabId) => "tab" + tabId;

async function list(tabId) {
  return (await chrome.storage.session.get(key(tabId)))[key(tabId)] || [];
}

async function setList(tabId, items) {
  await chrome.storage.session.set({ [key(tabId)]: items });
  await chrome.action.setBadgeText({ tabId, text: items.length ? String(items.length) : "" }).catch(() => {});
}

function classify(url, headers) {
  const h = Object.fromEntries(headers.map((x) => [x.name.toLowerCase(), x.value || ""]));
  const type = (h["content-type"] || "").split(";")[0].trim().toLowerCase();
  const path = new URL(url).pathname.toLowerCase();
  if (/\.(ts|m4s|key|vtt|srt)$/.test(path) || type === "video/mp2t" || type === "video/iso.segment") return null;
  const size = Number((h["content-range"] || "").split("/")[1] || h["content-length"] || 0);
  if (type.includes("mpegurl") || path.endsWith(".m3u8")) return { type: "HLS", size: 0 };
  if (type === "application/dash+xml" || path.endsWith(".mpd")) return { type: "DASH", size: 0 };
  const video = type.startsWith("video/") || /\.(mp4|webm|mkv|mov|flv)$/.test(path);
  const audio = type.startsWith("audio/") || /\.(mp3|m4a|aac|ogg|opus|wav|flac)$/.test(path);
  if (!video && !audio) return null;
  if (size && size < 200 * 1024) return null; // efectos de sonido y trozos
  return { type: audio && !type.startsWith("video/") ? "Audio" : "Video", size };
}

chrome.webRequest.onHeadersReceived.addListener(
  (d) => {
    if (d.tabId < 0 || d.statusCode >= 300 || isYouTube(d.url) || !isHttp(d.url)) return;
    const found = classify(d.url, d.responseHeaders || []);
    if (!found) return;
    locked(async () => {
      const items = await list(d.tabId);
      if (items.some((i) => i.url === d.url)) return;
      const referer = d.documentUrl || d.initiator || "";
      items.unshift({ url: d.url, referer, ...found });
      await setList(d.tabId, items.slice(0, 40));
    });
  },
  { urls: ["<all_urls>"], types: ["media", "xmlhttprequest", "object", "other"] },
  ["responseHeaders"],
);

chrome.webRequest.onBeforeRequest.addListener(
  (d) => { if (d.tabId >= 0) locked(() => setList(d.tabId, [])); },
  { urls: ["<all_urls>"], types: ["main_frame"] },
);
chrome.tabs.onRemoved.addListener((tabId) => locked(() => chrome.storage.session.remove(key(tabId))));

// ---------- Mensajes del popup y del botón sobre el video ----------
// ---------- Grabación de pestaña ----------
async function startRecording({ tabId, title, private: hidden }) {
  if ((await chrome.storage.session.get("recording")).recording) return { ok: false, error: "Ya hay una grabación en marcha" };
  try {
    const streamId = await chrome.tabCapture.getMediaStreamId({ targetTabId: tabId });
    if (!(await chrome.offscreen.hasDocument())) {
      await chrome.offscreen.createDocument({ url: "offscreen.html", reasons: ["USER_MEDIA"], justification: "Grabar la pestaña que pediste" });
    }
    const { id } = await app("/record/start", { title, private: !!hidden });
    const r = await chrome.runtime.sendMessage({ target: "offscreen", type: "start", streamId, id });
    if (!r?.ok) {
      await app("/record/stop", { id });
      return { ok: false, error: r?.error || "No pude grabar esta pestaña" };
    }
    await chrome.storage.session.set({ recording: { tabId, id } });
    chrome.action.setBadgeText({ text: "REC" });
    return { ok: true };
  } catch (e) {
    return { ok: false, error: offline(e) };
  }
}

async function stopRecording() {
  await chrome.runtime.sendMessage({ target: "offscreen", type: "stop" }).catch(() => null);
  await chrome.storage.session.remove("recording");
  chrome.action.setBadgeText({ text: "" });
  return { ok: true };
}

chrome.runtime.onMessage.addListener((msg, sender, reply) => {
  if (sender.id !== chrome.runtime.id || msg.target === "offscreen") return;
  const fromPage = sender.tab && !sender.url?.startsWith(chrome.runtime.getURL(""));
  (async () => {
    // Desde una página web solo se admite lo que hace el botón sobre el video.
    if (fromPage) {
      if (msg.type === "overlay-info") {
        const v = await fromVideo(msg, sender);
        return v.direct ? { ok: true, direct: true } : info(v);
      }
      if (msg.type === "overlay-story") {
        // Solo vale la dirección que la página declara si es del mismo sitio que la envía.
        const same = isHttp(msg.page) && isHttp(sender.url) && new URL(msg.page).origin === new URL(sender.url).origin;
        const job = dlStories.plan(same ? msg.page : sender.url, msg.media);
        return job.error ? { ok: false, error: job.error } : send(job);
      }
      if (msg.type === "overlay-image") {
        const url = String(msg.src || "");
        if (!/^https?:\/\//.test(url)) return { ok: false, error: "Solicitud no válida" };
        return send({ kind: "direct", url, referer: sender.url || "", title: String(msg.title || "").slice(0, 120) });
      }
      if (msg.type === "overlay-send") {
        const v = await fromVideo(msg, sender);
        const { direct, ...job } = v;
        job.private = !!msg.private;
        job.subs = msg.subs ? (await settings()).languages : "";
        job.start = String(msg.start || "").slice(0, 12);
        job.end = String(msg.end || "").slice(0, 12);
        if (msg.kind === "video" && direct) {
          const ext = new URL(v.url).pathname.split(".").pop();
          return send({ ...job, kind: "direct", filename: `${v.title.slice(0, 120)}.${ext}` });
        }
        return send({ ...job, kind: msg.kind === "audio" ? "audio" : "video", quality: String(msg.quality || "") });
      }
      if (msg.type === "overlay-options") {
        await chrome.runtime.openOptionsPage();
        return { ok: true };
      }
      if (msg.type === "job") {
        const data = await app("/status", { id: msg.id }).catch(() => ({ jobs: [] }));
        return data.jobs.find((j) => j.id === msg.id) || null;
      }
      return { ok: false };
    }
    if (msg.type === "ping") {
      try { await app("/ping"); return { ok: true }; } catch { return { ok: false }; }
    }
    if (msg.type === "send") return send(msg.job);
    if (msg.type === "capture") return capture(msg.mode, msg.tabId);
    if (msg.type === "info") return info(msg.job);
    if (msg.type === "record-start") return startRecording(msg);
    if (msg.type === "record-stop") return stopRecording();
    if (msg.type === "record-state") return { ok: true, ...(await chrome.storage.session.get("recording")) };
    if (msg.type === "record-ended") return chrome.storage.session.remove("recording").then(() => (msg.error && notify(msg.error), { ok: true }));
    if (msg.type === "list") return list(msg.tabId);
    if (msg.type === "batch") return sendBatch(msg.jobs);
    if (msg.type === "playlist") {
      try {
        return { ok: true, ...(await app("/playlist", await prepare({ kind: "video", url: msg.url, referer: msg.url }))) };
      } catch (e) {
        return { ok: false, error: e instanceof TypeError ? NEEDS_APP : e.message };
      }
    }
    if (msg.type === "status") return status();
    if (msg.type === "cancel") {
      if (String(msg.id).startsWith("b")) return chrome.downloads.cancel(Number(msg.id.slice(1))).catch(() => null);
      return app("/cancel", { id: msg.id }).catch(() => null);
    }
    if (msg.type === "clear") {
      return app("/clear").catch(async () => {
        for (const d of await browserDownloads()) if (d.state !== "running") await chrome.downloads.erase({ id: Number(d.id.slice(1)) });
      });
    }
    return { ok: false };
  })().then(reply, () => reply({ ok: false }));
  return true;
});

// ---------- Atajos de teclado ----------
chrome.commands.onCommand.addListener(async (command) => {
  if (command === "toggle-button") {
    const { button } = await settings();
    await chrome.storage.local.set({ button: !button });
    return notify(button ? "Botón sobre los videos desactivado." : t("Botón sobre los videos activado."));
  }
  if (command !== "download-video" && command !== "download-mp3") return;
  const [tab] = await chrome.tabs.query({ active: true, lastFocusedWindow: true });
  if (!tab || !isHttp(tab.url)) return notify(t("En esta pestaña no hay nada que descargar."));
  const { direct, ...job } = await fromVideo({ page: tab.url }, { tab, url: tab.url, frameId: 0 });
  const s = await settings();
  // Si el botón está configurado para descargar directo, el atajo usa la misma calidad.
  const quality = s.buttonClick.startsWith("video:") ? s.buttonClick.slice(6) : "";
  const result = await send(command === "download-mp3" ? { ...job, kind: "audio", quality: "mp3" } : { ...job, kind: "video", quality });
  if (result.ok) notify(t("Descarga iniciada: ") + (job.title || tab.url));
});

// ---------- Menú del clic derecho ----------
function buildMenus() {
  chrome.contextMenus.removeAll(() => {
    const add = (id, title, contexts) => chrome.contextMenus.create({ id, title, contexts });
    add("link", t("Descargar enlace con Descárgalo"), ["link"]);
    add("media", t("Descargar con Descárgalo"), ["image", "video", "audio"]);
    add("page", t("Descargar video de esta página con Descárgalo"), ["page"]);
    chrome.contextMenus.create({ id: "zip", title: t("Ver contenido del ZIP con Descárgalo"), contexts: ["link"], targetUrlPatterns: ["*://*/*.zip", "*://*/*.zip?*", "*://*/*.ZIP"] });
    add("watch", t("Vigilar este hilo con Descárgalo"), ["page"]);
    chrome.contextMenus.create({ id: "torrent", title: t("Abrir torrent con Descárgalo"), contexts: ["link"], targetUrlPatterns: ["magnet:*", "*://*/*.torrent", "*://*/*.torrent?*"] });
  });
}
chrome.runtime.onInstalled.addListener(() => dlReady.then(buildMenus));
chrome.storage.onChanged.addListener((changes) => {
  if (!changes.language) return;
  dlLanguage = changes.language.newValue || (navigator.language.startsWith("es") ? "es" : "en");
  buildMenus();
});

/** Abre una ventana de la aplicación con los datos ya puestos. */
async function openInApp(view, job) {
  try {
    await app("/open", { view, job });
  } catch (e) {
    notify(offline(e));
  }
}

chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  const referer = info.frameUrl || info.pageUrl || "";
  const title = tab?.title || "";
  if (info.menuItemId === "zip" && isHttp(info.linkUrl)) {
    return openInApp("zip", await prepare({ kind: "direct", url: info.linkUrl, referer }));
  }
  // El torrent nunca lleva la sesión del navegador.
  if (info.menuItemId === "torrent") return openInApp("torrent", { kind: "torrent", url: info.linkUrl });
  // La vigilancia nunca lleva la sesión del navegador.
  if (info.menuItemId === "watch" && isHttp(info.pageUrl)) return openInApp("watch", { url: info.pageUrl });
  const url = info.menuItemId === "link" ? info.linkUrl : info.menuItemId === "media" ? info.srcUrl : info.pageUrl;
  if (!isHttp(url)) {
    if (info.mediaType === "video" || info.mediaType === "audio") {
      return send({ kind: "video", url: referer, referer, title });
    }
    return notify(t("Ese elemento no tiene una dirección descargable."));
  }
  const page = info.menuItemId === "page";
  // Para imágenes y enlaces se conserva el nombre original del archivo.
  send({ kind: page ? "video" : "direct", url, referer, title: page ? title : "" });
});

// ---------- Capturar las descargas del navegador (opcional, como IDM) ----------
chrome.downloads.onCreated.addListener(async (item) => {
  const s = await settings();
  const url = item.finalUrl || item.url;
  if (!s.capture || item.state !== "in_progress" || !isHttp(url) || item.incognito || item.byExtensionId) return;
  const big = item.totalBytes > 5 * 1024 * 1024;
  const known = /\.(zip|rar|7z|exe|msi|iso|mp4|mkv|mp3|pdf|apk|dmg)(\?|$)/i.test(url);
  if (!big && !known) return;
  try { await app("/ping"); } catch { return; } // sin la app, el navegador sigue normal
  const filename = (item.filename || "").split(/[\\/]/).pop();
  // El navegador solo se cancela cuando la aplicación ya está recibiendo el archivo.
  await chrome.downloads.pause(item.id).catch(() => {});
  const result = await send({ kind: "direct", url, referer: item.referrer || "", filename });
  if (result.ok && (await started(result.id))) {
    await chrome.downloads.cancel(item.id).catch(() => {});
    await chrome.downloads.erase({ id: item.id }).catch(() => {});
  } else {
    if (result.id) await app("/cancel", { id: result.id }).catch(() => {});
    await chrome.downloads.resume(item.id).catch(() => {});
  }
});

/** ¿Ya se puede soltar la descarga del navegador? null: todavía no se sabe. En cola o pausada no basta. */
function takenOver(job) {
  if (job && (job.state === "done" || (job.state === "running" && job.done > 0))) return true;
  if (!job || job.state !== "running") return false;
  return null;
}

/** Espera hasta 10 s a que lleguen datos; los enlaces de un solo uso o por formulario fallan aquí. */
async function started(id) {
  for (let i = 0; i < 20; i++) {
    const job = (await app("/status", { id }).catch(() => ({ jobs: [] }))).jobs.find((j) => j.id === id);
    const taken = takenOver(job);
    if (taken !== null) return taken;
    await new Promise((r) => setTimeout(r, 500));
  }
  return false;
}
