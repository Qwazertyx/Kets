//! WebAssembly bindings used by the browser demo in `web/`.

use kets::Circuit;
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
    fn examples_parse() {
        for (name, src) in EXAMPLES {
            assert!(Circuit::from_qasm(src).is_ok(), "{name}");
        }
    }
}
