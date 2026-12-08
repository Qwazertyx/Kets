//! Dense state-vector representation.

use crate::gates::Matrix2;
use crate::rng::Rng;
use num_complex::Complex64 as C;

/// Below this many qubits, threading costs more than it saves.
#[cfg(feature = "parallel")]
const PARALLEL_THRESHOLD: usize = 14;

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
        // `i` is the index of `a`; `b` is its partner at `i + tbit`.
        let pair = |i: usize, a: &mut C, b: &mut C| {
            if i & cmask == cmask {
                let (x, y) = (*a, *b);
                *a = m[0][0] * x + m[0][1] * y;
                *b = m[1][0] * x + m[1][1] * y;
            }
        };
        // Each chunk holds pairs that differ only in the target bit:
        // `lo` has the target at 0, `hi` at 1.
        let chunk = |k: usize, c: &mut [C]| {
            let (lo, hi) = c.split_at_mut(tbit);
            let base = k * 2 * tbit;
            for (off, (a, b)) in lo.iter_mut().zip(hi).enumerate() {
                pair(base + off, a, b);
            }
        };

        #[cfg(feature = "parallel")]
        if self.num_qubits >= PARALLEL_THRESHOLD {
            use rayon::prelude::*;
            let chunks = self.amps.len() / (2 * tbit);
            if chunks >= 64 {
                self.amps
                    .par_chunks_exact_mut(2 * tbit)
                    .enumerate()
                    .for_each(|(k, c)| chunk(k, c));
            } else {
                // Few, large chunks (high target qubit): split inside each chunk.
                for (k, c) in self.amps.chunks_exact_mut(2 * tbit).enumerate() {
                    let (lo, hi) = c.split_at_mut(tbit);
                    let base = k * 2 * tbit;
                    lo.par_iter_mut()
                        .zip(hi.par_iter_mut())
                        .enumerate()
                        .for_each(|(off, (a, b))| pair(base + off, a, b));
                }
            }
            return;
        }

        self.amps
            .chunks_exact_mut(2 * tbit)
            .enumerate()
            .for_each(|(k, c)| chunk(k, c));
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

    /// Big enough to use the parallel kernels (both the low- and high-target paths).
    #[test]
    fn large_state() {
        let n = 16;
        let mut s = StateVector::new(n);
        for k in 0..n {
            s.apply(&gates::ry(0.1 * k as f64), k, &[]);
        }
        for k in 0..n {
            let expected = (0.05 * k as f64).sin().powi(2);
            assert!((s.prob_one(k) - expected).abs() < 1e-12);
        }

        let mut ghz = StateVector::new(n);
        ghz.apply(&gates::h(), 0, &[]);
        for k in 1..n {
            ghz.apply(&gates::x(), k, &[k - 1]);
        }
        let p = ghz.probabilities();
        assert!((p[0] - 0.5).abs() < 1e-12 && (p[(1 << n) - 1] - 0.5).abs() < 1e-12);
    }

    #[test]
    fn reset_returns_to_zero() {
        let mut s = StateVector::new(1);
        s.apply(&gates::h(), 0, &[]);
        s.reset(0, &mut Rng::new(1));
        assert!((s.probabilities()[0] - 1.0).abs() < 1e-12);
    }
}
