const $ = (id) => document.getElementById(id);
const msg = (t) => ($("msg").textContent = t);
const bg = (m) => chrome.runtime.sendMessage(m);
let tab;

async function send(job) {
  const r = await bg({ type: "send", job: { title: tab.title || "", referer: tab.url, ...job } });
  msg(!r.ok ? r.error : r.browser ? "En las descargas del navegador" : t("Enviado a Descárgalo"));
  if (r.ok) refresh();
  return r.ok;
}

function row(text, job, thumb) {
  const d = document.createElement("div");
  d.className = "item";
  const check = document.createElement("input");
  check.type = "checkbox";
  check.setAttribute("aria-label", t("Marcar {name}", { name: text }));
  d.job = job;
  d.append(check);
  if (thumb) {
    const img = document.createElement("img");
    img.src = thumb;
    d.append(img);
  }
  const s = document.createElement("span");
  s.className = "name";
  s.textContent = text;
  s.title = text;
  const b = document.createElement("button");
  b.textContent = t("Descargar");
  b.onclick = () => send(job);
  d.append(s, b);
  return d;
}

const nameOf = (u) => decodeURIComponent(new URL(u).pathname.split("/").pop() || u).slice(0, 80);
const safeName = (u) => { try { return nameOf(u); } catch { return u.slice(0, 80); } };

/** "foto[01-03].jpg" son tres enlaces; como máximo 300 por grupo. */
function expandRange(url, out) {
  const m = /\[(\d{1,9})-(\d{1,9})\]/.exec(url);
  if (!m) return void (out.length < 300 && out.push(url));
  const width = m[1].startsWith("0") ? m[1].length : 0;
  for (let n = +m[1]; n <= +m[2] && out.length < 300; n++) {
    expandRange(url.slice(0, m.index) + String(n).padStart(width, "0") + url.slice(m.index + m[0].length), out);
  }
}

async function batch(jobs) {
  const r = await bg({ type: "batch", jobs: jobs.map((j) => ({ title: tab.title || "", referer: tab.url, ...j })) });
  msg(!r.ok ? r.error : t("Enviadas: {n}", { n: r.count }) + (r.failed ? `. ${t("con error: {n}", { n: r.failed })}` : ""));
  refresh();
}

/** Trabajos de las filas de una lista: las marcadas o todas. */
const jobsIn = (id, onlyChecked) => [...$(id).children].filter((d) => !onlyChecked || d.firstChild.checked).map((d) => d.job);

// Estas tres funciones se ejecutan dentro de la página.
function findResources() {
  const out = new Map();
  const types = {
    image: /\.(jpe?g|png|gif|webp|avif|svg|bmp)$/i,
    audio: /\.(mp3|m4a|aac|ogg|opus|wav|flac)$/i,
    video: /\.(mp4|webm|mkv|mov|avi|m4v)$/i,
    document: /\.(pdf|docx?|xlsx?|pptx?|od[tsp]|csv|txt|json|xml|epub|zip|rar|7z|gz|apk|exe|msi|dmg|iso)$/i,
  };
  const add = (u, kind, w = 0, h = 0) => {
    try {
      const url = new URL(u, location.href);
      const found = kind || Object.keys(types).find((k) => types[k].test(url.pathname));
      if (u && found && /^https?:$/.test(url.protocol) && !out.has(url.href)) out.set(url.href, { url: url.href, kind: found, w, h });
    } catch {}
  };
  for (const i of document.images) if (i.naturalWidth >= 100 && i.naturalHeight >= 100) add(i.currentSrc || i.src, "image", i.naturalWidth, i.naturalHeight);
  for (const m of document.querySelectorAll('meta[property="og:image"]')) add(m.content, "image");
  for (const v of document.querySelectorAll("video[poster]")) add(v.poster, "image");
  for (const e of document.querySelectorAll('[style*="background"]')) add(/url\(["']?([^"')]+)/.exec(e.style.backgroundImage)?.[1], "image");
  for (const e of document.querySelectorAll("video, video source")) add(e.currentSrc || e.getAttribute("src"), "video");
  for (const e of document.querySelectorAll("audio, audio source")) add(e.currentSrc || e.getAttribute("src"), "audio");
  for (const e of document.querySelectorAll("a[href], embed[src], object[data], iframe[src]")) {
    add(e.getAttribute("href") || e.getAttribute("src") || e.getAttribute("data"));
  }
  return [...out.values()].slice(0, 500);
}

function pageText() {
  const root = document.querySelector("article") || document.querySelector("main") || document.body;
  const skip = "script,style,noscript,nav,aside,footer,form,button,svg,iframe,[hidden],[aria-hidden=true]";
  const walk = (n) => {
    if (n.nodeType === 3) return n.textContent.replace(/\s+/g, " ");
    if (n.nodeType !== 1 || n.matches(skip)) return "";
    if (n.tagName === "PRE") return "\n\n```\n" + n.textContent + "\n```\n\n";
    const inner = [...n.childNodes].map(walk).join("");
    const t = n.tagName;
    if (/^H[1-6]$/.test(t)) return `\n\n${"#".repeat(+t[1])} ${inner.trim()}\n\n`;
    if (t === "LI") return `\n- ${inner.trim()}`;
    if (t === "BR") return "\n";
    if (t === "A" && /^https?:/.test(n.href) && inner.trim()) return `[${inner.trim()}](${n.href})`;
    if (t === "BLOCKQUOTE") return "\n\n> " + inner.trim().replace(/\n/g, "\n> ") + "\n\n";
    if (/^(P|DIV|SECTION|ARTICLE|UL|OL|TABLE|TR|HEADER|FIGURE)$/.test(t)) return `\n\n${inner}\n\n`;
    if (t === "TD" || t === "TH") return inner + " | ";
    return inner;
  };
  const body = walk(root).replace(/[ \t]+\n/g, "\n").replace(/\n[ \t]+/g, "\n").replace(/\n{3,}/g, "\n\n").trim();
  return `# ${document.title}\n\nFuente: ${location.href}\n\n${body}\n`;
}

const inPage = async (func, allFrames = false) =>
  (await chrome.scripting.executeScript({ target: { tabId: tab.id, allFrames }, func })).map((r) => r.result);

const size = (b) => (b >= 1073741824 ? (b / 1073741824).toFixed(1) + " GB" : (b / 1048576).toFixed(1) + " MB");
const time = (s) => new Date(s * 1000).toISOString().slice(s >= 3600 ? 11 : 14, 19);
const STATES = { queued: t("En cola"), running: t("Descargando"), paused: t("Pausado"), done: t("Completado"), failed: "Error", cancelled: t("Cancelado") };
let showAll = false;
let appOn = false;

function el(tag, className, text) {
  const e = document.createElement(tag);
  if (className) e.className = className;
  if (text) e.textContent = text;
  return e;
}

async function refresh() {
  const data = (await bg({ type: "status" })) || {};
  const jobs = data.jobs || [];
  setConnected(!data.offline);
  $("jobsBox").hidden = !jobs.length;
  $("more").hidden = jobs.length <= 4;
  $("more").textContent = showAll ? "Ver menos" : t("Ver todo ({n})", { n: jobs.length });
  const scroll = $("jobs").scrollTop;
  $("jobs").replaceChildren(...jobs.slice(0, showAll ? 100 : 4).map((j) => {
    const row = el("div", `item ${j.state}`);
    const body = el("div", "name");
    const name = el("div", "name", j.name);
    name.title = j.name;
    const percent = j.state === "done" ? 100 : j.total ? Math.min(100, Math.floor((j.done / j.total) * 100)) : 0;
    const bar = el("div", "bar");
    const fill = el("i");
    fill.style.width = percent + "%";
    bar.append(fill);
    const details = [j.label, STATES[j.state]];
    if (j.state === "running") details.push(`${percent}%`, j.speed ? `${size(j.speed)}/s` : "");
    if (j.state === "done" && j.total) details.push(size(j.total));
    if (j.message) details.push(j.message);
    body.append(name, bar, el("div", "muted", details.filter(Boolean).join(" · ")));
    row.append(body);
    if (j.state === "running" || j.state === "queued") {
      const cancel = el("button", "", t("Cancelar"));
      cancel.onclick = async () => { await bg({ type: "cancel", id: j.id }); refresh(); };
      row.append(cancel);
    }
    return row;
  }));
  $("jobs").scrollTop = scroll;
}

function setConnected(on) {
  appOn = on;
  $("status").textContent = on ? "Conectado" : t("Sin aplicación");
  $("status").className = on ? "on" : "off";
  $("offline").hidden = on;
  $("full").hidden = !on;
  $("simple").hidden = !on;
  $("playlist").hidden = !on;
  $("direct").hidden = on || !$("directBtn").onclick;
}

/** El video principal de la página: miniatura y archivo, si lo hay. */
function findVideo() {
  const area = (v) => v.clientWidth * v.clientHeight;
  const all = [];
  const walk = (root) => {
    all.push(...root.querySelectorAll("video"));
    for (const el of root.querySelectorAll("*")) if (el.shadowRoot) walk(el.shadowRoot);
  };
  walk(document);
  const v = all.sort((a, b) => area(b) - area(a))[0];
  return {
    hasVideo: !!v,
    src: v?.currentSrc || "",
    thumbnail: document.querySelector('meta[property="og:image"]')?.content || v?.poster || "",
    duration: v && isFinite(v.duration) ? v.duration : 0,
  };
}

/** Subtítulos y recorte elegidos en la tarjeta. */
const extras = () => ({
  private: $("private").checked,
  subs: $("subs").checked ? $("languages").value : "",
  start: $("start").value.trim(),
  end: $("end").value.trim(),
});

function qualityButtons(info, page) {
  const options = [[t("Mejor calidad"), "", 0], [t("Video + subtítulos + transcripción"), "completo", 0]];
  if (info?.ok && info.qualities.length) options.push(...info.qualities.map((q) => [`${q.height}p`, String(q.height), q.size]));
  else options.push(["1080p", "1080"], ["720p", "720"], ["480p", "480"]);
  $("qualities").replaceChildren(...options.map(([text, quality, bytes], i) => {
    const b = el("button", i ? "" : "primary", text);
    if (bytes) b.append(el("small", "", `≈ ${size(bytes)}`));
    b.onclick = () => page("video", quality);
    return b;
  }));
}

async function videoCard(manifest) {
  let seen = { thumbnail: "", duration: 0, src: "" };
  try { [seen] = await inPage(findVideo); } catch {}
  const title = (tab.title || "").replace(/^\(\d{1,3}\+?\) /, "").replace(/ - YouTube$/, "");
  const show = (name, thumbnail, details) => {
    $("title").textContent = name;
    $("meta").textContent = details.filter(Boolean).join(" · ");
    if (/^https?:/.test(thumbnail)) { $("thumb").src = thumbnail; $("thumb").hidden = false; }
  };
  const host = new URL(tab.url).hostname.replace(/^www\./, "");
  let thumbnail = seen.thumbnail;
  const page = (kind, quality) => send({ kind, url: tab.url, quality, thumbnail, fallback: manifest?.url || "", ...extras() });
  if (/^https?:.*\.(mp4|webm|mkv|mov)(\?|#|$)/i.test(seen.src)) {
    $("directBtn").onclick = () => send({ kind: "video", url: seen.src, referer: tab.url });
    $("direct").hidden = appOn;
  }
  show(title, thumbnail, [host, seen.duration ? time(seen.duration) : "", appOn ? "buscando calidades..." : ""]);
  qualityButtons(null, page);
  const { trimStyle } = await chrome.storage.local.get({ trimStyle: "both" });
  if (seen.duration > 1 && trimStyle !== "numbers") {
    $("trimBar").replaceChildren(dlTrimBar(seen.duration, (start, end) => { $("start").value = start; $("end").value = end; }));
    if (trimStyle === "bar") $("start").hidden = $("end").hidden = true;
  }
  $("mp3").onclick = () => page("audio", "mp3");
  $("audio").onclick = () => page("audio", "");
  if (!appOn) return;

  const info = await bg({ type: "info", job: { url: tab.url, referer: tab.url, title: tab.title || "", fallback: manifest?.url || "" } });
  if (info?.ok) {
    thumbnail = info.thumbnail || thumbnail;
    show(info.title || title, thumbnail, [info.uploader, info.duration ? time(info.duration) : "", host]);
    qualityButtons(info, page);
  } else {
    show(title, thumbnail, [host, seen.hasVideo || manifest ? "calidades no disponibles" : t("no encontré un video aquí")]);
  }
}

async function showPlaylist() {
  msg(t("Leyendo la lista..."));
  const r = await bg({ type: "playlist", url: tab.url });
  if (!r.ok) return msg(r.error);
  msg("");
  $("listTitle").textContent = `${r.title || t("Lista")} (${r.entries.length})`;
  $("list").replaceChildren(...r.entries.map((e, i) => {
    const label = el("label", "item");
    const check = el("input");
    check.type = "checkbox";
    const text = el("span", "name", `${i + 1}. ${e.title || e.url}`);
    text.title = e.title || e.url;
    label.append(check, text, el("span", "muted", e.duration ? time(e.duration) : ""));
    label.job = { url: e.url, referer: tab.url, title: e.title || "", folder: r.title || t("Lista"), number: i + 1 };
    return label;
  }));
  $("listBox").hidden = false;
  const mark = (on) => { for (const c of $("list").querySelectorAll("input")) c.checked = on; };
  $("listAll").onclick = () => (mark(true), countSelection());
  $("listNone").onclick = () => (mark(false), countSelection());
  $("listGo").onclick = () => {
    const [kind, quality] = $("listFormat").value.split(":");
    batch(jobsIn("list", true).map((j) => ({ ...j, kind, quality, subs: extras().subs })));
  };
}

/** Cada botón de descarga dice cuántos va a enviar. */
function countSelection() {
  const setText = (node, text) => node.textContent !== text && (node.textContent = text);
  for (const [list, some, all] of [["found", "some", "all"], ["media", "mediaSome", "mediaAll"]]) {
    // Lo que un filtro esconde no cuenta.
    const boxes = [...$(list).children].filter((d) => !d.hidden).map((d) => d.firstChild).filter((c) => c.type === "checkbox");
    const marked = boxes.filter((c) => c.checked).length;
    setText($(some), t("Descargar marcados ({n})", { n: marked }));
    $(some).disabled = !marked;
    setText($(all), t("Descargar todos ({n})", { n: boxes.length }));
  }
  setText($("listGo"), t("Descargar {n}", { n: $("list").querySelectorAll("input:checked").length }));
}

async function init() {
  document.addEventListener("change", countSelection);
  new MutationObserver(countSelection).observe(document.querySelector("body"), { childList: true, subtree: true });
  [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  const s = { cookies: true, youtubeCookies: false, capture: false, button: true, languages: "es,en", subs: false };
  Object.assign(s, await chrome.storage.local.get(s));
  for (const id of ["cookies", "youtubeCookies", "capture", "button", "subs"]) {
    $(id).checked = s[id];
    $(id).onchange = () => chrome.storage.local.set({ [id]: $(id).checked });
  }
  $("openOptions").onclick = () => chrome.runtime.openOptionsPage();
  const host = /^https?:/.test(tab.url) ? new URL(tab.url).hostname : "";
  $("siteRow").hidden = !host;
  if (host) {
    const { blockedSites } = await chrome.storage.local.get({ blockedSites: [] });
    $("siteName").textContent = host;
    $("siteButton").checked = !blockedSites.includes(host);
    $("siteButton").onchange = async () => {
      const now = (await chrome.storage.local.get({ blockedSites: [] })).blockedSites.filter((h) => h !== host);
      if (!$("siteButton").checked) now.push(host);
      await chrome.storage.local.set({ blockedSites: now });
    };
    const { blockedImageSites } = await chrome.storage.local.get({ blockedImageSites: [] });
    $("imageSite").checked = !blockedImageSites.includes(host);
    $("imageSite").onchange = async () => {
      const others = (await chrome.storage.local.get({ blockedImageSites: [] })).blockedImageSites.filter((h) => h !== host);
      if (!$("imageSite").checked) others.push(host);
      await chrome.storage.local.set({ blockedImageSites: others });
    };
  }
  $("languages").value = s.languages;
  $("languages").onchange = () => chrome.storage.local.set({ languages: $("languages").value });

  const items = await bg({ type: "list", tabId: tab.id });
  const clean = (tab.title || "video").slice(0, 120);
  for (const [n, i] of items.entries()) {
    const manifest = i.type === "HLS" || i.type === "DASH";
    const ext = /\.([a-z0-9]{2,4})$/i.exec(new URL(i.url).pathname)?.[1] || (i.type === "Audio" ? "mp3" : "mp4");
    $("media").append(row(`${i.type}${i.size ? " " + size(i.size) : ""}: ${safeName(i.url)}`, {
      kind: manifest ? "video" : "direct",
      url: i.url,
      referer: i.referer || tab.url,
      // Se guarda con el nombre de la página, no con el código del servidor.
      filename: manifest ? "" : `${clean}${items.length > 1 ? " " + (n + 1) : ""}.${ext}`,
    }));
  }
  $("mediaBox").hidden = !items.length;
  $("mediaSome").onclick = () => batch(jobsIn("media", true));
  $("mediaAll").onclick = () => batch(jobsIn("media", false));

  $("text").onclick = async () => {
    try {
      const [text] = await inPage(pageText);
      send({ kind: "text", url: tab.url, text });
    } catch { msg(t("No puedo leer esta página")); }
  };
  $("scan").onclick = async () => {
    try {
      const found = new Map((await inPage(findResources, true)).flat().map((i) => [i.url, i]));
      const rows = [...found.values()].map((i) => {
        const d = row(`${i.w ? `${i.w}×${i.h} ` : ""}${safeName(i.url)}`, { kind: "direct", url: i.url, title: "" }, i.kind === "image" ? i.url : "");
        d.dataset.kind = i.kind;
        return d;
      });
      const [text] = await inPage(pageText);
      if (text) {
        const d = row(t("Texto de la página"), { kind: "text", url: tab.url, text });
        d.dataset.kind = "text";
        rows.push(d);
      }
      $("found").replaceChildren(...rows);
      $("foundBox").hidden = !rows.length;
      msg(t("Elementos encontrados: {n}", { n: rows.length }));
    } catch { msg(t("No puedo leer esta página")); }
  };
  for (const filter of $("filters").children) {
    filter.onclick = () => {
      for (const b of $("filters").children) b.setAttribute("aria-pressed", String(b === filter));
      for (const d of $("found").children) d.hidden = !!filter.dataset.kind && d.dataset.kind !== filter.dataset.kind;
    };
  }
  // Solo se envía lo que está a la vista con el filtro elegido.
  const shown = (onlyChecked) => [...$("found").children].filter((d) => !d.hidden && (!onlyChecked || d.firstChild.checked)).map((d) => d.job);
  for (const button of $("captures").querySelectorAll("[data-capture]")) {
    button.onclick = async () => {
      msg(t(button.dataset.capture === "full" ? "Capturando... no cambies de pestaña" : "Guardando..."));
      const r = await bg({ type: "capture", mode: button.dataset.capture, tabId: tab.id });
      msg(r.ok ? r.message : r.error);
    };
  }
  // El navegador solo deja leer la copia .mhtml desde una página de la extensión, no en segundo plano.
  $("mhtml").onclick = async () => {
    try {
      const blob = await chrome.pageCapture.saveAsMHTML({ tabId: tab.id });
      const url = URL.createObjectURL(new Blob([await blob.arrayBuffer()], { type: "multipart/related" }));
      const name = (tab.title || "pagina").replace(/[<>:"\/\\|?*~\x00-\x1f]/g, "_").replace(/^[. ]+|[. ]+$/g, "").slice(0, 120) || "pagina";
      await chrome.downloads.download({ url, filename: `Descargalo/${name}.mhtml`, conflictAction: "uniquify", saveAs: false });
      msg(t("Página guardada"));
    } catch { msg(t("No puedo guardar esta página")); }
  };
  $("pdf").onclick = async () => {
    try {
      await inPage(() => setTimeout(() => print(), 100));
      window.close();
    } catch { msg(t("No puedo imprimir esta página")); }
  };
  $("some").onclick = () => batch(shown(true));
  $("all").onclick = () => batch(shown(false));
  $("playlist").onclick = showPlaylist;
  $("gallery").onclick = () => send({ kind: "gallery", url: tab.url });
  $("customize").onclick = () => chrome.runtime.openOptionsPage();
  $("linksGo").onclick = () => {
    const [kind, quality] = $("linksFormat").value.split(":");
    const urls = [];
    for (const u of $("links").value.split(/\s+/)) if (/^https?:\/\//i.test(u)) expandRange(u, urls);
    batch(urls.map((url) => ({ kind, quality, url, title: "", referer: "" })));
  };
  $("more").onclick = () => { showAll = !showAll; refresh(); };
  $("clear").onclick = async () => { await bg({ type: "clear" }); refresh(); };

  await refresh();
  setInterval(refresh, 1000);
  if (/^https?:/.test(tab.url)) videoCard(items.find((i) => i.type === "HLS" || i.type === "DASH"));
  else $("title").closest(".card").hidden = true; // en páginas internas no hay video que mostrar
}
// ---------- Vista completa (pestañas) o simple (un botón) ----------
async function viewSwitch() {
  let { popupView } = await chrome.storage.local.get({ popupView: "simple" });
  const page = (name) => {
    document.body.dataset.page = name;
    for (const b of $("tabs").children) b.setAttribute("aria-selected", String(b.dataset.page === name));
    const full = popupView === "completa";
    if (full && name === "pagina") $("pageTools").open = true;
    if (full && name === "lote") $("linkTools").open = true;
  };
  const show = () => {
    document.body.dataset.view = popupView;
    $("view").textContent = t(popupView === "completa" ? "Vista: Completa" : "Vista: Simple");
    page(document.body.dataset.page || "video");
  };
  for (const b of $("tabs").children) b.onclick = () => page(b.dataset.page);
  $("view").onclick = () => {
    popupView = popupView === "completa" ? "simple" : "completa";
    chrome.storage.local.set({ popupView });
    show();
  };
  $("moreOptions").onclick = () => {
    const open = document.body.classList.toggle("more");
    $("moreOptions").textContent = t(open ? "Menos opciones" : "Más opciones");
    $("moreOptions").setAttribute("aria-expanded", String(open));
  };
  $("best").onclick = () => $("qualities").firstElementChild?.click();
  $("bestAudio").onclick = () => $("mp3").click();
  show();
}

dlReady.then(() => (translatePage(document), viewSwitch(), init()));

// ---------- Grabar la pestaña ----------
async function recordButton() {
  const { recording } = await chrome.runtime.sendMessage({ type: "record-state" });
  $("record").textContent = t(recording ? "⏹ Detener grabación" : "⏺ Grabar esta pestaña");
  $("recordNote").hidden = !recording;
  $("record").onclick = async () => {
    const [current] = await chrome.tabs.query({ active: true, currentWindow: true });
    const r = await chrome.runtime.sendMessage(recording ? { type: "record-stop" } : { type: "record-start", tabId: current.id, title: current.title, private: $("private").checked });
    if (!r?.ok) { $("msg").textContent = r?.error || t("No se pudo"); return; }
    recordButton();
  };
}
dlReady.then(recordButton);
// Se abre aparte: el menú de la extensión se cierra al elegir la pantalla.
$("recordScreen").onclick = () => chrome.windows.create({ url: "record.html", type: "popup", width: 440, height: 340 });
