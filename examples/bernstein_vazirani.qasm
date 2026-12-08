// Bernstein-Vazirani: find a hidden 4-bit string s in ONE query
// to f(x) = s.x mod 2 (a classical computer needs 4).
// Here s = 1011, so the result is always "1011".
OPENQASM 2.0;
include "qelib1.inc";
qreg q[4];
qreg anc[1];
creg c[4];

x anc[0];
h anc[0];
h q;

// Oracle for s = 1011: one CNOT per 1 bit of s (q[0] is the rightmost bit).
cx q[0], anc[0];
cx q[1], anc[0];
cx q[3], anc[0];

h q;
measure q -> c;
