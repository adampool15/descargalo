// La firma de la página del teléfono debe coincidir con la estándar.
import { readFileSync } from "node:fs";
import { createHmac } from "node:crypto";
import assert from "node:assert";

const page = readFileSync(new URL("../src/remote.html", import.meta.url), "utf8");
const code = page.slice(page.indexOf("function sha256"), page.indexOf("// fin de la firma"));
const hmac = new Function(code + "; return hmac;")();
for (const length of [0, 1, 55, 56, 63, 64, 65, 500]) {
  for (const key of ["a", "k".repeat(64), "larga".repeat(30)]) {
    const text = "ñ".repeat(length);
    assert.equal(hmac(key, text), createHmac("sha256", key).update(text).digest("hex"), `${length} ${key.length}`);
  }
}
console.log("firma: ok");
