//! # Kets
//!
//! A small, fast quantum circuit emulator.
//!
//! ```
//! let circuit = kets::Circuit::from_qasm(r#"
//!     OPENQASM 2.0;
//!     include "qelib1.inc";
//!     qreg q[2];
//!     creg c[2];
//!     h q[0];
//!     cx q[0], q[1];
//!     measure q -> c;
//! "#).unwrap();
//!
//! let counts = circuit.run(1000, 42).unwrap();
//! assert_eq!(counts.keys().collect::<Vec<_>>(), ["00", "11"]);
//! ```
//!
//! Conventions follow Qiskit: qubit 0 is the least significant bit of a basis
//! state index, and result bit strings print the highest classical bit first.

pub mod circuit;
pub mod gates;
pub mod qasm;
pub mod rng;
pub mod state;

pub use circuit::{Circuit, Counts, MAX_QUBITS, Op, Register};
pub use num_complex::Complex64;
pub use state::StateVector;

use std::fmt;

impl Circuit {
    /// Parses an OpenQASM 2.0 program. See [`qasm`].
    pub fn from_qasm(src: &str) -> Result<Self, Error> {
        qasm::parse(src)
    }
}

/// A parse or simulation error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// Source line of a QASM error, when known.
    pub line: Option<usize>,
    pub message: String,
}

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            line: None,
            message: message.into(),
        }
    }

    pub fn at(line: usize, message: impl Into<String>) -> Self {
        Self {
            line: Some(line),
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "line {line}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for Error {}
