// Graba la pestaña y entrega a la aplicación un trozo cada 3 segundos.
let recorder, queue = Promise.resolve();
const APP = "http://127.0.0.1:47800";

async function start(streamId, id) {
  const source = { mandatory: { chromeMediaSource: "tab", chromeMediaSourceId: streamId } };
  const stream = await navigator.mediaDevices.getUserMedia({ audio: source, video: source });
  // Capturar una pestaña la silencia: se devuelve el sonido a los altavoces.
  const audio = new AudioContext();
  audio.createMediaStreamSource(stream).connect(audio.destination);
  recorder = new MediaRecorder(stream, { mimeType: "video/webm;codecs=vp9,opus", videoBitsPerSecond: 5_000_000 });
  const post = (path, body) => fetch(APP + path, { method: "POST", body }).then((r) => { if (!r.ok) throw new Error(r.status); });
  const finish = (error) => {
    stream.getTracks().forEach((t) => t.stop());
    audio.close();
    queue = queue.then(() => post("/record/stop", JSON.stringify({ id }))).catch(() => {})
      .then(() => chrome.runtime.sendMessage({ type: "record-ended", error }));
  };
  let failed = "";
  recorder.ondataavailable = (e) => {
    if (e.data.size) queue = queue.then(() => post("/record/chunk/" + id, e.data)).catch(() => {
      failed = "Se cortó la grabación: la aplicación dejó de responder";
      if (recorder.state === "recording") recorder.stop();
    });
  };
  recorder.onstop = () => finish(failed);
  // Si se cierra la pestaña, se guarda lo grabado.
  stream.getVideoTracks()[0].onended = () => recorder.state === "recording" && recorder.stop();
  recorder.start(3000);
}

chrome.runtime.onMessage.addListener((msg, sender, reply) => {
  if (sender.id !== chrome.runtime.id || msg.target !== "offscreen") return;
  if (msg.type === "stop") {
    if (recorder?.state === "recording") recorder.stop();
    reply({ ok: true });
    return;
  }
  start(msg.streamId, msg.id).then(() => reply({ ok: true }), (e) => reply({ ok: false, error: e.message }));
  return true;
});
