// Botón flotante sobre los videos, con menú de calidad y progreso.
(() => {
  let host, shadow, button, menu, video, hideTimer, progressTimer, jobId;
  const opts = { subs: false, private: false, start: "", end: "" };
  const prefs = { trimStyle: "both", button: true, buttonPosition: "tl", buttonSize: "normal", buttonStyle: "solid", buttonColor: "#2563eb", buttonText: "", buttonAlways: false, buttonClick: "menu", blockedSites: [] };
  // Dentro de un reproductor incrustado cuenta el sitio que se está visitando, no el del reproductor.
  const site = (() => {
    const top = location.ancestorOrigins?.length ? location.ancestorOrigins[location.ancestorOrigins.length - 1] : location.origin;
    try { return new URL(top).hostname; } catch { return location.hostname; }
  })();
  const active = () => prefs.button && !prefs.blockedSites.includes(site);
  chrome.storage.local.get(prefs).then((s) => { Object.assign(prefs, s); refreshAll(); });
  chrome.storage.onChanged.addListener((c) => {
    let changed = false;
    for (const k in c) if (k in prefs && c[k].newValue !== undefined) { prefs[k] = c[k].newValue; changed = true; }
    if (changed) refreshAll();
  });
  const label = () => {
    if (prefs.buttonStyle === "icon" || prefs.buttonSize === "mini") return "⤓";
    const text = String(prefs.buttonText || "").trim().slice(0, 20) || t("Descargar");
    return prefs.buttonClick === "menu" ? `${text}  ▾` : text;
  };
  // Fuera del video: "x" es debajo (izquierda, centro o derecha) y "sd" al costado.
  const outside = () => prefs.buttonPosition[0] === "x" || prefs.buttonPosition === "sd";
  const anchoredRight = () => prefs.buttonPosition === "tr" || prefs.buttonPosition === "br" || prefs.buttonPosition === "xr";
  const centered = () => prefs.buttonPosition === "tc" || prefs.buttonPosition === "xc";
  // Sobre un color claro el texto va oscuro para que se lea.
  const ink = (hex) => {
    const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
    return r * 0.299 + g * 0.587 + b * 0.114 > 160 ? "#0b1120" : "#f1f5f9";
  };

  function paint() {
    if (!host) return;
    const root = host.shadowRoot || shadow;
    root.querySelector(".wrap").className = `wrap ${anchoredRight() ? "right" : ""} ${centered() ? "center" : ""}`;
    button.className = `main ${prefs.buttonStyle} ${prefs.buttonSize}`;
    const color = /^#[0-9a-f]{6}$/i.test(prefs.buttonColor) ? prefs.buttonColor : "#2563eb";
    button.style.setProperty("--accent", color);
    button.style.setProperty("--ink", ink(color));
    button.title = prefs.buttonClick === "menu" ? "Descargar con Descárgalo" : t("Descargar con Descárgalo (clic derecho: más opciones)");
    button.setAttribute("aria-label", t("Descargar con Descárgalo"));
  }

  // Aplica al instante lo que se cambie en la configuración.
  function refreshAll() {
    if (!host) return prefs.buttonAlways ? showFirst() : undefined;
    if (!active()) return void (host.style.display = "none");
    paint();
    if (!jobId) button.textContent = label();
    if (prefs.buttonAlways) showFirst();
    else if (host.style.display !== "none") { place(); scheduleHide(); }
  }

  // Algunos reproductores (Reddit, componentes web) viven dentro de un shadow DOM.
  const shadowOf = (el) => el.shadowRoot || (el instanceof HTMLElement && el.tagName.includes("-") ? globalThis.chrome?.dom?.openOrClosedShadowRoot?.(el) : null);
  let found = [], foundAt = -Infinity;
  function videos() {
    if (performance.now() - foundAt < 1500 && found.every((v) => v.isConnected)) return found;
    found = [];
    const walk = (root) => {
      found.push(...root.querySelectorAll("video"));
      for (const el of root.querySelectorAll("*")) { const inner = el !== host && shadowOf(el); if (inner) walk(inner); }
    };
    walk(document);
    foundAt = performance.now();
    return found;
  }

  function showFirst() {
    if (!active()) return;
    const v = videos().find((v) => {
      const r = v.getBoundingClientRect();
      return r.width >= 200 && r.height >= 110 && r.bottom > 0 && r.top < innerHeight;
    });
    if (v && !jobId && (!menu || menu.hidden)) show(v);
  }
  const ask = (m) => chrome.runtime.sendMessage({ page: location.href, src: video?.currentSrc, poster: video?.poster, ...m }).catch(() => null);
  const mb = (b) => (b > 0 ? `≈ ${b >= 1073741824 ? (b / 1073741824).toFixed(1) + " GB" : (b / 1048576).toFixed(b < 10485760 ? 1 : 0) + " MB"}` : "");

  function create() {
    host = document.createElement("div");
    host.id = "descargalo-boton";
    host.style.cssText = "position:fixed;z-index:2147483647;display:none";
    const root = host.attachShadow({ mode: "open" });
    const style = document.createElement("style");
    style.textContent = `
      * { box-sizing: border-box; font: 600 13px "Segoe UI", system-ui, sans-serif; }
      button { cursor: pointer; border: 0; color: #f1f5f9; }
      button:focus-visible { outline: 2px solid #93c5fd; outline-offset: 1px; }
      .wrap { display: flex; flex-direction: column; align-items: flex-start; }
      .wrap.right { align-items: flex-end; }
      .wrap.center { align-items: center; }
      .wrap.up { flex-direction: column-reverse; }
      .main { --accent: #2563eb; color: var(--ink, #f1f5f9); background: var(--accent); border-radius: 8px; padding: 9px 14px; box-shadow: 0 4px 14px #0008; white-space: nowrap; }
      .main.minimal { background: #0b1120b8; border: 1px solid var(--accent); box-shadow: none; }
      .main.minimal:hover { background: var(--accent); }
      .main.minimal { color: #f1f5f9; }
      .main.minimal:hover { color: var(--ink, #f1f5f9); }
      .main.ghost { background: #0b1120; color: #f1f5f9; opacity: .35; box-shadow: none; }
      .main.ghost:hover, .main.ghost:focus-visible { opacity: 1; background: var(--accent); color: var(--ink, #f1f5f9); }
      .main.icon { border-radius: 50%; min-width: 34px; height: 34px; padding: 0 9px; font-size: 16px; }
      .main.small { padding: 5px 9px; font-size: 11px; border-radius: 6px; }
      .main.icon.small { min-width: 28px; height: 28px; padding: 0 6px; font-size: 13px; border-radius: 50%; }
      .main.mini { padding: 2px 6px; font-size: 12px; border-radius: 5px; min-height: 22px; min-width: 24px; opacity: .75; }
      .main.mini:hover { opacity: 1; }
      .menu.links button { color: #94a3b8; font-weight: 400; font-size: 12px; }
      .menu { margin: 6px 0; width: 260px; max-height: min(420px, 70vh); overflow: auto; background: #0f172a;
              border: 1px solid #2d3a56; border-radius: 10px; padding: 6px; box-shadow: 0 10px 30px #000a; }
      .menu button { display: flex; justify-content: space-between; width: 100%; background: transparent;
              border-radius: 6px; padding: 8px 10px; text-align: left; }
      .menu button:hover { background: #1e2942; }
      .menu small, .menu div { color: #94a3b8; font-weight: 400; font-size: 12px; }
      .menu div { padding: 8px 10px 4px; }
      .opts label { display: flex; align-items: center; gap: 8px; padding: 4px 10px; color: #f1f5f9; cursor: pointer; }
      .opts .cut { display: flex; align-items: center; gap: 6px; padding: 4px 10px 6px; }
      .opts input[type=text], .opts input:not([type]) { width: 70px; background: #1e2942; color: #f1f5f9; border: 1px solid #2d3a56; border-radius: 6px; padding: 4px 6px; }`;
    button = document.createElement("button");
    button.addEventListener("click", (e) => {
      stop(e);
      if (!e.isTrusted || jobId) return;
      if (!menu.hidden) return closeMenu();
      if (prefs.buttonClick === "menu") return openMenu();
      const [kind, quality] = prefs.buttonClick.split(":");
      start(kind, quality, kind === "audio" ? "MP3" : quality ? `${quality}p` : t("Mejor calidad"));
    });
    button.addEventListener("contextmenu", (e) => { stop(e); if (e.isTrusted && !jobId) openMenu(); });
    menu = document.createElement("div");
    menu.className = "menu";
    menu.hidden = true;
    for (const t of ["click", "dblclick", "mousedown", "pointerdown", "wheel"]) menu.addEventListener(t, (e) => e.stopPropagation());
    // Lo que se escribe aquí no debe activar los atajos de la página.
    for (const t of ["keydown", "keyup", "keypress"]) host.addEventListener(t, (e) => e.stopPropagation());
    const wrap = document.createElement("div");
    wrap.className = "wrap";
    wrap.append(button, menu);
    root.append(style, wrap);
    // Fuera del video, mientras el ratón está encima del botón no se esconde.
    host.addEventListener("mouseenter", () => clearTimeout(hideTimer));
    host.addEventListener("mouseleave", () => { if (!prefs.buttonAlways) scheduleHide(); });
    shadow = root;
    paint();
  }

  const stop = (e) => { e.preventDefault(); e.stopPropagation(); };
  const closeMenu = () => { menu.hidden = true; paint(); place(); scheduleHide(); };

  function item(text, detail, kind, quality) {
    const b = document.createElement("button");
    const name = document.createElement("span");
    name.textContent = text;
    const extra = document.createElement("small");
    extra.textContent = detail;
    b.append(name, extra);
    b.addEventListener("click", (e) => { stop(e); if (e.isTrusted) start(kind, quality, text); });
    return b;
  }

  function note(text) {
    const d = document.createElement("div");
    d.textContent = text;
    return d;
  }

  function options(withSubs) {
    const box = document.createElement("div");
    box.className = "opts";
    box.style.padding = "0";
    const label = document.createElement("label");
    const subs = document.createElement("input");
    subs.type = "checkbox";
    subs.checked = opts.subs;
    subs.onchange = () => (opts.subs = subs.checked);
    label.append(subs, t("Con subtítulos"));
    const hidden = document.createElement("label");
    const keep = document.createElement("input");
    keep.type = "checkbox";
    keep.checked = opts.private;
    keep.onchange = () => (opts.private = keep.checked);
    hidden.append(keep, t("Guardar en privado"));
    const cut = document.createElement("div");
    cut.className = "cut";
    const field = (key, hint) => {
      const i = document.createElement("input");
      i.value = opts[key];
      i.placeholder = hint;
      i.setAttribute("aria-label", key === "start" ? "Recortar desde" : t("Recortar hasta"));
      i.oninput = () => (opts[key] = i.value);
      return i;
    };
    const from = field("start", "0:00"), to = field("end", t("final"));
    cut.append(t("Recorte"), from, "a", to);
    // Marcar el fragmento mientras se ve el video, sin escribir tiempos.
    const marks = document.createElement("div");
    marks.className = "cut";
    const clock = (s) => {
      const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), sec = String(Math.floor(s % 60)).padStart(2, "0");
      return h ? `${h}:${String(m).padStart(2, "0")}:${sec}` : `${m}:${sec}`;
    };
    const mark = (text, key, input) => link(text, () => {
      if (video) opts[key] = input.value = clock(video.currentTime);
    });
    marks.append(mark(t("⇤ Desde aquí"), "start", from), mark(t("Hasta aquí ⇥"), "end", to));
    if (withSubs) box.append(label);
    box.append(cut, marks);
    box.prepend(hidden);
    if (video && isFinite(video.duration) && video.duration > 1 && prefs.trimStyle !== "numbers") {
      box.append(dlTrimBar(video.duration, (start, end) => { opts.start = from.value = start; opts.end = to.value = end; }));
      if (prefs.trimStyle === "bar") cut.hidden = true;
    }
    return box;
  }

  function fill(info) {
    menu.replaceChildren(note("OPCIONES"), options(!info?.direct), note("VIDEO"));
    if (info?.error?.startsWith("Abre")) {
      menu.replaceChildren(note(t("Abre la aplicación Descárgalo para descargar este video.")), ...buttonLinks());
      return;
    }
    if (info?.direct) {
      menu.append(item(t("Video original"), "", "video", ""));
    } else {
      menu.append(item(t("Mejor calidad"), "", "video", ""));
      menu.append(item(t("Video + subtítulos + transcripción"), "", "video", "completo"));
      if (info?.ok && info.qualities.length) {
        for (const q of info.qualities) menu.append(item(`${q.height}p`, mb(q.size), "video", q.height));
      } else if (info === undefined) {
        menu.append(note(t("Buscando calidades...")));
      } else {
        for (const q of [1080, 720, 480]) menu.append(item(t("Hasta {q}p", { q }), "", "video", q));
      }
    }
    menu.append(note("SOLO AUDIO"), item("MP3", "compatible", "audio", "mp3"), item(t("Audio original"), t("sin convertir"), "audio", ""));
    menu.append(...buttonLinks());
  }

  const buttonLinks = () => [note("BOTÓN"), link(t("Ocultar en este sitio"), hideHere), link(t("Cambiar diseño o posición"), () => { closeMenu(); ask({ type: "overlay-options" }); })];

  function link(text, action) {
    const b = document.createElement("button");
    b.textContent = text;
    b.addEventListener("click", (e) => { stop(e); if (e.isTrusted) action(); });
    return b;
  }

  async function hideHere() {
    const { blockedSites } = await chrome.storage.local.get({ blockedSites: [] });
    menu.hidden = true;
    host.style.display = "none";
    await chrome.storage.local.set({ blockedSites: [...new Set([...blockedSites, site])] });
  }

  async function openMenu() {
    clearTimeout(hideTimer);
    menu.hidden = false;
    fit();
    const target = video;
    fill(undefined);
    const info = await ask({ type: "overlay-info" });
    if (target === video && !menu.hidden) fill(info);
  }

  async function start(kind, quality, label) {
    menu.hidden = true;
    button.textContent = t("Enviando...");
    button.className = `main ${prefs.buttonStyle === "icon" ? "solid" : prefs.buttonStyle} small`;
    const r = await ask({ type: "overlay-send", kind, quality, ...opts });
    if (!r?.ok) {
      button.textContent = r?.error?.startsWith("Para esto") ? "Requiere la app Descárgalo" : r?.error || t("No se pudo");
      return scheduleHide(5000);
    }
    if (r.browser) {
      button.textContent = t("✓ En las descargas del navegador");
      return scheduleHide(4000);
    }
    opts.start = opts.end = "";
    jobId = r.id;
    clearTimeout(hideTimer);
    clearInterval(progressTimer);
    progressTimer = setInterval(async () => {
      const j = await ask({ type: "job", id: jobId });
      const pct = j?.total ? Math.floor((j.done / j.total) * 100) + "%" : "";
      if (j && (j.state === "running" || j.state === "queued")) {
        button.textContent = t("Descargando {label} {pct}", { label, pct });
        return;
      }
      clearInterval(progressTimer);
      button.textContent = j?.state === "done" ? t("✓ Listo · {label}", { label }) : j?.state === "paused" ? t("Pausado en Descárgalo") : t("Falló: mira la app");
      jobId = undefined;
      scheduleHide(5000);
    }, 800);
  }

  function scheduleHide(ms = 3000) {
    clearTimeout(hideTimer);
    hideTimer = setTimeout(() => {
      if (jobId || !menu.hidden) return;
      // Restaura el aspecto normal después de mostrar un resultado.
      paint();
      button.textContent = label();
      if (!prefs.buttonAlways) host.style.display = "none";
    }, ms);
  }

  function videoAt(x, y) {
    for (const v of videos()) {
      const r = v.getBoundingClientRect();
      if (r.width >= 200 && r.height >= 110 && x >= r.left && x <= r.right && y >= r.top && y <= r.bottom) return v;
    }
  }

  function place() {
    const r = video.getBoundingClientRect();
    const parent = document.fullscreenElement || document.documentElement;
    if (host.parentNode !== parent) parent.append(host);
    const [v, h] = prefs.buttonPosition;
    const width = document.documentElement.clientWidth;
    const left = Math.max(0, r.left), right = Math.min(innerWidth, r.right);
    const top = Math.max(0, r.top), bottom = Math.min(innerHeight, r.bottom);
    const tall = button.offsetHeight || 36, wide = button.offsetWidth || 120;
    Object.assign(host.style, { left: "auto", right: "auto", top: "auto", bottom: "auto", transform: "" });
    const across = () => {
      if (anchoredRight()) host.style.right = Math.max(0, width - right) + (outside() ? 0 : 10) + "px";
      else if (centered()) { host.style.left = (left + right) / 2 + "px"; host.style.transform = "translateX(-50%)"; }
      else host.style.left = left + (outside() ? 0 : 10) + "px";
    };
    // Al costado: a la derecha del video si hay sitio, si no a la izquierda, y si no debajo.
    const side = prefs.buttonPosition === "sd" && (r.right + wide + 8 <= width ? r.right + 8 : r.left - wide - 8 >= 0 ? r.left - wide - 8 : null);
    if (typeof side === "number") {
      host.style.left = side + "px";
      host.style.top = top + "px";
    } else if (outside() && r.bottom + tall + 6 <= innerHeight) {
      across();
      host.style.top = r.bottom + 6 + "px";
    } else if (outside() || v === "b") {
      // Sin sitio fuera (pantalla completa, video al borde) va dentro, sobre la barra de controles.
      across();
      host.style.bottom = Math.max(0, innerHeight - bottom) + 56 + "px";
    } else {
      across();
      host.style.top = top + 10 + "px";
    }
    if (!menu.hidden) fit();
  }

  // El menú no puede salirse de la ventana: abre hacia donde haya sitio.
  function fit() {
    const wrap = shadow.querySelector(".wrap");
    const r = button.getBoundingClientRect();
    const below = innerHeight - r.bottom;
    const up = below < 280 && r.top > below;
    wrap.classList.toggle("up", up);
    if (up) Object.assign(host.style, { top: "auto", bottom: innerHeight - r.bottom + "px" });
    else Object.assign(host.style, { bottom: "auto", top: r.top + "px" });
    if (!anchoredRight() && !centered() && r.left + 270 > innerWidth) {
      wrap.classList.add("right");
      Object.assign(host.style, { left: "auto", right: Math.max(0, document.documentElement.clientWidth - r.right) + "px" });
    }
    menu.style.maxHeight = Math.max(160, Math.min(420, (up ? r.top : below) - 16)) + "px";
  }

  function show(v) {
    if (!host) create();
    if (v !== video) opts.start = opts.end = "";
    if (v !== video || host.style.display === "none") button.textContent = label();
    video = v;
    // Primero visible: así se puede medir el botón para colocarlo fuera del video.
    host.style.display = "block";
    place();
    if (!prefs.buttonAlways) scheduleHide();
  }

  // Los eventos de video no salen de un shadow DOM: se revisa cada cierto tiempo.
  setInterval(() => { if (prefs.buttonAlways && !document.hidden) showFirst(); }, 2500);

  let last = 0;
  document.addEventListener("mousemove", (e) => {
    if (!active() || Date.now() - last < 150 || e.target === host) return;
    last = Date.now();
    const v = videoAt(e.clientX, e.clientY);
    if (!v || (host && (jobId || !menu.hidden))) return;
    show(v);
  }, { passive: true, capture: true });
  // Con "siempre visible", el botón aparece cuando el video empieza a cargar.
  document.addEventListener("loadedmetadata", () => { if (prefs.buttonAlways) showFirst(); }, true);
  document.addEventListener("fullscreenchange", () => { if (host && video?.isConnected && host.style.display !== "none") place(); });
  window.addEventListener("resize", () => { if (host && video?.isConnected) place(); }, { passive: true });
  document.addEventListener("scroll", () => { if (host && video?.isConnected) place(); }, { passive: true, capture: true });
  document.addEventListener("click", (e) => { if (host && e.target !== host && !menu.hidden) closeMenu(); }, true);
  // En sitios de una sola página, al cambiar de video se cierra el menú anterior.
  document.addEventListener("loadstart", (e) => { if (host && e.target === video && !jobId) { menu.hidden = true; host.style.display = "none"; } }, true);
})();
