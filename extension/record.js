// Pantalla completa o ventana de un programa: el navegador pide elegir cuál.
const $ = (id) => document.getElementById(id);
let current = 0;

$("go").onclick = async () => {
  if (current) return void (recorder.state === "recording" && recorder.stop());
  let stream;
  try {
    stream = await navigator.mediaDevices.getDisplayMedia({ video: true, audio: true });
    const r = await fetch(APP + "/record/start", { method: "POST", body: JSON.stringify({ title: t("Grabación de pantalla"), private: $("private").checked }) });
    const answer = await r.json();
    if (!r.ok) throw new Error(answer.error);
    current = answer.id;
  } catch (e) {
    stream?.getTracks().forEach((track) => track.stop());
    $("msg").textContent = e.name === "NotAllowedError" ? "" : e instanceof TypeError ? t("Abre Descárgalo para grabar") : e.message;
    return;
  }
  record(stream, current, (error) => {
    current = 0;
    $("go").textContent = t("Elegir y grabar");
    $("msg").textContent = error ? t(error) : t("Grabación guardada");
  });
  $("go").textContent = t("⏹ Detener grabación");
  $("msg").textContent = t("Grabando...");
};

// Si se cierra la ventana, lo ya enviado queda guardado.
addEventListener("pagehide", () => current && fetch(APP + "/record/stop", { method: "POST", body: JSON.stringify({ id: current }), keepalive: true }));
dlReady.then(() => translatePage(document));
