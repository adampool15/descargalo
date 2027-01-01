const DEFAULTS = {
  button: true, buttonPosition: "tl", buttonSize: "normal", buttonStyle: "solid", buttonColor: "#2563eb", buttonText: "", buttonAlways: false, buttonClick: "menu",
  imageButton: true, storyButton: true, trimStyle: "both", cookies: true, youtubeCookies: false, capture: false, languages: "es,en", blockedSites: [],
};
const $ = (id) => document.getElementById(id);
let state;

function preview() {
  const demo = $("demo");
  demo.hidden = !state.button;
  demo.className = `${state.buttonStyle} ${state.buttonSize}`;
  demo.style.setProperty("--accent", state.buttonColor);
  const custom = String(state.buttonText || "").trim() || t("Descargar");
  demo.textContent = state.buttonStyle === "icon" || state.buttonSize === "mini" ? "⤓" : state.buttonClick === "menu" ? `${custom} ▾` : custom;
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(state.buttonColor.slice(i, i + 2), 16));
  const ink = r * 0.299 + g * 0.587 + b * 0.114 > 160 ? "#0b1120" : "#f1f5f9";
  demo.style.color = ["solid", "icon"].includes(state.buttonStyle) ? ink : "#f1f5f9";
  // En la vista previa el video es el recuadro oscuro; "fuera" queda en el margen.
  const out = state.buttonPosition[0] === "x" || state.buttonPosition === "sd";
  $("preview").classList.toggle("below", state.buttonPosition[0] === "x");
  $("preview").classList.toggle("side", state.buttonPosition === "sd");
  const [v, h] = state.buttonPosition;
  Object.assign(demo.style, { top: "auto", bottom: "auto", left: "auto", right: "auto", transform: "" });
  if (state.buttonPosition === "sd") Object.assign(demo.style, { right: "8px", top: "10px" });
  else {
    if (h === "l") demo.style.left = out ? "0" : "10px";
    else if (h === "r") demo.style.right = out ? "0" : "10px";
    else { demo.style.left = "50%"; demo.style.transform = "translateX(-50%)"; }
    if (out) demo.style.bottom = "4px";
    else if (v === "b") demo.style.bottom = "40px";
    else demo.style.top = "10px";
  }
  for (const swatch of $("swatches").children) swatch.setAttribute("aria-pressed", swatch.dataset.color === state.buttonColor);
}

function sites() {
  $("sites").replaceChildren(...state.blockedSites.map((host) => {
    const row = document.createElement("div");
    row.className = "site";
    const name = document.createElement("span");
    name.textContent = host;
    const remove = document.createElement("button");
    remove.type = "button";
    remove.textContent = t("Volver a mostrar");
    remove.onclick = () => save("blockedSites", state.blockedSites.filter((h) => h !== host));
    row.append(name, remove);
    return row;
  }));
  if (!state.blockedSites.length) $("sites").textContent = t("Aparece en todos los sitios.");
}

async function save(key, value) {
  state[key] = value;
  await chrome.storage.local.set({ [key]: value });
  $("saved").textContent = t("Guardado. Se aplica al momento en las pestañas abiertas.");
  preview();
  sites();
}

async function init() {
  state = { ...DEFAULTS, ...(await chrome.storage.local.get(DEFAULTS)) };
  for (const [key, value] of Object.entries(DEFAULTS)) {
    const field = $(key);
    if (!field) continue;
    const check = typeof value === "boolean";
    field[check ? "checked" : "value"] = state[key];
    field.addEventListener("change", () => save(key, check ? field.checked : field.value));
  }
  for (const color of ["#2563eb", "#5b52ee", "#dc2626", "#ea580c", "#16a34a", "#0f172a", "#f8fafc"]) {
    const swatch = document.createElement("button");
    swatch.type = "button";
    swatch.className = "swatch";
    swatch.dataset.color = color;
    swatch.style.background = color;
    swatch.setAttribute("aria-label", `${t("Color")} ${color}`);
    swatch.onclick = () => { $("buttonColor").value = color; save("buttonColor", color); };
    $("swatches").append(swatch);
  }
  $("addSite").onclick = () => {
    const text = $("newSite").value.trim().toLowerCase();
    let host = "";
    try { host = new URL(text.includes("://") ? text : "https://" + text).hostname; } catch {}
    if (!host) return;
    $("newSite").value = "";
    save("blockedSites", [...new Set([...state.blockedSites, host])]);
  };
  $("keys").replaceChildren(...(await chrome.commands.getAll()).filter((c) => c.description).map((c) => {
    const row = document.createElement("div");
    row.className = "site";
    const name = document.createElement("span");
    name.textContent = t(c.description);
    const key = document.createElement("kbd");
    key.textContent = c.shortcut || t("sin asignar");
    row.append(name, key);
    return row;
  }));
  // Refleja lo que se cambie desde la ventana de la extensión o el botón.
  chrome.storage.onChanged.addListener((changes) => {
    for (const k in changes) {
      if (!(k in DEFAULTS)) continue;
      state[k] = changes[k].newValue;
      if ($(k)) $(k)[typeof DEFAULTS[k] === "boolean" ? "checked" : "value"] = state[k];
    }
    preview();
    sites();
  });
  preview();
  sites();
}
dlReady.then(() => (translatePage(document), init()));
$("theme").onchange = () => chrome.storage.local.set({ theme: $("theme").value });
chrome.storage.local.get({ theme: "dark" }).then(({ theme }) => ($("theme").value = theme));
$("language").onchange = async () => {
  const language = $("language").value;
  await (language ? chrome.storage.local.set({ language }) : chrome.storage.local.remove("language"));
  location.reload();
};
chrome.storage.local.get("language").then(({ language }) => ($("language").value = language || ""));
