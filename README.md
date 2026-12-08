<div align="center">

# |ψ⟩ Kets

**Run quantum circuits on your own machine.**

A fast, dependency-light quantum circuit emulator written in Rust.<br>
It reads [OpenQASM 2.0](https://arxiv.org/abs/1707.03429), the format Qiskit and IBM Quantum export,<br>
and runs from the command line, as a Rust library, or in your browser.

[![CI](https://github.com/Qwazertyx/Kets/actions/workflows/ci.yml/badge.svg)](https://github.com/Qwazertyx/Kets/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange.svg)](https://www.rust-lang.org)
[![Live demo](https://img.shields.io/badge/demo-vicokets.vercel.app-7aa2ff.svg)](https://vicokets.vercel.app)

**[▶ Try the live demo](https://vicokets.vercel.app)** ·
[Quick start](#quick-start) ·
[Examples](#examples) ·
[How it works](#how-it-works) ·
[Contributing](CONTRIBUTING.md)

<img src="docs/screenshot.png" alt="The Kets web demo: an OpenQASM editor, measurement histogram, circuit diagram and step-by-step state view" width="900">

</div>

> **What's a ket?** In quantum mechanics, a state is written |ψ⟩, a "ket".
> Kets lets you build and watch those states without a quantum computer
> or a Python install.

## Why Kets?

- **🎯 Correct.** Every gate is checked amplitude by amplitude, global phase
  included, against Qiskit's reference simulator.
- **📜 Complete OpenQASM 2.0.** Registers, broadcasting, custom `gate`
  definitions, parameter expressions, `measure`, `reset`, `barrier`, `if`,
  `qelib1.inc`, plus the extra gates Qiskit emits (`sx`, `p`, `rzz`, `cp`, …).
- **🔀 Mid-circuit measurement.** Classically controlled operations work, as
  in the [teleportation example](examples/teleport.qasm).
- **🎓 Beginner-friendly.** The browser demo draws the circuit and lets you
  step through it gate by gate, with the state and a plain-English
  explanation after each operation.
- **🔁 Reproducible.** Every run takes a seed.
- **🪶 Light.** The core depends only on `num-complex`, plus optional `rayon`
  for multi-threading. The WebAssembly build is about 200 KB.

## Quick start

### In the browser

Open **[vicokets.vercel.app](https://vicokets.vercel.app)**, pick an example
and press **Run**. Then use ← → to walk through the circuit. Everything runs
locally in WebAssembly.

### On the command line

```sh
cargo install --git https://github.com/Qwazertyx/Kets kets-cli
```

```console
$ kets run examples/grover.qasm --seed 1
101       962   93.95%  ██████████████████████████████████████
011        12    1.17%
100        12    1.17%
...

1024 shots, seed 1

$ kets state examples/bell.qasm
|00⟩  +0.707107 +0.000000i   p = 0.500000
|11⟩  +0.707107 +0.000000i   p = 0.500000
```

| Command | What it does |
| --- | --- |
| `kets run FILE [--shots N] [--seed S] [--json]` | Run the program and print the measurement histogram |
| `kets state FILE [--json]` | Print the final state vector (measurements are ignored) |

`FILE` can be `-` to read standard input. Errors point to the line:

```console
$ echo 'qreg q[1]; h q[0];' | kets run -
error: <stdin>: line 1: unknown gate `h` (did you forget `include "qelib1.inc";`?)
```

### As a Rust library

```toml
[dependencies]
kets = { git = "https://github.com/Qwazertyx/Kets" }
```

```rust
use kets::Circuit;

// From OpenQASM...
let bell = Circuit::from_qasm(r#"
    OPENQASM 2.0;
    include "qelib1.inc";
    qreg q[2]; creg c[2];
    h q[0]; cx q[0], q[1];
    measure q -> c;
"#)?;
println!("{:?}", bell.run(1000, 42)?); // {"00": 525, "11": 475}

// ...or built in code.
let mut c = Circuit::new(2, 2);
c.h(0).cx(0, 1).measure(0, 0).measure(1, 1);
let amplitudes = c.statevector()?;
```

For a single-threaded build, for example for WebAssembly, turn off the
default `parallel` feature with `default-features = false`.

## Examples

| Program | What it shows | Try it |
| --- | --- | --- |
| [`bell.qasm`](examples/bell.qasm) | Entanglement: two qubits that always agree | [▶](https://vicokets.vercel.app/?example=Bell%20state) |
| [`ghz.qasm`](examples/ghz.qasm) | A 5-qubit GHZ state | [▶](https://vicokets.vercel.app/?example=GHZ%20state) |
| [`grover.qasm`](examples/grover.qasm) | Grover search: 1/8 → 94.5% in two iterations | [▶](https://vicokets.vercel.app/?example=Grover%20search) |
| [`teleport.qasm`](examples/teleport.qasm) | Teleportation with mid-circuit measurement and `if` | [▶](https://vicokets.vercel.app/?example=Teleportation) |
| [`bernstein_vazirani.qasm`](examples/bernstein_vazirani.qasm) | A hidden 4-bit string found in one query | [▶](https://vicokets.vercel.app/?example=Bernstein-Vazirani) |
| [`qft.qasm`](examples/qft.qasm) | The quantum Fourier transform and its inverse | [▶](https://vicokets.vercel.app/?example=QFT%20round%20trip) |

The test suite runs every example and checks its documented result.

## How it works

```mermaid
flowchart LR
    Q["OpenQASM 2.0 source"] --> P["Parser<br/>qasm.rs"]
    P --> C["Circuit<br/>gates, measure, reset, if"]
    C --> S["State-vector simulator<br/>state.rs"]
    S --> R["Counts and amplitudes"]
    C -.-> CLI["kets CLI"]
    C -.-> W["WebAssembly → browser demo"]
```

- **Parser.** It expands custom gates and register broadcasts into a flat list
  of operations. Each operation is a 2×2 matrix with optional controls, a
  measurement, a reset, or a classically controlled block.
- **Simulator.** It stores the 2ⁿ complex amplitudes and applies each gate in
  a single pass over amplitude pairs, multi-threaded on large states.
- **Sampling.** When every measurement sits at the end, the state is computed
  once and sampled for all shots. Otherwise each shot is simulated in full, so
  mid-circuit measurements and `if` behave correctly.

### Conventions

Kets follows Qiskit, so you can compare results directly with IBM Quantum:

- Qubit 0 is the **least significant** bit: amplitude `i` belongs to the
  basis state whose binary form is `i`.
- Result strings print the **highest classical bit first**. Registers are
  separated by a space, with the last declared register first (`out m1 m0`).
- Gate matrices, including global phases (`rz`, `crz`, `cu`, …), match
  Qiskit's standard gates.

### How it is tested

| Check | What it guarantees |
| --- | --- |
| [Qiskit reference](crates/kets/tests/qiskit_reference.rs) | 42 random circuits covering every gate give exactly Qiskit's state vectors |
| [Examples](crates/kets/tests/examples.rs) | Every example program gives its documented result |
| [Hostile input](crates/kets/tests/hostile_input.rs) | Malformed programs return a clean error, never a crash, plus a random-program fuzz test |
| [WebAssembly smoke test](scripts/smoke-web.mjs) | The browser build runs every example |

CI runs all of these on Linux, macOS and Windows, along with `rustfmt`,
`clippy` and the minimum supported Rust version (1.85).

## Project layout

```text
crates/
  kets/        the library: parser, circuits, simulator
  kets-cli/    the `kets` command
  kets-wasm/   WebAssembly bindings for the demo
web/           the browser demo (plain HTML, CSS and JS)
examples/      OpenQASM programs used by the docs and tests
scripts/       web build, smoke test, Qiskit reference generator
```

## Limits

- A state vector of *n* qubits takes 16 × 2ⁿ bytes. The hard limit is 30
  qubits (16 GiB); the browser demo stops at 22.
- A program may expand to at most 1,000,000 operations and 65,536 classical bits.
- There are no noise models yet: results are those of a perfect quantum computer.
- `opaque` gates and OpenQASM 3 are not supported.

## Building the web demo

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130   # the version in Cargo.lock
./scripts/build-web.sh
python3 -m http.server -d web 8000                 # open http://localhost:8000
```

Once built, `web/` is a static site that any static host can serve. The
public demo runs on Vercel and is published with
`vercel deploy --cwd web --prod`. Git-triggered Vercel deployments are
turned off in [`vercel.json`](vercel.json), because Vercel's build image
cannot compile the WebAssembly package.

## Roadmap

- [ ] Noise models (depolarising, T1/T2, readout errors) from IBM backend calibrations
- [ ] Running the same program on IBM Quantum hardware
- [ ] Gate fusion for faster large circuits
- [ ] Grouping custom gates into named blocks in the circuit diagram
- [ ] An OpenQASM 3 subset

## Contributing

Bug reports, examples, docs and code are all welcome. See
[CONTRIBUTING.md](CONTRIBUTING.md) for the layout, the checks to run before a
pull request, and how to regenerate the Qiskit references.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT), at your option. Unless you explicitly state
otherwise, any contribution intentionally submitted for inclusion in Kets
shall be dual licensed as above, without any additional terms or conditions.
