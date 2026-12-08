//! Compares Kets state vectors with Qiskit's, amplitude by amplitude
//! (global phase included). Regenerate with `scripts/gen_reference.py`.

use kets::Circuit;
use std::fs;
use std::path::Path;

#[test]
fn matches_qiskit_statevectors() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/reference");
    let mut checked = 0;
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "qasm") {
            continue;
        }
        let src = fs::read_to_string(&path).unwrap();
        let expected: Vec<(f64, f64)> = fs::read_to_string(path.with_extension("amps"))
            .unwrap()
            .lines()
            .map(|l| {
                let (re, im) = l.split_once(' ').unwrap();
                (re.parse().unwrap(), im.parse().unwrap())
            })
            .collect();
        let state = Circuit::from_qasm(&src)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
            .statevector()
            .unwrap();
        assert_eq!(state.amplitudes().len(), expected.len());
        for (i, (a, (re, im))) in state.amplitudes().iter().zip(&expected).enumerate() {
            assert!(
                (a.re - re).abs() < 1e-9 && (a.im - im).abs() < 1e-9,
                "{}: amplitude {i} is {a}, Qiskit gives {re}{im:+}i",
                path.display()
            );
        }
        checked += 1;
    }
    assert!(checked >= 40, "only {checked} reference circuits found");
}
