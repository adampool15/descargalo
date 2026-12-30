// Graba y entrega a la aplicación un trozo cada 3 segundos.
let recorder, queue = Promise.resolve();
const APP = "http://127.0.0.1:47800";

/** Graba un flujo ya elegido y lo entrega a la aplicación. `ended(error)` al terminar. */
function record(stream, id, ended) {
  recorder = new MediaRecorder(stream, { mimeType: "video/webm;codecs=vp9,opus", videoBitsPerSecond: 5_000_000 });
  const post = (path, body) => fetch(APP + path, { method: "POST", body }).then((r) => { if (!r.ok) throw new Error(r.status); });
  const finish = (error) => {
    stream.getTracks().forEach((t) => t.stop());
    queue = queue.then(() => post("/record/stop", JSON.stringify({ id }))).catch(() => {})
      .then(() => ended(error));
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

