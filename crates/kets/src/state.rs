//! Dense state-vector representation.

use crate::gates::Matrix2;
use crate::rng::Rng;
use num_complex::Complex64 as C;

/// The state of `n` qubits as `2^n` complex amplitudes.
///
/// Qubit `k` is bit `k` of the basis-state index (little-endian, like Qiskit):
/// amplitude `i` belongs to the basis state whose binary form is `i`.
#[derive(Clone, Debug, PartialEq)]
pub struct StateVector {
    num_qubits: usize,
    amps: Vec<C>,
}

impl StateVector {
    /// `|0…0⟩` on `num_qubits` qubits.
    pub fn new(num_qubits: usize) -> Self {
        let mut amps = vec![C::new(0.0, 0.0); 1 << num_qubits];
        amps[0] = C::new(1.0, 0.0);
        Self { num_qubits, amps }
    }

    pub fn num_qubits(&self) -> usize {
        self.num_qubits
    }

    pub fn amplitudes(&self) -> &[C] {
        &self.amps
    }

    /// Probability of each basis state.
    pub fn probabilities(&self) -> Vec<f64> {
        self.amps.iter().map(|a| a.norm_sqr()).collect()
    }

    /// Applies `m` to `target` when every qubit in `controls` is `|1⟩`.
    pub fn apply(&mut self, m: &Matrix2, target: usize, controls: &[usize]) {
        let tbit = 1usize << target;
        let cmask = controls.iter().fold(0usize, |acc, &q| acc | (1 << q));
        for i in 0..self.amps.len() {
            if i & tbit != 0 || i & cmask != cmask {
                continue;
            }
            let j = i | tbit;
            let (a, b) = (self.amps[i], self.amps[j]);
            self.amps[i] = m[0][0] * a + m[0][1] * b;
            self.amps[j] = m[1][0] * a + m[1][1] * b;
        }
    }

    /// Probability that measuring `qubit` gives 1.
    pub fn prob_one(&self, qubit: usize) -> f64 {
        let bit = 1usize << qubit;
        self.amps
            .iter()
            .enumerate()
            .filter(|(i, _)| i & bit != 0)
            .map(|(_, a)| a.norm_sqr())
            .sum()
    }

    /// Measures `qubit` in the Z basis, collapsing the state.
    pub fn measure(&mut self, qubit: usize, rng: &mut Rng) -> bool {
        let p1 = self.prob_one(qubit);
        let outcome = rng.next_f64() < p1;
        let norm = if outcome { p1 } else { 1.0 - p1 }.sqrt();
        let bit = 1usize << qubit;
        for (i, a) in self.amps.iter_mut().enumerate() {
            if (i & bit != 0) == outcome {
                *a /= norm;
            } else {
                *a = C::new(0.0, 0.0);
            }
        }
        outcome
    }

    /// Resets `qubit` to `|0⟩`.
    pub fn reset(&mut self, qubit: usize, rng: &mut Rng) {
        if self.measure(qubit, rng) {
            self.apply(&crate::gates::x(), qubit, &[]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gates;

    #[test]
    fn bell_state() {
        let mut s = StateVector::new(2);
        s.apply(&gates::h(), 0, &[]);
        s.apply(&gates::x(), 1, &[0]);
        let p = s.probabilities();
        assert!((p[0] - 0.5).abs() < 1e-12 && (p[3] - 0.5).abs() < 1e-12);
        assert!(p[1] < 1e-12 && p[2] < 1e-12);
    }

    #[test]
    fn measurement_collapses_and_normalises() {
        let mut s = StateVector::new(2);
        s.apply(&gates::h(), 0, &[]);
        s.apply(&gates::x(), 1, &[0]);
        let mut rng = Rng::new(7);
        let m0 = s.measure(0, &mut rng);
        assert_eq!(s.measure(1, &mut rng), m0, "Bell pair must be correlated");
        let total: f64 = s.probabilities().iter().sum();
        assert!((total - 1.0).abs() < 1e-12);
    }

    #[test]
    fn reset_returns_to_zero() {
        let mut s = StateVector::new(1);
        s.apply(&gates::h(), 0, &[]);
        s.reset(0, &mut Rng::new(1));
        assert!((s.probabilities()[0] - 1.0).abs() < 1e-12);
    }
}
