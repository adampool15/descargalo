// Reglas de las historias, sin tocar la página. LinkedIn y Reddit no tienen historias:
// en ellas sirven los botones de video e imagen.
(() => {
  const RULES = [
    ["instagram", "instagram.com", /^\/stories\/([^/]+)\/(?:\d+)?/],
    ["facebook", "facebook.com", /^\/stories\/(\d+)/],
    ["tiktok", "tiktok.com", /^\/@([^/]+)\/story\/\d+/],
  ];
  const NO_FILE = "Esta historia no permite bajar el archivo. Usa «Grabar esta pestaña».";

  function storyOf(address) {
    let url;
    try { url = new URL(address); } catch { return null; }
    const host = url.hostname.replace(/^www\./, "");
    for (const [network, domain, path] of RULES) {
      const m = url.protocol === "https:" && host === domain && path.exec(url.pathname);
      if (m) return { network, user: network === "facebook" || m[1] === "highlights" ? "" : m[1] };
    }
    return null;
  }

  /** La descarga que corresponde al video o imagen que se está viendo, o `{ error }`. */
  function plan(page, media) {
    const story = storyOf(page);
    if (!story) return { error: "Abre una historia para guardarla" };
    if (!media) return { error: "No veo ninguna historia en pantalla" };
    const title = story.user ? `Historia de ${story.user}` : "Historia";
    if (/^https?:\/\//.test(media.src || "")) {
      const id = /\/(\d+)\/?$/.exec(new URL(page).pathname)?.[1] || "";
      const filename = `${[title, id].filter(Boolean).join(" ")}.${media.tag === "VIDEO" ? "mp4" : "jpg"}`;
      return { kind: "direct", url: media.src, referer: page, title, filename };
    }
    if (media.tag !== "VIDEO" || story.network !== "tiktok") return { error: NO_FILE };
    const url = page.replace("/story/", "/video/");
    return { kind: "video", url, referer: page, title };
  }

  self.dlStories = { storyOf, plan };
})();
