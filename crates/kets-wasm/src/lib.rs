//! WebAssembly bindings used by the browser demo in `web/`.

use kets::{Circuit, Op, Register};
use wasm_bindgen::prelude::*;

/// Browser memory is tight: 2^22 amplitudes = 64 MiB.
pub const MAX_WEB_QUBITS: usize = 22;

const EXAMPLES: [(&str, &str); 6] = [
    ("Bell state", include_str!("../../../examples/bell.qasm")),
    ("GHZ state", include_str!("../../../examples/ghz.qasm")),
    (
        "Grover search",
        include_str!("../../../examples/grover.qasm"),
    ),
    (
        "Teleportation",
        include_str!("../../../examples/teleport.qasm"),
    ),
    (
        "Bernstein-Vazirani",
        include_str!("../../../examples/bernstein_vazirani.qasm"),
    ),
    ("QFT round trip", include_str!("../../../examples/qft.qasm")),
];

fn parse(source: &str) -> Result<Circuit, JsError> {
    let circuit = Circuit::from_qasm(source).map_err(|e| JsError::new(&e.to_string()))?;
    if circuit.num_qubits() > MAX_WEB_QUBITS {
        return Err(JsError::new(&format!(
            "{} qubits: the browser demo is limited to {MAX_WEB_QUBITS} (use the CLI for more)",
            circuit.num_qubits()
        )));
    }
    Ok(circuit)
}

/// Runs `source` and returns `{"num_qubits": n, "counts": {"bits": count, ...}}` as JSON.
#[wasm_bindgen]
pub fn run(source: &str, shots: u32, seed: u32) -> Result<String, JsError> {
    let circuit = parse(source)?;
    if circuit.num_clbits() == 0 {
        return Err(JsError::new("no classical register to measure into"));
    }
    let counts = circuit
        .run(shots.into(), seed.into())
        .map_err(|e| JsError::new(&e.to_string()))?;
    let body: Vec<String> = counts.iter().map(|(k, v)| format!("\"{k}\":{v}")).collect();
    Ok(format!(
        "{{\"num_qubits\":{},\"counts\":{{{}}}}}",
        circuit.num_qubits(),
        body.join(",")
    ))
}

/// Final state vector as interleaved `[re0, im0, re1, im1, ...]`.
#[wasm_bindgen]
pub fn statevector(source: &str) -> Result<Vec<f64>, JsError> {
    let state = parse(source)?
        .statevector()
        .map_err(|e| JsError::new(&e.to_string()))?;
    Ok(state
        .amplitudes()
        .iter()
        .flat_map(|a| [a.re, a.im])
        .collect())
}

/// The circuit's structure as JSON, for drawing it:
/// `{"qubits": ["q[0]", ...], "ops": [op, ...]}` where `op` is one of
/// `{"t":"gate","label":"h","target":0,"controls":[]}`,
/// `{"t":"measure","qubit":0,"clbit":"c[0]"}`, `{"t":"reset","qubit":0}` or
/// `{"t":"if","cond":"c==1","ops":[op, ...]}`.
#[wasm_bindgen]
pub fn circuit_json(source: &str) -> Result<String, JsError> {
    let circuit = parse(source)?;
    let names = |regs: &[Register]| -> Vec<String> {
        regs.iter()
            .flat_map(|r| (0..r.size).map(move |i| format!("{}[{i}]", r.name)))
            .collect()
    };
    let qubits = names(circuit.qregs());
    let clbits = names(circuit.cregs());
    let ops: Vec<String> = circuit
        .ops()
        .iter()
        .map(|op| op_json(op, &circuit, &clbits))
        .collect();
    let quoted: Vec<String> = qubits.iter().map(|q| format!("\"{q}\"")).collect();
    Ok(format!(
        "{{\"qubits\":[{}],\"ops\":[{}]}}",
        quoted.join(","),
        ops.join(",")
    ))
}

// Names and labels are QASM identifiers and numbers, so they need no escaping.
fn op_json(op: &Op, circuit: &Circuit, clbits: &[String]) -> String {
    match op {
        Op::Gate {
            label,
            target,
            controls,
            ..
        } => format!(
            "{{\"t\":\"gate\",\"label\":\"{label}\",\"target\":{target},\"controls\":{controls:?}}}"
        ),
        Op::Measure { qubit, clbit } => format!(
            "{{\"t\":\"measure\",\"qubit\":{qubit},\"clbit\":\"{}\"}}",
            clbits[*clbit]
        ),
        Op::Reset(q) => format!("{{\"t\":\"reset\",\"qubit\":{q}}}"),
        Op::If {
            clbits: bits,
            value,
            ops,
        } => {
            let reg = circuit
                .cregs()
                .iter()
                .find(|r| bits.first() == Some(&r.start))
                .map_or("c", |r| r.name.as_str());
            let inner: Vec<String> = ops.iter().map(|o| op_json(o, circuit, clbits)).collect();
            format!(
                "{{\"t\":\"if\",\"cond\":\"{reg}=={value}\",\"ops\":[{}]}}",
                inner.join(",")
            )
        }
    }
}

/// State after the first `steps` operations of one shot, as interleaved
/// `[re0, im0, re1, im1, ...]`. Measurements collapse at random (`seed`).
#[wasm_bindgen]
pub fn state_after(source: &str, steps: u32, seed: u32) -> Result<Vec<f64>, JsError> {
    let (state, _) = parse(source)?
        .state_after(steps as usize, seed.into())
        .map_err(|e| JsError::new(&e.to_string()))?;
    Ok(state
        .amplitudes()
        .iter()
        .flat_map(|a| [a.re, a.im])
        .collect())
}

/// Classical bits after the first `steps` operations of the same shot as
/// [`state_after`], formatted like a counts key.
#[wasm_bindgen]
pub fn bits_after(source: &str, steps: u32, seed: u32) -> Result<String, JsError> {
    let circuit = parse(source)?;
    let (_, bits) = circuit
        .state_after(steps as usize, seed.into())
        .map_err(|e| JsError::new(&e.to_string()))?;
    Ok(circuit.format_bits(&bits))
}

#[wasm_bindgen]
pub fn example_names() -> Vec<String> {
    EXAMPLES.iter().map(|(n, _)| n.to_string()).collect()
}

#[wasm_bindgen]
pub fn example_source(name: &str) -> Option<String> {
    EXAMPLES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, s)| s.to_string())
}

#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circuit_json_describes_ops() {
        let json = circuit_json(
            "include \"qelib1.inc\"; qreg q[2]; creg c[1]; h q[0]; cx q[0], q[1]; measure q[1] -> c[0]; if (c==1) reset q[0];",
        )
        .unwrap();
        assert_eq!(
            json,
            r#"{"qubits":["q[0]","q[1]"],"ops":[{"t":"gate","label":"h","target":0,"controls":[]},{"t":"gate","label":"x","target":1,"controls":[0]},{"t":"measure","qubit":1,"clbit":"c[0]"},{"t":"if","cond":"c==1","ops":[{"t":"reset","qubit":0}]}]}"#
        );
    }

    #[test]
    fn examples_parse() {
        for (name, src) in EXAMPLES {
            assert!(Circuit::from_qasm(src).is_ok(), "{name}");
        }
    }
}
