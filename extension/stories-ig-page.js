// Corre dentro de la página de Instagram. El reproductor muestra un «blob:», pero la página
// ya conoce la dirección del archivo: se lee de sus propios datos, sin pedirle nada a Instagram.
(() => {
  /** Sube desde el video hasta dar con los datos del reproductor. */
  function sourceOf(video) {
    const key = Object.keys(video || {}).find((k) => k.startsWith("__reactFiber"));
    for (let node = video?.[key], depth = 0; node && depth < 40; node = node.return, depth++) {
      for (const { data } of [node.memoizedProps?.implementations || []].flat()) {
        const url = data?.hdSrc || data?.sdSrc;
        if (typeof url === "string") return url;
      }
    }
    return "";
  }

  self.dlInstagramPage = { sourceOf };
  if (typeof document === "undefined") return;

  // La extensión pregunta con un evento y lee la respuesta en el mismo turno.
  document.addEventListener("descargalo-ig", () => {
    let best = null;
    let area = 0;
    for (const v of document.querySelectorAll("video")) {
      const r = v.getBoundingClientRect();
      const size = Math.max(0, Math.min(r.right, innerWidth) - Math.max(r.left, 0)) * Math.max(0, Math.min(r.bottom, innerHeight) - Math.max(r.top, 0));
      if (size > area) [best, area] = [v, size];
    }
    document.documentElement.dataset.descargaloIg = sourceOf(best);
  });
})();
