// Botón «Guardar historia»: aparece solo mientras se está viendo una historia.
(() => {
  if (window !== window.top) return;
  const prefs = { storyButton: true, blockedSites: [] };
  let host, button, label;
  chrome.storage.local.get(prefs).then((s) => Object.assign(prefs, s));
  chrome.storage.onChanged.addListener((c) => {
    for (const k in c) if (k in prefs && c[k].newValue !== undefined) prefs[k] = c[k].newValue;
  });

  /** Lo que ocupa más pantalla. Un video pesa más que la imagen que tenga detrás. */
  function onScreen() {
    const best = {};
    for (const el of document.querySelectorAll("video, img")) {
      const r = el.getBoundingClientRect();
      const w = Math.min(r.right, innerWidth) - Math.max(r.left, 0);
      const h = Math.min(r.bottom, innerHeight) - Math.max(r.top, 0);
      if (w < 200 || h < 250) continue;
      if (!best[el.tagName] || w * h > best[el.tagName].area) best[el.tagName] = { el, area: w * h };
    }
    const found = (best.VIDEO || best.IMG)?.el;
    if (!found) return null;
    // La miniatura y la duración ayudan a reconocer cuál es dentro de una destacada.
    const poster = found.poster || (found.tagName === "VIDEO" ? best.IMG?.el.currentSrc || "" : "");
    return { tag: found.tagName, src: found.currentSrc || found.src, poster, duration: found.duration || 0 };
  }

  function create() {
    host = document.createElement("div");
    host.id = "descargalo-historia";
    host.style.cssText = "position:fixed;z-index:2147483647;right:20px;bottom:20px;display:none";
    const root = host.attachShadow({ mode: "open" });
    const style = document.createElement("style");
    style.textContent = `button { font: 600 14px "Segoe UI", system-ui, sans-serif; color: #f1f5f9; background: #0b1120ee; border: 1px solid #60a5fa; border-radius: 8px; min-height: 40px; max-width: 320px; padding: 8px 14px; cursor: pointer; }
      button:hover { background: #2563eb; } button:focus-visible { outline: 2px solid #93c5fd; }`;
    button = document.createElement("button");
    button.type = "button";
    button.setAttribute("aria-live", "polite");
    button.addEventListener("click", async (e) => {
      e.preventDefault();
      e.stopPropagation();
      // Se mira en el momento del clic: la historia avanza sola.
      const page = location.href;
      let media = onScreen();
      button.textContent = "…";
      let r = null;
      if (media && dlStories.storyOf(page)?.network === "instagram") {
        const found = await dlInstagram.find(page, media);
        if (found.error) r = { ok: false, error: found.error };
        else media = found;
      }
      r ||= await chrome.runtime.sendMessage({ type: "overlay-story", page, media }).catch(() => null);
      button.textContent = r?.ok ? "✓ " + label : t(r?.error || "No se pudo descargar");
      setTimeout(() => (button.textContent = label), r?.ok ? 2500 : 7000);
    });
    root.append(style, button);
  }

  // Estas redes cambian de página sin recargar: se revisa cada segundo.
  setInterval(() => {
    const show = prefs.storyButton && !prefs.blockedSites.includes(location.hostname.replace(/^www\./, "")) && !!dlStories.storyOf(location.href);
    if (!show) return void (host && (host.style.display = "none"));
    if (!host) {
      create();
      label = "⤓ " + t("Guardar historia");
      button.textContent = label;
    }
    const parent = document.fullscreenElement || document.documentElement;
    if (host.parentNode !== parent) parent.append(host);
    host.style.display = "block";
  }, 1000);
})();
