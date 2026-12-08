//! Single-qubit gate matrices.
//!
//! Every matrix follows Qiskit's conventions (including global phases), so
//! state vectors produced by Kets can be compared with Qiskit amplitude by
//! amplitude.

use num_complex::Complex64 as C;
use std::f64::consts::FRAC_1_SQRT_2;

/// A 2x2 complex matrix, row-major: `m[row][col]`.
pub type Matrix2 = [[C; 2]; 2];

const fn c(re: f64, im: f64) -> C {
    C::new(re, im)
}

const ZERO: C = c(0.0, 0.0);
const ONE: C = c(1.0, 0.0);

/// The generic OpenQASM `U(θ, φ, λ)` gate.
pub fn u(theta: f64, phi: f64, lambda: f64) -> Matrix2 {
    let (s, co) = (theta / 2.0).sin_cos();
    [
        [c(co, 0.0), -C::from_polar(s, lambda)],
        [C::from_polar(s, phi), C::from_polar(co, phi + lambda)],
    ]
}

/// Phase gate `diag(1, e^{iλ})` (`p`, `u1`).
pub fn p(lambda: f64) -> Matrix2 {
    [[ONE, ZERO], [ZERO, C::from_polar(1.0, lambda)]]
}

pub fn id() -> Matrix2 {
    [[ONE, ZERO], [ZERO, ONE]]
}

pub fn x() -> Matrix2 {
    [[ZERO, ONE], [ONE, ZERO]]
}

pub fn y() -> Matrix2 {
    [[ZERO, c(0.0, -1.0)], [c(0.0, 1.0), ZERO]]
}

pub fn z() -> Matrix2 {
    p(std::f64::consts::PI)
}

pub fn h() -> Matrix2 {
    let r = c(FRAC_1_SQRT_2, 0.0);
    [[r, r], [r, -r]]
}

pub fn s() -> Matrix2 {
    p(std::f64::consts::FRAC_PI_2)
}

pub fn sdg() -> Matrix2 {
    p(-std::f64::consts::FRAC_PI_2)
}

pub fn t() -> Matrix2 {
    p(std::f64::consts::FRAC_PI_4)
}

pub fn tdg() -> Matrix2 {
    p(-std::f64::consts::FRAC_PI_4)
}

/// √X.
pub fn sx() -> Matrix2 {
    [[c(0.5, 0.5), c(0.5, -0.5)], [c(0.5, -0.5), c(0.5, 0.5)]]
}

/// √X†.
pub fn sxdg() -> Matrix2 {
    [[c(0.5, -0.5), c(0.5, 0.5)], [c(0.5, 0.5), c(0.5, -0.5)]]
}

pub fn rx(theta: f64) -> Matrix2 {
    let (s, co) = (theta / 2.0).sin_cos();
    [[c(co, 0.0), c(0.0, -s)], [c(0.0, -s), c(co, 0.0)]]
}

pub fn ry(theta: f64) -> Matrix2 {
    let (s, co) = (theta / 2.0).sin_cos();
    [[c(co, 0.0), c(-s, 0.0)], [c(s, 0.0), c(co, 0.0)]]
}

/// `diag(e^{-iφ/2}, e^{iφ/2})`, as Qiskit's `RZGate`.
pub fn rz(phi: f64) -> Matrix2 {
    [
        [C::from_polar(1.0, -phi / 2.0), ZERO],
        [ZERO, C::from_polar(1.0, phi / 2.0)],
    ]
}

/// Multiplies every entry by `e^{iγ}`.
pub fn with_phase(m: Matrix2, gamma: f64) -> Matrix2 {
    let g = C::from_polar(1.0, gamma);
    m.map(|row| row.map(|v| v * g))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mul(a: Matrix2, b: Matrix2) -> Matrix2 {
        let mut r = [[ZERO; 2]; 2];
        for i in 0..2 {
            for j in 0..2 {
                r[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j];
            }
        }
        r
    }

    fn dagger(a: Matrix2) -> Matrix2 {
        [
            [a[0][0].conj(), a[1][0].conj()],
            [a[0][1].conj(), a[1][1].conj()],
        ]
    }

    fn close(a: Matrix2, b: Matrix2) -> bool {
        (0..2).all(|i| (0..2).all(|j| (a[i][j] - b[i][j]).norm() < 1e-12))
    }

    #[test]
    fn all_gates_are_unitary() {
        let gates = [
            u(0.3, 1.1, -0.7),
            p(0.4),
            id(),
            x(),
            y(),
            z(),
            h(),
            s(),
            sdg(),
            t(),
            tdg(),
            sx(),
            sxdg(),
            rx(0.9),
            ry(-1.3),
            rz(2.2),
        ];
        for g in gates {
            assert!(close(mul(g, dagger(g)), id()));
        }
    }

    #[test]
    fn identities() {
        assert!(close(mul(sx(), sx()), x()));
        assert!(close(mul(sx(), sxdg()), id()));
        assert!(close(mul(t(), t()), s()));
        assert!(close(mul(s(), s()), z()));
        assert!(close(
            u(std::f64::consts::FRAC_PI_2, 0.0, std::f64::consts::PI),
            h()
        ));
    }
}
