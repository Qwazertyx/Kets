import init, { run, statevector, example_names, example_source, version } from "./pkg/kets_wasm.js";

const $ = (id) => document.getElementById(id);
const MAX_ROWS = 32;

await init();
$("version").textContent = "v" + version();

for (const name of example_names()) {
  $("example").add(new Option(name, name));
}
const wanted = new URLSearchParams(location.search).get("example");
if (example_source(wanted ?? "") !== undefined) $("example").value = wanted;
const load = () => { $("source").value = example_source($("example").value); execute(); };
$("example").addEventListener("change", load);
$("run").addEventListener("click", execute);
$("source").addEventListener("keydown", (e) => {
  if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); execute(); }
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
    renderState(statevector(source));
  } catch (e) {
    $("state").replaceChildren(hint(String(e.message ?? e)));
  }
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

function renderState(flat) {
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
  $("state").replaceChildren(...out);
}
