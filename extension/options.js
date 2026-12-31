const DEFAULTS = {
  button: true, buttonPosition: "tl", buttonSize: "normal", buttonStyle: "solid", buttonColor: "#2563eb", buttonAlways: false, buttonClick: "menu",
  imageButton: true, storyButton: true, trimStyle: "both", cookies: true, youtubeCookies: false, capture: false, languages: "es,en", blockedSites: [],
};
const $ = (id) => document.getElementById(id);
let state;

function preview() {
  const demo = $("demo");
  demo.hidden = !state.button;
  demo.className = `${state.buttonStyle} ${state.buttonSize}`;
  demo.style.setProperty("--accent", state.buttonColor);
  demo.textContent = state.buttonStyle === "icon" || state.buttonSize === "mini" ? "⤓" : state.buttonClick === "menu" ? "Descargar ▾" : t("Descargar");
  const [v, h] = state.buttonPosition;
  Object.assign(demo.style, { top: "auto", bottom: "auto", left: "auto", right: "auto", transform: "" });
  if (h === "l") demo.style.left = "10px";
  else if (h === "r") demo.style.right = "10px";
  else { demo.style.left = "50%"; demo.style.transform = "translateX(-50%)"; }
  if (v === "b") demo.style.bottom = "40px";
  else demo.style.top = "10px";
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
