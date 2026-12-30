// Barra de dos extremos para recortar. Comparte el valor con las casillas de tiempo.
function dlClock(seconds) {
  const s = Math.max(0, Math.round(seconds));
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60);
  return `${h ? h + ":" + String(m).padStart(2, "0") : m}:${String(s % 60).padStart(2, "0")}`;
}

/** `change(start, end)` recibe texto; vacío significa "desde el principio" o "hasta el final". */
function dlTrimBar(duration, change) {
  const box = document.createElement("div");
  const text = document.createElement("small");
  const [from, to] = [0, duration].map((value, i) => {
    const r = document.createElement("input");
    r.type = "range";
    r.min = 0;
    r.max = Math.floor(duration);
    r.step = 1;
    r.value = Math.floor(value);
    r.style.width = "100%";
    r.setAttribute("aria-label", t(i ? "Recortar hasta" : "Recortar desde"));
    return r;
  });
  const update = (moved) => {
    if (+from.value >= +to.value) moved === from ? (from.value = to.value - 1) : (to.value = +from.value + 1);
    const a = +from.value, b = +to.value;
    text.textContent = `${dlClock(a)} → ${dlClock(b)} (${dlClock(b - a)})`;
    if (moved) change(a ? dlClock(a) : "", b < +to.max ? dlClock(b) : "");
  };
  from.oninput = () => update(from);
  to.oninput = () => update(to);
  box.append(from, to, text);
  update();
  return box;
}
