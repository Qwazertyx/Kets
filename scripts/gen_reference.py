"""Regenerate the Qiskit reference state vectors used by the `qiskit_reference` test.

    pip install qiskit
    python scripts/gen_reference.py

Writes `<name>.qasm` and `<name>.amps` (one "re im" line per amplitude) into
crates/kets/tests/reference/.
"""

import math
import random
from pathlib import Path

from qiskit import qasm2
from qiskit.quantum_info import Statevector

OUT = Path(__file__).resolve().parent.parent / "crates/kets/tests/reference"
N = 4
# name: (number of parameters, number of qubits)
GATES = {
    "id": (0, 1), "x": (0, 1), "y": (0, 1), "z": (0, 1), "h": (0, 1),
    "s": (0, 1), "sdg": (0, 1), "t": (0, 1), "tdg": (0, 1), "sx": (0, 1), "sxdg": (0, 1),
    "u1": (1, 1), "p": (1, 1), "rx": (1, 1), "ry": (1, 1), "rz": (1, 1),
    "u2": (2, 1), "u3": (3, 1), "u": (3, 1), "U": (3, 1),
    "cx": (0, 2), "CX": (0, 2), "cy": (0, 2), "cz": (0, 2), "ch": (0, 2), "csx": (0, 2), "swap": (0, 2),
    "crx": (1, 2), "cry": (1, 2), "crz": (1, 2), "cu1": (1, 2), "cp": (1, 2), "rxx": (1, 2), "rzz": (1, 2),
    "cu3": (3, 2), "cu": (4, 2), "ccx": (0, 3), "cswap": (0, 3),
}


def call(rng, name):
    n_params, n_qubits = GATES[name]
    params = ", ".join(f"{rng.uniform(-math.pi, math.pi):.15f}" for _ in range(n_params))
    qubits = ", ".join(f"q[{i}]" for i in rng.sample(range(N), n_qubits))
    return f"{name}({params}) {qubits};" if n_params else f"{name} {qubits};"


def write(name, body):
    src = f'OPENQASM 2.0;\ninclude "qelib1.inc";\nqreg q[{N}];\n' + "\n".join(body) + "\n"
    circuit = qasm2.loads(src, custom_instructions=qasm2.LEGACY_CUSTOM_INSTRUCTIONS)
    amps = Statevector.from_instruction(circuit).data
    (OUT / f"{name}.qasm").write_text(src)
    (OUT / f"{name}.amps").write_text("".join(f"{a.real:.17e} {a.imag:.17e}\n" for a in amps))


def main():
    rng = random.Random(2026)
    OUT.mkdir(parents=True, exist_ok=True)
    prep = [call(rng, g) for g in ("h", "h", "h", "h", "t", "s")]  # non-trivial input state
    for gate in GATES:
        write(f"gate_{gate}", prep + [call(rng, gate) for _ in range(3)])
    for i in range(5):
        write(f"random_{i}", [call(rng, rng.choice(list(GATES))) for _ in range(40)])
    write("custom_gate", [
        "gate mix(a, b) x, y { rx(a/2) x; cx x, y; ry(-b*2 + pi^2/4) y; }",
        "h q;",
        "mix(0.3, sin(0.7)) q[0], q[3];",
        "mix(-pi/3, ln(2)) q[2], q[1];",
    ])


if __name__ == "__main__":
    main()
