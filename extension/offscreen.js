// Graba la pestaña sin que haga falta tener nada abierto.
async function start(streamId, id) {
  const source = { mandatory: { chromeMediaSource: "tab", chromeMediaSourceId: streamId } };
  const stream = await navigator.mediaDevices.getUserMedia({ audio: source, video: source });
  // Capturar una pestaña la silencia: se devuelve el sonido a los altavoces.
  const audio = new AudioContext();
  audio.createMediaStreamSource(stream).connect(audio.destination);
  record(stream, id, (error) => {
    audio.close();
    chrome.runtime.sendMessage({ type: "record-ended", error });
  });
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
