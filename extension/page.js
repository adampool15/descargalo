// Guarda la página como un HTML en un solo archivo o como Markdown, sin programas ni cuentas.

/** Se ejecuta dentro de la página: copia lo que se ve y marca los recursos que faltan traer. */
function snapshotPage() {
  const resources = [];
  const mark = (url, kind, base = document.baseURI) => {
    let abs;
    try { abs = new URL(url, base).href; } catch { return ""; }
    if (abs.startsWith("data:")) return abs;
    if (!/^https?:/.test(abs)) return "";
    let i = resources.findIndex((r) => r.url === abs && r.kind === kind);
    if (i < 0) i = resources.push({ url: abs, kind }) - 1;
    return `dlres:${i}:`;
  };
  const css = (text, base) => text.replace(/url\(\s*(["']?)(.*?)\1\s*\)/g, (_, q, u) => (u.startsWith("#") || u.startsWith("dlres:") ? `url("${u}")` : `url("${mark(u, "asset", base)}")`));
  const rules = (sheet) => [...sheet.cssRules].map((r) => {
    if (!r.styleSheet) return css(r.cssText, sheet.href || document.baseURI);
    try { return rules(r.styleSheet); } catch { return ""; }
  }).join("\n");

  const copy = document.documentElement.cloneNode(true);
  const originals = [document.documentElement, ...document.documentElement.querySelectorAll("*")];
  const copies = [copy, ...copy.querySelectorAll("*")];
  const drop = [];
  originals.forEach((source, i) => {
    const e = copies[i];
    const tag = e.localName;
    if (["script", "noscript", "base", "object", "embed", "template", "descargalo-overlay"].includes(tag) || e.id?.startsWith("descargalo-")) return drop.push(e);
    if (tag === "meta" && e.hasAttribute("http-equiv")) return drop.push(e);
    if (tag === "link" && !/icon/i.test(e.rel)) return drop.push(e);
    if (tag === "style") return drop.push(e);
    for (const a of [...e.attributes]) {
      if (/^on/i.test(a.name) || ["integrity", "nonce", "ping", "srcset", "sizes", "action", "formaction"].includes(a.name) || /^\s*javascript:/i.test(a.value)) e.removeAttribute(a.name);
    }
    if (e.hasAttribute("style")) e.setAttribute("style", css(e.getAttribute("style"), document.baseURI));
    // Lo que la persona escribió o el sitio esconde en formularios no se guarda.
    if (tag === "input") {
      if (["password", "hidden", "file"].includes(source.type)) return drop.push(e);
      e.removeAttribute("value");
    }
    if (tag === "textarea") e.textContent = "";
    if (tag === "a" && e.hasAttribute("href") && !e.getAttribute("href").startsWith("#")) e.setAttribute("href", source.href);
    if (tag === "img") {
      e.setAttribute("src", mark(source.currentSrc || source.src, "asset"));
      e.removeAttribute("loading");
    }
    if (tag === "source") return drop.push(e);
    if (tag === "link") e.setAttribute("href", mark(source.href, "asset"));
    if (tag === "video" || tag === "audio") {
      e.removeAttribute("src");
      if (e.hasAttribute("poster")) e.setAttribute("poster", mark(source.poster, "asset"));
    }
    if (tag === "iframe") {
      const a = document.createElement("a");
      if (/^https?:/.test(source.src)) a.href = source.src;
      a.textContent = source.title || a.href;
      e.replaceWith(a);
    }
    if (tag === "canvas") {
      try {
        const img = document.createElement("img");
        img.src = source.toDataURL();
        e.replaceWith(img);
      } catch { /* lienzo con contenido ajeno: queda vacío */ }
    }
  });
  drop.forEach((e) => e.remove());

  const head = copy.querySelector("head") || copy.insertBefore(document.createElement("head"), copy.firstChild);
  for (const sheet of [...document.styleSheets, ...document.adoptedStyleSheets]) {
    if (sheet.disabled) continue;
    const style = document.createElement("style");
    if (sheet.media?.mediaText) style.media = sheet.media.mediaText;
    try { style.textContent = rules(sheet); }
    catch {
      // Hoja de otro dominio: la trae la extensión.
      if (!sheet.href) continue;
      style.textContent = mark(sheet.href, "css");
    }
    head.append(style);
  }
  // El archivo guardado no ejecuta código ni llama a ningún servidor.
  const csp = document.createElement("meta");
  csp.httpEquiv = "Content-Security-Policy";
  csp.content = "default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src data:; media-src data:";
  const charset = document.createElement("meta");
  charset.setAttribute("charset", "utf-8");
  head.prepend(charset, csp);
  return { html: `<!DOCTYPE html>\n<!-- Guardada con Descárgalo desde ${location.origin}${location.pathname.replace(/--/g, "%2D%2D")} -->\n${copy.outerHTML}`, resources };
}

/** Trae los recursos (imágenes, fuentes y hojas de estilo) y los mete dentro del HTML. */
async function assemblePage({ html, resources }, fetchResource, limits = { each: 10e6, total: 60e6 }) {
  const done = [];
  let used = 0;
  let missing = 0;
  const load = async ({ url, kind }) => {
    try {
      const r = await fetchResource(url);
      const type = (r.headers.get("content-type") || "").split(";")[0].trim().toLowerCase();
      const fits = kind === "css" ? type === "text/css" : /^(image|font|audio|video)\/|font|^application\/octet-stream$/.test(type);
      if (!r.ok || !fits) throw new Error();
      const blob = await r.blob();
      if (blob.size > limits.each || used + blob.size > limits.total) throw new Error();
      used += blob.size;
      return { blob, url };
    } catch { missing++; return null; }
  };
  const toData = async (blob) => {
    const bytes = new Uint8Array(await blob.arrayBuffer());
    let text = "";
    for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    return `data:${blob.type.split(";")[0]};base64,${btoa(text)}`;
  };
  // En serie por tandas: el tope total se respeta y no se abren cientos de conexiones.
  const all = [...resources];
  for (let at = 0, size = 0; at < Math.min(all.length, 600); at += size) {
    const batch = all.slice(at, at + 8);
    size = batch.length;
    await Promise.all(batch.map(async (r, k) => {
      const got = await load(r);
      if (!got) return;
      if (r.kind !== "css") { done[at + k] = await toData(got.blob); return; }
      const text = (await got.blob.text()).replace(/<\/style/gi, "<\\/style");
      done[at + k] = text.replace(/url\(\s*(["']?)(.*?)\1\s*\)/g, (_, q, u) => {
        if (u.startsWith("data:") || u.startsWith("#")) return `url("${u}")`;
        let abs;
        try { abs = new URL(u, r.url).href; } catch { return 'url("")'; }
        if (!/^https?:/.test(abs)) return 'url("")';
        return `url("dlres:${all.push({ url: abs, kind: "asset" }) - 1}:")`;
      });
    }));
  }
  const fill = (text) => text.replace(/dlres:(\d+):/g, (_, i) => done[i] || "");
  return { html: fill(fill(html)), missing };
}

/** Se ejecuta dentro de la página: el contenido principal como Markdown. */
function markdownPage() {
  const root = document.querySelector("article") || document.querySelector("main") || document.body;
  const skip = "script,style,noscript,nav,aside,footer,header,form,iframe,svg,button,select,[hidden],[aria-hidden=true],descargalo-overlay";
  const flat = (t) => t.replace(/\s+/g, " ");
  const link = (u) => u.replace(/\(/g, "%28").replace(/\)/g, "%29").replace(/ /g, "%20");
  const walk = (node, list = "") => {
    if (node.nodeType === 3) return flat(node.textContent).replace(/([\\`*_\[\]<>])/g, "\\$1");
    if (node.nodeType !== 1 || node.matches(skip)) return "";
    const tag = node.localName;
    const inner = () => [...node.childNodes].map((c) => walk(c, list)).join("");
    if (tag === "pre") return `\n\n\`\`\`\n${node.textContent.replace(/\n$/, "")}\n\`\`\`\n\n`;
    if (tag === "code") return `\`${node.textContent}\``;
    if (tag === "br") return "\n";
    if (tag === "img") return /^https?:/.test(node.src) ? `![${flat(node.alt)}](${link(node.src)})` : "";
    if (/^h[1-6]$/.test(tag)) return `\n\n${"#".repeat(Number(tag[1]))} ${inner().trim()}\n\n`;
    if (tag === "a") {
      const text = inner().trim();
      return text && /^https?:/.test(node.href) ? `[${text}](${link(node.href)})` : text;
    }
    if (tag === "strong" || tag === "b") return inner().trim() ? `**${inner().trim()}**` : "";
    if (tag === "em" || tag === "i") return inner().trim() ? `*${inner().trim()}*` : "";
    if (tag === "li") {
      const ordered = node.parentElement?.localName === "ol";
      const mark = ordered ? `${[...node.parentElement.children].indexOf(node) + 1}. ` : "- ";
      return `\n${list}${mark}${[...node.childNodes].map((c) => walk(c, list + "  ")).join("").trim()}`;
    }
    if (tag === "table") {
      const rows = [...node.rows].map((r) => `| ${[...r.cells].map((c) => walk(c).replace(/\n+/g, " ").replace(/\|/g, "\\|").trim()).join(" | ")} |`);
      if (rows.length) rows.splice(1, 0, `|${" --- |".repeat(node.rows[0].cells.length)}`);
      return `\n\n${rows.join("\n")}\n\n`;
    }
    if (tag === "blockquote") return `\n\n> ${inner().trim().replace(/\n/g, "\n> ")}\n\n`;
    const block = /^(p|div|section|article|main|ul|ol|figure|figcaption|dl|dt|dd|body)$/.test(tag);
    return block ? `\n\n${inner()}\n\n` : inner();
  };
  const body = walk(root).replace(/[ \t]+\n/g, "\n").replace(/\n[ \t]+(?![ \t]*([-\d>|]))/g, "\n").replace(/\n{3,}/g, "\n\n").trim();
  const title = flat(document.title).trim();
  return `${/^# /m.test(body) || !title ? "" : `# ${title}\n\n`}${body}\n\nFuente: ${location.href}\n`;
}

if (typeof module !== "undefined") module.exports = { snapshotPage, assemblePage, markdownPage };
