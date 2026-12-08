// Smoke test for the built WebAssembly package: node scripts/smoke-web.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const pkg = new URL("../web/pkg/", import.meta.url);
const kets = await import(new URL("kets_wasm.js", pkg));
await kets.default({ module_or_path: readFileSync(new URL("kets_wasm_bg.wasm", pkg)) });

for (const name of kets.example_names()) {
  const { counts } = JSON.parse(kets.run(kets.example_source(name), 100, 1));
  assert.equal(Object.values(counts).reduce((a, b) => a + b), 100, name);
}

const bell = Array.from(kets.statevector(kets.example_source("Bell state")));
assert.deepEqual(bell.map((x) => Math.round(x * 1e6) / 1e6), [0.707107, 0, 0, 0, 0, 0, 0.707107, 0]);

const bellSrc = kets.example_source("Bell state");
const circuit = JSON.parse(kets.circuit_json(bellSrc));
assert.deepEqual(circuit.qubits, ["q[0]", "q[1]"]);
assert.deepEqual(circuit.ops.map((o) => o.label ?? o.t), ["h", "x", "measure", "measure"]);
assert.equal(kets.state_after(bellSrc, 0, 1)[0], 1);
assert.match(kets.bits_after(bellSrc, 4, 1), /^(00|11)$/);

assert.throws(() => kets.run("qreg q[1]; h q[0];", 1, 1), /line 1: unknown gate `h`/);
assert.throws(() => kets.run("qreg q[23]; creg c[1];", 1, 1), /limited to 22/);

console.log(`kets-wasm ${kets.version()}: smoke test passed`);
