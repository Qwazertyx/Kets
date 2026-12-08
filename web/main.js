import init, {
  run, statevector, circuit_json, state_after, bits_after, example_names, example_source, version,
} from "./pkg/kets_wasm.js";
import { drawCircuit, describe } from "./circuit.js";

const $ = (id) => document.getElementById(id);
const MAX_ROWS = 32;

await init();
$("version").textContent = "v" + version();

for (const name of example_names()) {
  $("example").add(new Option(name, name));
}
const wanted = new URLSearchParams(location.search).get("example");
if (example_source(wanted ?? "") !== undefined) $("example").value = wanted;
const load = () => { $("source").value = example_source($("example").value); step = 0; execute(); };
$("example").addEventListener("change", load);
$("run").addEventListener("click", execute);
$("source").addEventListener("keydown", (e) => {
  if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); execute(); }
});

// Step-by-step view: `step` operations of one random shot have been applied.
let step = 0;
let circuit = null;
let stepSource = "";
let stepSeed = 0;
const setStep = (k) => { step = Math.max(0, Math.min(k, circuit?.ops.length ?? 0)); renderStep(); };
$("prev").addEventListener("click", () => setStep(step - 1));
$("next").addEventListener("click", () => setStep(step + 1));
$("step").addEventListener("input", (e) => setStep(Number(e.target.value)));
document.addEventListener("keydown", (e) => {
  if (e.target.closest("textarea, input, select") || !circuit) return;
  if (e.key === "ArrowLeft") setStep(step - 1);
  if (e.key === "ArrowRight") setStep(step + 1);
});

load();

function execute() {
  const source = $("source").value;
  const shots = Math.max(1, Math.min(1_000_000, Number($("shots").value) || 1024));
  const seed = $("seed").value === "" ? (Math.random() * 2 ** 32) >>> 0 : Number($("seed").value) >>> 0;
  $("error").hidden = true;
  try {
    const t0 = performance.now();
    const { num_qubits, counts } = JSON.parse(run(source, shots, seed));
    const ms = (performance.now() - t0).toFixed(1);
    $("meta").textContent = `${num_qubits} qubits · ${shots} shots · seed ${seed} · ${ms} ms`;
    renderCounts(counts, shots);
  } catch (e) {
    showError(e);
    $("counts").replaceChildren();
  }
  try {
    renderState(statevector(source), $("state"));
  } catch (e) {
    $("state").replaceChildren(hint(String(e.message ?? e)));
  }
  try {
    circuit = JSON.parse(circuit_json(source));
    stepSource = source;
    stepSeed = seed;
    setStep(step);
  } catch {
    circuit = null;
    $("diagram").replaceChildren(hint("Fix the program to see its circuit."));
    $("stepper").hidden = true;
  }
}

function renderStep() {
  const n = circuit.ops.length;
  $("stepper").hidden = false;
  drawCircuit($("diagram"), circuit, step, setStep);
  $("step").max = n;
  $("step").value = step;
  $("step-label").textContent = `Step ${step} of ${n}`;
  $("prev").disabled = step === 0;
  $("next").disabled = step === n;
  const { title, text } = step === 0
    ? { title: "Start", text: "Every qubit begins in |0⟩. Press → or click a gate to apply the circuit one operation at a time." }
    : describe(circuit.ops[step - 1], circuit.qubits);
  $("step-title").textContent = title;
  $("step-text").textContent = text;
  renderState(state_after(stepSource, step, stepSeed), $("step-state"));
  const bits = bits_after(stepSource, step, stepSeed);
  $("step-bits").textContent = bits ? `Classical bits: ${bits}` : "";
}

function showError(e) {
  $("error").textContent = String(e.message ?? e);
  $("error").hidden = false;
}

function hint(text) {
  const p = document.createElement("p");
  p.className = "hint";
  p.textContent = text;
  return p;
}

function bar(label, fraction, value, phase) {
  const row = document.createElement("div");
  row.className = "row";
  const name = document.createElement("code");
  name.textContent = label;
  const track = document.createElement("div");
  track.className = "track";
  const fill = document.createElement("div");
  fill.className = "fill";
  fill.style.width = `${(fraction * 100).toFixed(2)}%`;
  if (phase !== undefined) {
    // Hue encodes the phase: blue = 0, going round the colour wheel to 2π.
    fill.style.background = `hsl(${(225 + (phase * 180) / Math.PI + 360) % 360}deg 75% 65%)`;
  }
  track.append(fill);
  const num = document.createElement("span");
  num.textContent = value;
  row.append(name, track, num);
  return row;
}

function renderCounts(counts, shots) {
  let rows = Object.entries(counts);
  const truncated = rows.length > MAX_ROWS;
  rows = truncated
    ? rows.sort((a, b) => b[1] - a[1]).slice(0, MAX_ROWS)
    : rows.sort((a, b) => a[0].localeCompare(b[0]));
  const out = rows.map(([bits, n]) => bar(bits, n / shots, `${n} · ${((100 * n) / shots).toFixed(1)}%`));
  if (truncated) out.push(hint(`Showing the ${MAX_ROWS} most frequent of ${Object.keys(counts).length} outcomes.`));
  $("counts").replaceChildren(...out);
}

function renderState(flat, target) {
  const n = Math.log2(flat.length / 2);
  const amps = [];
  for (let i = 0; i < flat.length / 2; i++) {
    const re = flat[2 * i], im = flat[2 * i + 1];
    const p = re * re + im * im;
    if (p > 1e-10) amps.push({ i, re, im, p });
  }
  const shown = amps.sort((a, b) => b.p - a.p).slice(0, MAX_ROWS).sort((a, b) => a.i - b.i);
  const fmt = (x) => (x >= 0 ? "+" : "−") + Math.abs(x).toFixed(3);
  const out = shown.map(({ i, re, im, p }) =>
    bar(`|${i.toString(2).padStart(n, "0")}⟩`, p, `${fmt(re)} ${fmt(im)}i`, Math.atan2(im, re)),
  );
  if (amps.length > MAX_ROWS) out.push(hint(`Showing the ${MAX_ROWS} largest of ${amps.length} non-zero amplitudes.`));
  target.replaceChildren(...out);
}
