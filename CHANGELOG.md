# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- State-vector simulator with multi-controlled gates, measurement, reset and
  classically controlled operations; optional multi-threading (`parallel`).
- OpenQASM 2.0 parser covering the full language of the specification, with
  `qelib1.inc` and the extra gates Qiskit emits.
- Gate matrices validated against Qiskit (`scripts/gen_reference.py`).
- `kets` command-line tool: `run` (histogram or JSON) and `state`.
- WebAssembly bindings and an in-browser demo, with a circuit diagram and a
  step-by-step mode that explains each operation.
- `Circuit::state_after` (state after the first operations of one shot),
  gate labels, and named quantum registers.
- Six example programs, each checked by the test suite.
