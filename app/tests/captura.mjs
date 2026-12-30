// Los tramos de la captura completa cubren toda la página, sin huecos.
import { createRequire } from "node:module";
import assert from "node:assert";

const { slicePlan, fileName } = createRequire(import.meta.url)("../../extension/capture.js");
assert.deepEqual(slicePlan(500, 800), [0]);
assert.deepEqual(slicePlan(2000, 800), [0, 800, 1200]);
assert.equal(slicePlan(100000, 800).length, 25);
assert.equal(fileName('a/b: "c"', "png"), "Descargalo/a_b_ _c_.png");
console.log("captura: ok");
