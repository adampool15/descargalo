// Historias y destacadas de Instagram. yt-dlp no puede leerlas (responde «You need to log in»
// aun con cookies válidas), así que se piden a Instagram desde la propia pestaña: la sesión
// la pone el navegador y ninguna cookie sale de él.
(() => {
  const APP_ID = "936619743392459"; // identificador público de la web de Instagram
  const FAIL = "Instagram no entregó el archivo. Usa «Grabar esta pestaña».";
  const LOGIN = "Inicia sesión en Instagram en esta pestaña y vuelve a intentar";
  const WAIT = "Instagram pide ir más despacio. Espera unos minutos.";

  const fileName = (address) => {
    try { return new URL(address).pathname.split("/").pop() || ""; } catch { return ""; }
  };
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

  /** Cuál de los elementos es el que se está viendo: por nombre de archivo o por duración. */
  function match(items, seen) {
    if (items.length === 1) return items[0];
    const shown = [seen.src, seen.poster].map((a) => fileName(a || "")).filter(Boolean);
    const named = items.find((i) =>
      [...(i.video_versions || []), ...(i.image_versions2?.candidates || [])].some((v) => shown.includes(fileName(v.url))));
    if (named) return named;
    if (!(seen.duration > 0)) return null;
    const close = items.filter((i) => Math.abs((i.video_duration || 0) - seen.duration) < 0.15);
    return close.length === 1 ? close[0] : null;
  }

  async function find(page, seen, fetcher = fetch) {
    const url = new URL(page);
    const [, user, id] = /^\/stories\/([^/]+)(?:\/(\d+))?/.exec(url.pathname) || [];
    if (!user || !seen) return { error: "No veo ninguna historia en pantalla" };

    const ask = async (path) => {
      const r = await fetcher(`${url.origin}/api/v1/${path}`, { credentials: "include", headers: { "X-IG-App-ID": APP_ID } });
      if (r.status === 401 || r.status === 403) throw new Error(LOGIN);
      if (r.status === 429) throw new Error(WAIT);
      if (!r.ok) throw new Error(FAIL);
      // Sin sesión, Instagram contesta con la página de entrada en vez de datos.
      return r.json().catch(() => { throw new Error(LOGIN); });
    };

    try {
      let item;
      if (user !== "highlights" && id) {
        item = (await ask(`media/${id}/info/`)).items?.[0];
      } else {
        let reel = `highlight:${id}`;
        if (user !== "highlights") {
          reel = (await ask(`users/web_profile_info/?username=${encodeURIComponent(user)}`)).data?.user?.id;
          if (!reel) return { error: FAIL };
        }
        const items = (await ask(`feed/reels_media/?reel_ids=${encodeURIComponent(reel)}`)).reels?.[reel]?.items || [];
        item = match(items, seen);
      }
      return fileOf(item) || { error: FAIL };
    } catch (e) {
      return { error: [LOGIN, WAIT].includes(e.message) ? e.message : FAIL };
    }
  }

  self.dlInstagram = { find };
})();
