# Contributing to Kets

Thanks for helping! Bug reports, examples, docs and code are all welcome.

## Layout

| Path | Contents |
| --- | --- |
| `crates/kets` | The library: state vector (`state.rs`), circuits (`circuit.rs`), gate matrices (`gates.rs`), OpenQASM parser (`qasm.rs`) |
| `crates/kets-cli` | The `kets` command |
| `crates/kets-wasm` | WebAssembly bindings for the browser demo |
| `web/` | The demo page (plain HTML/CSS/JS, no build step besides the WASM) |
| `examples/` | OpenQASM programs; each one is checked by `crates/kets/tests/examples.rs` |
| `scripts/` | Web build, WASM smoke test, Qiskit reference generator |

## Before opening a pull request

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p kets --no-default-features
```

If you touched the web demo or the bindings, also run
`./scripts/build-web.sh && node scripts/smoke-web.mjs`.

CI runs all of this on Linux, macOS and Windows.

## Correctness against Qiskit

`crates/kets/tests/reference/` holds random circuits and the state vectors
Qiskit computes for them. When you add or change a gate, add it to `GATES` in
`scripts/gen_reference.py` and regenerate:

```sh
python -m venv .venv && .venv/bin/pip install qiskit
.venv/bin/python scripts/gen_reference.py
```

## Style

- Keep the core dependency-light: it must build for `wasm32-unknown-unknown`.
- New behaviour comes with a test.
- Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/)
  (`feat:`, `fix:`, `docs:`, …).

By contributing you agree that your work is dual licensed under MIT OR Apache-2.0.
