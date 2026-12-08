// Circuit diagram (SVG) and plain-English descriptions of each step.

const ROW = 64;       // vertical distance between qubit wires
const PAD_LEFT = 64;  // room for wire labels
const PAD_TOP = 20;   // room for `if` tags
const PAD_BOTTOM = 16; // room for the bit name under a measurement
const MAX_DRAWN_OPS = 400;

const SVG_NS = "http://www.w3.org/2000/svg";

function el(name, attrs = {}, text) {
  const node = document.createElementNS(SVG_NS, name);
  for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
  if (text !== undefined) node.textContent = text;
  return node;
}

/** `rx(π/2)` -> `Rx(π/2)`, `sdg` -> `S†`, `sx` -> `√X`, `h` -> `H`. */
export function prettyLabel(label) {
  const [name, args = ""] = label.split(/(?=\()/);
  const dagger = name.endsWith("dg") ? "†" : "";
  const base = dagger ? name.slice(0, -2) : name;
  const pretty = base === "sx" ? "√X" : base[0].toUpperCase() + base.slice(1);
  return pretty + dagger + args;
}

/** Flattens an op into drawable items: `{ op, step, cond }`. */
function items(ops) {
  return ops.flatMap((op, step) =>
    op.t === "if" ? op.ops.map((inner) => ({ op: inner, step, cond: op.cond })) : [{ op, step }],
  );
}

function wiresOf(op) {
  return op.t === "gate" ? [op.target, ...op.controls] : [op.qubit];
}

function widthOf({ op, cond }) {
  const box = op.t === "gate" && !(op.label === "x" && op.controls.length)
    ? Math.max(40, prettyLabel(op.label).length * 8 + 16)
    : 40;
  return Math.max(box, cond ? (cond.length + 3) * 7 : 0);
}

/**
 * Draws `circuit` (from `circuit_json`) into `container`. Ops before `step` are
 * done, op `step - 1` is the current one. `onPick(step)` is called on click.
 */
export function drawCircuit(container, circuit, step, onPick) {
  const { qubits, ops } = circuit;
  const list = items(ops);
  if (list.length > MAX_DRAWN_OPS) {
    container.replaceChildren(note(`This circuit has ${list.length} operations: too many to draw. Stepping still works.`));
    return;
  }

  // Greedy layout: each item goes in the first column after the last item
  // touching any wire between its lowest and highest qubit.
  const free = new Array(qubits.length).fill(0);
  const columns = [];
  for (const item of list) {
    const ws = wiresOf(item.op);
    const lo = Math.min(...ws), hi = Math.max(...ws);
    let col = 0;
    for (let w = lo; w <= hi; w++) col = Math.max(col, free[w]);
    for (let w = lo; w <= hi; w++) free[w] = col + 1;
    item.col = col;
    columns[col] = Math.max(columns[col] ?? 0, widthOf(item));
  }
  const xs = [];
  let x = PAD_LEFT + 16;
  for (const w of columns) { xs.push(x + w / 2); x += w + 16; }
  const width = x + 16;
  const height = PAD_TOP + qubits.length * ROW + PAD_BOTTOM;
  const y = (q) => PAD_TOP + q * ROW + ROW / 2;

  const svg = el("svg", { width, height, viewBox: `0 0 ${width} ${height}`, role: "img", "aria-label": "Circuit diagram" });
  qubits.forEach((name, q) => {
    svg.append(el("line", { x1: PAD_LEFT, x2: width - 8, y1: y(q), y2: y(q), class: "wire" }));
    svg.append(el("text", { x: PAD_LEFT - 10, y: y(q) + 4, class: "wire-label", "text-anchor": "end" }, name));
  });

  for (const item of list) {
    const { op, col } = item;
    const cx = xs[col];
    const state = item.step < step - 1 ? "done" : item.step === step - 1 ? "current" : "todo";
    const g = el("g", { class: `op ${state}`, tabindex: -1 });
    g.addEventListener("click", () => onPick(item.step + 1));
    g.append(el("title", {}, describe(op, qubits).title));
    const ws = wiresOf(op);
    if (ws.length > 1) {
      g.append(el("line", { x1: cx, x2: cx, y1: y(Math.min(...ws)), y2: y(Math.max(...ws)), class: "link" }));
    }
    if (op.t === "gate") {
      for (const c of op.controls) g.append(el("circle", { cx, cy: y(c), r: 5, class: "dot" }));
      if (op.label === "x" && op.controls.length) {
        const ty = y(op.target);
        g.append(el("circle", { cx, cy: ty, r: 11, class: "box" }));
        g.append(el("path", { d: `M${cx - 11} ${ty}h22M${cx} ${ty - 11}v22`, class: "plus" }));
      } else {
        box(g, cx, y(op.target), widthOf({ op }), prettyLabel(op.label));
      }
    } else if (op.t === "reset") {
      box(g, cx, y(op.qubit), 40, "|0⟩");
    } else {
      // Measurement: a meter dial, with the destination bit underneath.
      const my = y(op.qubit);
      g.append(el("rect", { x: cx - 18, y: my - 16, width: 36, height: 32, rx: 5, class: "box" }));
      g.append(el("path", { d: `M${cx - 11} ${my + 6}a11 11 0 0 1 22 0M${cx} ${my + 6}l7 -11`, class: "meter" }));
      g.append(el("text", { x: cx, y: my + 28, class: "small", "text-anchor": "middle" }, op.clbit));
    }
    if (item.cond) {
      const top = y(Math.min(...ws)) - 22;
      g.append(el("text", { x: cx, y: top, class: "small", "text-anchor": "middle" }, `if ${item.cond}`));
    }
    svg.append(g);
  }
  container.replaceChildren(svg);
}

function box(g, cx, cy, w, text) {
  g.append(el("rect", { x: cx - w / 2, y: cy - 16, width: w, height: 32, rx: 5, class: "box" }));
  g.append(el("text", { x: cx, y: cy + 5, "text-anchor": "middle", class: "gate-label" }, text));
}

function note(text) {
  const p = document.createElement("p");
  p.className = "hint";
  p.textContent = text;
  return p;
}

const GLOSSARY = {
  h: "Hadamard: turns |0⟩ into an equal superposition of |0⟩ and |1⟩, and back.",
  x: "NOT: flips |0⟩ and |1⟩.",
  y: "Pauli-Y: flips |0⟩ and |1⟩ and adds a phase.",
  z: "Pauli-Z: flips the sign (phase) of |1⟩; |0⟩ is unchanged.",
  s: "S: rotates the phase of |1⟩ by a quarter turn (π/2).",
  "s†": "S†: undoes S, rotating the phase of |1⟩ by −π/2.",
  t: "T: rotates the phase of |1⟩ by an eighth of a turn (π/4).",
  "t†": "T†: undoes T, rotating the phase of |1⟩ by −π/4.",
  "√x": "√X: half of a NOT; two in a row make a NOT.",
  "√x†": "√X†: undoes √X.",
  rx: "Rotation around the X axis of the Bloch sphere by the given angle.",
  ry: "Rotation around the Y axis: moves amplitude between |0⟩ and |1⟩ without complex phases.",
  rz: "Rotation around the Z axis: changes the relative phase of |0⟩ and |1⟩.",
  p: "Phase: multiplies |1⟩ by e^{iλ}; |0⟩ is unchanged.",
  u1: "Phase: multiplies |1⟩ by e^{iλ}; |0⟩ is unchanged.",
  id: "Identity: does nothing (a pause).",
};

/** `{ title, text }`: a one-line name and a beginner-friendly explanation. */
export function describe(op, qubits) {
  if (op.t === "measure") {
    return {
      title: `Measure ${qubits[op.qubit]} → ${op.clbit}`,
      text: `Reads ${qubits[op.qubit]} as 0 or 1, at random with the probabilities shown, and stores it in ${op.clbit}. The state collapses to agree with the result.`,
    };
  }
  if (op.t === "reset") {
    return { title: `Reset ${qubits[op.qubit]}`, text: `Forces ${qubits[op.qubit]} back to |0⟩, whatever its state.` };
  }
  if (op.t === "if") {
    const inner = op.ops.map((o) => describe(o, qubits).title).join(", ");
    return { title: `If ${op.cond}: ${inner}`, text: `Runs “${inner}” only if register ${op.cond.replace("==", " equals ")}: the circuit reacts to an earlier measurement.` };
  }
  const name = prettyLabel(op.label);
  const target = qubits[op.target];
  const key = name.split("(")[0].toLowerCase();
  const meaning = GLOSSARY[key] ?? `${name}: a single-qubit gate.`;
  if (!op.controls.length) return { title: `${name} on ${target}`, text: meaning };
  const ctrl = op.controls.map((c) => qubits[c]).join(" and ");
  const what = key === "x" ? "flips" : `applies ${name} to`;
  return {
    title: `Controlled ${key === "x" ? "NOT" : name}: ${ctrl} → ${target}`,
    text: `${what[0].toUpperCase() + what.slice(1)} ${target} only when ${ctrl} ${op.controls.length > 1 ? "are" : "is"} |1⟩. This is how qubits become entangled. (${meaning})`,
  };
}
