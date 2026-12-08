//! Circuits and their execution.

use crate::Error;
use crate::gates::{self, Matrix2};
use crate::rng::Rng;
use crate::state::StateVector;
use std::collections::BTreeMap;

/// Largest circuit Kets will simulate (2^30 amplitudes = 16 GiB).
pub const MAX_QUBITS: usize = 30;

/// One instruction of a circuit.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// Apply `matrix` to `target` if all `controls` are `|1⟩`.
    Gate {
        /// Display name of the single-qubit gate on `target`, e.g. `h` or `rz(π/2)`.
        label: String,
        matrix: Matrix2,
        target: usize,
        controls: Vec<usize>,
    },
    Measure {
        qubit: usize,
        clbit: usize,
    },
    Reset(usize),
    /// Run `ops` only if the classical bits `clbits` (little-endian, at most 64)
    /// equal `value`. The condition is checked once, before any of `ops` runs.
    If {
        clbits: Vec<usize>,
        value: u64,
        ops: Vec<Op>,
    },
}

/// A named register of qubits or classical bits, laid out from index `start`.
#[derive(Clone, Debug, PartialEq)]
pub struct Register {
    pub name: String,
    pub start: usize,
    pub size: usize,
}

/// Measurement histogram: outcome bit string -> number of shots.
///
/// Bit strings are written like Qiskit: highest classical bit first, with
/// registers separated by a space (last declared register first).
pub type Counts = BTreeMap<String, u64>;

/// A quantum circuit over `num_qubits` qubits and `num_clbits` classical bits.
#[derive(Clone, Debug, PartialEq)]
pub struct Circuit {
    num_qubits: usize,
    num_clbits: usize,
    qregs: Vec<Register>,
    cregs: Vec<Register>,
    ops: Vec<Op>,
}

impl Circuit {
    /// An empty circuit with one quantum register `q` and one classical register `c`.
    pub fn new(num_qubits: usize, num_clbits: usize) -> Self {
        let reg = |name: &str, size| {
            (size > 0)
                .then(|| Register {
                    name: name.into(),
                    start: 0,
                    size,
                })
                .into_iter()
                .collect()
        };
        Self::with_registers(reg("q", num_qubits), reg("c", num_clbits))
    }

    /// An empty circuit with the given registers, each kind laid out back to back.
    pub fn with_registers(qregs: Vec<Register>, cregs: Vec<Register>) -> Self {
        Self {
            num_qubits: qregs.iter().map(|r| r.size).sum(),
            num_clbits: cregs.iter().map(|r| r.size).sum(),
            qregs,
            cregs,
            ops: vec![],
        }
    }

    pub fn qregs(&self) -> &[Register] {
        &self.qregs
    }

    pub fn cregs(&self) -> &[Register] {
        &self.cregs
    }

    pub fn num_qubits(&self) -> usize {
        self.num_qubits
    }

    pub fn num_clbits(&self) -> usize {
        self.num_clbits
    }

    pub fn ops(&self) -> &[Op] {
        &self.ops
    }

    /// Appends an instruction. Panics if it refers to a qubit or bit out of range.
    pub fn push(&mut self, op: Op) -> &mut Self {
        self.check(&op);
        self.ops.push(op);
        self
    }

    fn check(&self, op: &Op) {
        let q = |i: usize| assert!(i < self.num_qubits, "qubit {i} out of range");
        let c = |i: usize| assert!(i < self.num_clbits, "clbit {i} out of range");
        match op {
            Op::Gate {
                target, controls, ..
            } => {
                q(*target);
                controls.iter().for_each(|&i| q(i));
                assert!(!controls.contains(target), "control equals target");
            }
            Op::Measure { qubit, clbit } => {
                q(*qubit);
                c(*clbit);
            }
            Op::Reset(i) => q(*i),
            Op::If { clbits, ops, .. } => {
                assert!(clbits.len() <= 64, "condition wider than 64 bits");
                clbits.iter().for_each(|&i| c(i));
                ops.iter().for_each(|op| self.check(op));
            }
        }
    }

    /// Applies a single-qubit gate; `label` is its display name.
    pub fn gate(&mut self, label: &str, matrix: Matrix2, target: usize) -> &mut Self {
        self.controlled(label, matrix, &[], target)
    }

    /// Applies a multi-controlled single-qubit gate; `label` names the gate on `target`.
    pub fn controlled(
        &mut self,
        label: &str,
        matrix: Matrix2,
        controls: &[usize],
        target: usize,
    ) -> &mut Self {
        self.push(Op::Gate {
            label: label.into(),
            matrix,
            target,
            controls: controls.to_vec(),
        })
    }

    pub fn h(&mut self, q: usize) -> &mut Self {
        self.gate("h", gates::h(), q)
    }

    pub fn x(&mut self, q: usize) -> &mut Self {
        self.gate("x", gates::x(), q)
    }

    pub fn cx(&mut self, control: usize, target: usize) -> &mut Self {
        self.controlled("x", gates::x(), &[control], target)
    }

    pub fn measure(&mut self, qubit: usize, clbit: usize) -> &mut Self {
        self.push(Op::Measure { qubit, clbit })
    }

    pub fn reset(&mut self, qubit: usize) -> &mut Self {
        self.push(Op::Reset(qubit))
    }

    fn check_size(&self) -> Result<(), Error> {
        if self.num_qubits > MAX_QUBITS {
            return Err(Error::new(format!(
                "{} qubits requested, Kets simulates at most {MAX_QUBITS}",
                self.num_qubits
            )));
        }
        Ok(())
    }

    /// The final state vector, ignoring measurements.
    ///
    /// Fails if the circuit contains resets or classically controlled
    /// operations, whose result depends on random measurement outcomes.
    pub fn statevector(&self) -> Result<StateVector, Error> {
        self.check_size()?;
        let mut state = StateVector::new(self.num_qubits);
        for op in &self.ops {
            match op {
                Op::Gate {
                    matrix,
                    target,
                    controls,
                    ..
                } => state.apply(matrix, *target, controls),
                Op::Measure { .. } => {}
                Op::Reset(_) | Op::If { .. } => {
                    return Err(Error::new(
                        "no single state vector: reset and if make the result depend on random measurements",
                    ));
                }
            }
        }
        Ok(state)
    }

    /// Runs the circuit `shots` times and returns the measurement histogram.
    ///
    /// When every measurement is at the end of the circuit, the state is
    /// simulated once and sampled; otherwise each shot is simulated in full.
    pub fn run(&self, shots: u64, seed: u64) -> Result<Counts, Error> {
        self.check_size()?;
        let mut rng = Rng::new(seed);
        let mut counts = Counts::new();
        if let Some(measures) = self.terminal_measurements() {
            let state = self.statevector()?;
            let cumulative: Vec<f64> = state
                .probabilities()
                .iter()
                .scan(0.0, |acc, p| {
                    *acc += p;
                    Some(*acc)
                })
                .collect();
            let total = *cumulative.last().unwrap();
            for _ in 0..shots {
                let r = rng.next_f64() * total;
                let index = cumulative
                    .partition_point(|&c| c <= r)
                    .min(cumulative.len() - 1);
                let mut bits = vec![false; self.num_clbits];
                for &(qubit, clbit) in &measures {
                    bits[clbit] = index >> qubit & 1 == 1;
                }
                *counts.entry(self.format_bits(&bits)).or_default() += 1;
            }
        } else {
            for _ in 0..shots {
                let bits = self.run_shot(&mut rng);
                *counts.entry(self.format_bits(&bits)).or_default() += 1;
            }
        }
        Ok(counts)
    }

    /// `(qubit, clbit)` pairs if all measurements come after every other operation.
    fn terminal_measurements(&self) -> Option<Vec<(usize, usize)>> {
        let first = self
            .ops
            .iter()
            .position(|op| matches!(op, Op::Measure { .. }))
            .unwrap_or(self.ops.len());
        let mut measures = vec![];
        for (i, op) in self.ops.iter().enumerate() {
            match op {
                Op::Measure { qubit, clbit } => measures.push((*qubit, *clbit)),
                Op::Gate { .. } if i < first => {}
                _ => return None,
            }
        }
        Some(measures)
    }

    fn run_shot(&self, rng: &mut Rng) -> Vec<bool> {
        self.simulate(&self.ops, rng).1
    }

    fn simulate(&self, ops: &[Op], rng: &mut Rng) -> (StateVector, Vec<bool>) {
        let mut state = StateVector::new(self.num_qubits);
        let mut bits = vec![false; self.num_clbits];
        for op in ops {
            apply_op(op, &mut state, &mut bits, rng);
        }
        (state, bits)
    }

    /// The state and classical bits after the first `steps` operations of a
    /// single shot. Measurements collapse the state at random, driven by `seed`.
    pub fn state_after(&self, steps: usize, seed: u64) -> Result<(StateVector, Vec<bool>), Error> {
        self.check_size()?;
        let ops = &self.ops[..steps.min(self.ops.len())];
        Ok(self.simulate(ops, &mut Rng::new(seed)))
    }

    /// Formats classical bits like a [`Counts`] key.
    pub fn format_bits(&self, bits: &[bool]) -> String {
        self.cregs
            .iter()
            .rev()
            .map(|r| {
                bits[r.start..r.start + r.size]
                    .iter()
                    .rev()
                    .map(|&b| if b { '1' } else { '0' })
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

fn apply_op(op: &Op, state: &mut StateVector, bits: &mut [bool], rng: &mut Rng) {
    match op {
        Op::Gate {
            matrix,
            target,
            controls,
            ..
        } => state.apply(matrix, *target, controls),
        Op::Measure { qubit, clbit } => bits[*clbit] = state.measure(*qubit, rng),
        Op::Reset(q) => state.reset(*q, rng),
        Op::If { clbits, value, ops } => {
            let current = clbits
                .iter()
                .enumerate()
                .fold(0u64, |acc, (k, &c)| acc | ((bits[c] as u64) << k));
            if current == *value {
                ops.iter().for_each(|op| apply_op(op, state, bits, rng));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bell_counts_are_correlated_and_balanced() {
        let mut c = Circuit::new(2, 2);
        c.h(0).cx(0, 1).measure(0, 0).measure(1, 1);
        let counts = c.run(10_000, 1).unwrap();
        assert_eq!(counts.keys().collect::<Vec<_>>(), ["00", "11"]);
        assert!((counts["00"] as i64 - 5000).abs() < 300);
    }

    #[test]
    fn same_seed_same_result() {
        let mut c = Circuit::new(1, 1);
        c.h(0).measure(0, 0);
        assert_eq!(c.run(100, 9).unwrap(), c.run(100, 9).unwrap());
    }

    #[test]
    fn bit_order_matches_qiskit() {
        let mut c = Circuit::new(2, 2);
        c.x(0).measure(0, 0).measure(1, 1);
        assert_eq!(c.run(10, 0).unwrap()["01"], 10);
    }

    #[test]
    fn mid_circuit_measurement_and_conditional() {
        // Measure |1>, then flip qubit 1 only if c == 1.
        let mut c = Circuit::new(2, 2);
        c.x(0).measure(0, 0);
        c.push(Op::If {
            clbits: vec![0, 1],
            value: 1,
            ops: vec![Op::Gate {
                label: "x".into(),
                matrix: gates::x(),
                target: 1,
                controls: vec![],
            }],
        });
        c.measure(1, 1);
        assert_eq!(c.run(20, 0).unwrap()["11"], 20);
    }

    #[test]
    fn state_after_steps() {
        let mut c = Circuit::new(2, 2);
        c.h(0).cx(0, 1).measure(0, 0);
        let (s, _) = c.state_after(1, 0).unwrap();
        assert!((s.prob_one(0) - 0.5).abs() < 1e-12 && s.prob_one(1) < 1e-12);
        let (s, bits) = c.state_after(99, 0).unwrap();
        let p = s.prob_one(0);
        assert!(p < 1e-12 || p > 1.0 - 1e-12, "measurement must collapse");
        assert_eq!(bits[0], p > 0.5);
        assert_eq!(c.qregs()[0].name, "q");
    }

    #[test]
    fn reset_forces_zero() {
        let mut c = Circuit::new(1, 1);
        c.h(0).reset(0).measure(0, 0);
        assert_eq!(c.run(50, 3).unwrap()["0"], 50);
        assert!(c.statevector().is_err());
    }

    #[test]
    fn too_many_qubits_is_an_error() {
        assert!(Circuit::new(MAX_QUBITS + 1, 0).run(1, 0).is_err());
    }

    #[test]
    #[should_panic(expected = "out of range")]
    fn out_of_range_qubit_panics() {
        Circuit::new(1, 0).h(1);
    }
}
