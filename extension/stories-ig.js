// Historias y destacadas de Instagram. yt-dlp no puede leerlas (responde «You need to log in»
// aun con cookies válidas), así que el archivo se toma de la propia pestaña: de la página y,
// si no, preguntando a Instagram con la sesión del navegador. Ninguna cookie sale de él.
(() => {
  const APP_ID = "936619743392459"; // identificador público de la web de Instagram
  const FAIL = "Instagram no entregó el archivo. Usa «Grabar esta pestaña».";
  const LOGIN = "Inicia sesión en Instagram en esta pestaña y vuelve a intentar";
  const WAIT = "Instagram pide ir más despacio. Espera unos minutos.";

  const ours = (address) => {
    try {
      const u = new URL(address);
      return u.protocol === "https:" && /(^|\.)(cdninstagram\.com|fbcdn\.net)$/.test(u.hostname);
    } catch { return false; }
  };
  const best = (list) => [...(list || [])].sort((a, b) => (b.width || 0) - (a.width || 0))[0]?.url;

  /** De un elemento de la historia, el archivo en su mayor calidad. */
  function fileOf(item) {
    const video = best(item?.video_versions);
    const src = video || best(item?.image_versions2?.candidates);
    return src && ours(src) ? { tag: video ? "VIDEO" : "IMG", src } : null;
  }

  /** La imagen más grande que ofrece la página. */
  function largest(seen) {
    const sizes = (seen.set || "").split(",").map((part) => part.trim().split(/\s+/)).filter((p) => p[1]?.endsWith("w"));
    return sizes.sort((a, b) => parseInt(b[1], 10) - parseInt(a[1], 10))[0]?.[0] || seen.src;
  }

  /** Pregunta a `stories-ig-page.js`, que corre dentro de la página, por el video visible. */
  function fromPage() {
    if (typeof document === "undefined") return "";
    document.dispatchEvent(new CustomEvent("descargalo-ig"));
    const url = document.documentElement.dataset.descargaloIg || "";
    delete document.documentElement.dataset.descargaloIg;
    return url;
  }

  async function find(page, seen, fetcher = fetch, source = fromPage) {
    const url = new URL(page);
    const [, user, id] = /^\/stories\/([^/]+)(?:\/(\d+))?/.exec(url.pathname) || [];
    if (!user || !seen) return { error: "No veo ninguna historia en pantalla" };

    // Primero lo que la página ya tiene: es justo lo que se está viendo.
    const src = seen.tag === "VIDEO" ? source() : largest(seen);
    if (src && ours(src)) return { tag: seen.tag, src };
    // En las destacadas el número es del álbum, no de lo que se ve.
    if (user === "highlights" || !id) return { error: FAIL };

    try {
      const r = await fetcher(`${url.origin}/api/v1/media/${id}/info/`, { credentials: "include", headers: { "X-IG-App-ID": APP_ID } });
      if (r.status === 401 || r.status === 403) throw new Error(LOGIN);
      if (r.status === 429) throw new Error(WAIT);
      if (!r.ok) throw new Error(FAIL);
      // Sin sesión, Instagram contesta con la página de entrada en vez de datos.
      const data = await r.json().catch(() => { throw new Error(LOGIN); });
      return fileOf(data.items?.[0]) || { error: FAIL };
    } catch (e) {
      return { error: [LOGIN, WAIT].includes(e.message) ? e.message : FAIL };
    }
  }

  self.dlInstagram = { find };
})();
