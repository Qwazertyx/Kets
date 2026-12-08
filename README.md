# Kets

[![CI](https://github.com/Qwazertyx/Kets/actions/workflows/ci.yml/badge.svg)](https://github.com/Qwazertyx/Kets/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

**Kets runs quantum circuits on your own machine.** It is a small, fast
state-vector emulator written in Rust that reads
[OpenQASM 2.0](https://arxiv.org/abs/1707.03429), the format Qiskit and IBM
Quantum export. Use it from the command line, as a Rust library, or in the
browser through WebAssembly.

**[▶ Try it in your browser](https://vicokets.vercel.app)**: nothing to install, and nothing leaves your machine.

![The Kets web demo running Grover search](docs/screenshot.png)

- **Correct**: every gate is checked amplitude by amplitude (global phase
  included) against Qiskit's reference simulator.
- **Complete OpenQASM 2.0**: registers, broadcasting, custom `gate`
  definitions, parameter expressions, `measure`, `reset`, `barrier`, `if`,
  `qelib1.inc`, plus the extra gates Qiskit emits (`sx`, `p`, `rzz`, `cp`, …).
- **Mid-circuit measurement**: classically controlled operations work
  (see the [teleportation example](examples/teleport.qasm)).
- **Beginner-friendly demo**: the browser shows the circuit diagram and lets
  you step through it gate by gate, with the state and a plain-English
  explanation after each operation.
- **Reproducible**: every run takes a seed.
- **Light**: the core depends only on `num-complex` (plus optional `rayon` for
  multi-threading); the WebAssembly build is about 150 KB.

## Command line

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

`FILE` can be `-` to read standard input. Errors give the line number:

```console
$ echo 'qreg q[1]; h q[0];' | kets run -
error: <stdin>: line 1: unknown gate `h` (did you forget `include "qelib1.inc";`?)
```

## Rust library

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

Turn off the default `parallel` feature (`default-features = false`) for a
single-threaded build, for example for WebAssembly.

## Examples

| File | Shows |
| --- | --- |
| [`bell.qasm`](examples/bell.qasm) | Entanglement: two qubits that always agree |
| [`ghz.qasm`](examples/ghz.qasm) | 5-qubit GHZ state |
| [`grover.qasm`](examples/grover.qasm) | Grover search: 1/8 → 94.5% in two iterations |
| [`teleport.qasm`](examples/teleport.qasm) | Teleportation with mid-circuit measurement and `if` |
| [`bernstein_vazirani.qasm`](examples/bernstein_vazirani.qasm) | A hidden 4-bit string found in one query |
| [`qft.qasm`](examples/qft.qasm) | Quantum Fourier transform and its inverse |

Each example is run by the test suite to check its documented result.

## Conventions

Kets follows Qiskit, so results can be compared directly with IBM Quantum:

- Qubit 0 is the **least significant** bit: amplitude `i` belongs to the
  basis state whose binary form is `i`.
- Result strings print the **highest classical bit first**, with registers
  separated by a space, last declared register first (`out m1 m0`).
- Gate matrices, including global phases (`rz`, `crz`, `cu`, …), match
  Qiskit's standard gates.

## Limits

- A state vector of *n* qubits takes 16 × 2ⁿ bytes: 30 qubits (16 GiB) is the
  hard limit, and the browser demo stops at 22 qubits.
- A program may expand to at most 1,000,000 operations and 65,536 classical bits.
- No noise models yet: results are those of a perfect quantum computer.
- `opaque` gates and OpenQASM 3 are not supported.

## Web demo

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130   # the version in Cargo.lock
./scripts/build-web.sh
python3 -m http.server -d web 8000                 # open http://localhost:8000
```

`web/` is a static site once built: deploy that directory to any static
host. The public demo runs on Vercel and is published with
`vercel deploy --cwd web --prod` after `./scripts/build-web.sh`.

## Roadmap

- Noise models (depolarising, T1/T2, readout errors), from IBM backend calibrations
- Running the same program on IBM Quantum hardware
- Gate fusion for faster large circuits
- OpenQASM 3 subset

Ideas and pull requests are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT), at your option. Unless you explicitly state
otherwise, any contribution intentionally submitted for inclusion in Kets
shall be dual licensed as above, without any additional terms or conditions.
