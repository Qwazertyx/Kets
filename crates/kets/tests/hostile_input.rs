//! Malformed or hostile programs must give a clean error (never a panic,
//! hang or huge allocation), and edge cases must follow OpenQASM semantics.

use kets::Circuit;
use kets::rng::Rng;

fn rejects(src: &str) {
    assert!(
        Circuit::from_qasm(src).is_err(),
        "should reject: {:.80}",
        src
    );
}

fn counts(src: &str) -> kets::Counts {
    Circuit::from_qasm(src).unwrap().run(200, 1).unwrap()
}

#[test]
fn deep_or_long_expressions() {
    rejects(&format!(
        "qreg q[1]; U({}1{},0,0) q[0];",
        "(".repeat(50_000),
        ")".repeat(50_000)
    ));
    rejects(&format!("qreg q[1]; U({}1,0,0) q[0];", "-".repeat(200_000)));
    rejects(&format!(
        "qreg q[1]; U(2{},0,0) q[0];",
        "^2".repeat(100_000)
    ));
    rejects(&format!(
        "qreg q[1]; U(1{},0,0) q[0];",
        "+1".repeat(500_000)
    ));
}

#[test]
fn exponential_gate_expansion() {
    let mut src = String::from("gate g0 a { U(0,0,0) a; U(0,0,0) a; }\n");
    for n in 1..40 {
        src += &format!("gate g{n} a {{ g{} a; g{} a; }}\n", n - 1, n - 1);
    }
    src += "qreg q[1]; g39 q[0];";
    rejects(&src);
}

#[test]
fn huge_registers() {
    rejects("qreg q[1000000000000]; U(0,0,0) q;");
    rejects("qreg q[100000000]; U(0,0,0) q;");
    rejects("qreg a[1e30]; qreg b[1]; U(0,0,0) b[0];");
    rejects("qreg a[20]; qreg b[20];");
    rejects("creg c[1000000000000];");
    rejects("qreg q[1]; creg a[1e30]; creg b[1]; measure q[0] -> b[0];");
    rejects("qreg q[1]; creg c[65]; if (c == 0) U(0,0,0) q[0];");
}

#[test]
fn if_checks_its_condition_once() {
    let src = "qreg q[2]; creg c[2]; U(pi,0,0) q[0]; U(pi,0,0) q[1]; if (c == 0) measure q -> c;";
    assert_eq!(counts(src)["11"], 200);
}

#[test]
fn reset_takes_one_operand() {
    rejects("qreg a[1]; qreg b[1]; reset a, b;");
    let src = "qreg q[2]; creg c[2]; U(pi,0,0) q[0]; U(pi,0,0) q[1]; reset q; measure q -> c;";
    assert_eq!(counts(src)["00"], 200);
}

#[test]
fn non_finite_parameters() {
    rejects("qreg q[1]; U(0/0,0,0) q[0];");
    rejects("qreg q[1]; U(ln(-1),0,0) q[0];");
    rejects("qreg q[1]; U(1e400,0,0) q[0];");
    rejects("qreg q[1]; gate g(t) a { U(1/t,0,0) a; } g(0) q[0];");
}

#[test]
fn gate_definition_names() {
    rejects("gate g(pi) a { U(pi,0,0) a; }");
    rejects("gate g a, a { CX a, a; }");
    rejects("gate g(t, t) a { U(t,0,0) a; }");
    rejects("gate U a { }");
    rejects("gate g a { } gate g a { }");
    // Library gates may be redefined, as older exporters do.
    let src = "include \"qelib1.inc\"; gate sx a { U(pi,0,0) a; } qreg q[1]; creg c[1]; sx q[0]; measure q -> c;";
    assert_eq!(counts(src)["1"], 200);
}

#[test]
fn measure_operands_must_match() {
    rejects("qreg q[2]; creg c[2]; measure q -> c[0];");
    rejects("qreg q[2]; creg c[2]; measure q[0] -> c;");
}

/// Random token soup must never panic.
#[test]
fn garbage_never_panics() {
    const WORDS: [&str; 40] = [
        "OPENQASM",
        "2.0",
        "include",
        "\"qelib1.inc\"",
        "qreg",
        "creg",
        "q",
        "c",
        "[",
        "]",
        "(",
        ")",
        "{",
        "}",
        ";",
        ",",
        "->",
        "==",
        "+",
        "-",
        "*",
        "/",
        "^",
        "pi",
        "1",
        "0",
        "3",
        "1e9",
        "gate",
        "g",
        "a",
        "measure",
        "reset",
        "barrier",
        "if",
        "h",
        "cx",
        "U",
        "CX",
        "sin",
    ];
    let mut rng = Rng::new(2026);
    for _ in 0..20_000 {
        let len = 1 + (rng.next_u64() % 40) as usize;
        let src: Vec<&str> = (0..len)
            .map(|_| WORDS[(rng.next_u64() % WORDS.len() as u64) as usize])
            .collect();
        if let Ok(c) = Circuit::from_qasm(&src.join(" ")) {
            let _ = c.run(2, 0);
            let _ = c.statevector();
        }
    }
}
