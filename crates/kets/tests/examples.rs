//! Every program in `examples/` runs and gives its documented result.

use kets::{Circuit, Counts};

fn run(name: &str) -> Counts {
    let path = format!("{}/../../examples/{name}.qasm", env!("CARGO_MANIFEST_DIR"));
    let src = std::fs::read_to_string(&path).unwrap();
    Circuit::from_qasm(&src).unwrap().run(4000, 11).unwrap()
}

fn only(counts: &Counts, keys: &[&str]) -> bool {
    counts.keys().all(|k| keys.contains(&k.as_str()))
}

#[test]
fn bell() {
    let c = run("bell");
    assert!(only(&c, &["00", "11"]) && c["00"].abs_diff(2000) < 150);
}

#[test]
fn ghz() {
    assert!(only(&run("ghz"), &["00000", "11111"]));
}

#[test]
fn grover_amplifies_the_marked_item() {
    let c = run("grover");
    let p = c["101"] as f64 / 4000.0;
    assert!((p - 0.945).abs() < 0.02, "p(101) = {p}");
}

#[test]
fn teleport() {
    let c = run("teleport");
    assert!(c.keys().all(|k| k.starts_with('0')), "{c:?}");
    assert_eq!(c.len(), 4, "all four Bell outcomes should occur: {c:?}");
}

#[test]
fn bernstein_vazirani() {
    assert_eq!(run("bernstein_vazirani")["1011"], 4000);
}

#[test]
fn qft_roundtrip() {
    assert_eq!(run("qft")["101"], 4000);
}
