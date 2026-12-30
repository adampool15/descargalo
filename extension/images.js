// Botón de descarga sobre las imágenes (publicaciones, historias, galerías).
(() => {
  const prefs = { imageButton: true, blockedImageSites: [] };
  const site = location.hostname;
  let host, button, image, hideTimer;
  const active = () => prefs.imageButton && !prefs.blockedImageSites.includes(site.replace(/^www\./, "")) && !prefs.blockedImageSites.includes(site);
  chrome.storage.local.get(prefs).then((s) => Object.assign(prefs, s));
  chrome.storage.onChanged.addListener((c) => {
    for (const k in c) if (k in prefs && c[k].newValue !== undefined) prefs[k] = c[k].newValue;
    if (host && !active()) host.style.display = "none";
  });

  function create() {
    host = document.createElement("div");
    host.id = "descargalo-imagen";
    host.style.cssText = "position:fixed;z-index:2147483647;display:none";
    const root = host.attachShadow({ mode: "open" });
    const style = document.createElement("style");
    style.textContent = `button { font: 600 14px "Segoe UI", system-ui, sans-serif; color: #f1f5f9; background: #0b1120d9; border: 1px solid #60a5fa; border-radius: 8px; min-width: 32px; height: 32px; padding: 0 9px; cursor: pointer; }
      button:hover { background: #2563eb; } button:focus-visible { outline: 2px solid #93c5fd; }`;
    button = document.createElement("button");
    button.type = "button";
    button.title = t("Descargar imagen");
    button.setAttribute("aria-label", t("Descargar imagen"));
    button.addEventListener("click", async (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (!e.isTrusted || !image) return;
      button.textContent = "…";
      const r = await chrome.runtime.sendMessage({ type: "overlay-image", src: image.currentSrc || image.src, title: image.alt || document.title, page: location.href }).catch(() => null);
      button.textContent = r?.ok ? "✓" : "✕";
      button.title = r?.ok ? t("Descargar imagen") : r?.error || t("Descargar imagen");
    });
    root.append(style, button);
  }

  /** La imagen grande que está bajo el puntero, aunque la tape una capa transparente. */
  function imageAt(x, y, root = document) {
    for (const el of root.elementsFromPoint(x, y)) {
      if (el === host) continue;
      if (el.tagName === "VIDEO") return null;
      if (el.tagName === "IMG") {
        const r = el.getBoundingClientRect();
        if (r.width >= 220 && r.height >= 160 && /^https?:/.test(el.currentSrc || el.src)) return el;
      }
      if (el.shadowRoot && el.shadowRoot !== root) {
        const inner = imageAt(x, y, el.shadowRoot);
        if (inner) return inner;
      }
    }
    return null;
  }

  let last = 0;
  document.addEventListener("mousemove", (e) => {
    if (!active() || e.target === host || Date.now() - last < 200) return;
    last = Date.now();
    const found = imageAt(e.clientX, e.clientY);
    if (!found) return;
    if (!host) create();
    if (found !== image) button.textContent = "⤓";
    image = found;
    const r = image.getBoundingClientRect();
    const parent = document.fullscreenElement || document.documentElement;
    if (host.parentNode !== parent) parent.append(host);
    host.style.left = Math.min(innerWidth, r.right) - 44 + "px";
    host.style.top = Math.max(0, r.top) + 10 + "px";
    host.style.display = "block";
    clearTimeout(hideTimer);
    hideTimer = setTimeout(() => (host.style.display = "none"), 2500);
  }, { passive: true, capture: true });
  document.addEventListener("scroll", () => { if (host) host.style.display = "none"; }, { passive: true, capture: true });
})();
