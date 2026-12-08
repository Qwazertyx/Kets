// Quantum teleportation of the state ry(1.2)|0> from q[0] to q[2],
// using mid-circuit measurements and classically controlled corrections.
// Undoing the preparation on q[2] gives "0" in register `out` every time,
// whatever the two random bits in m0 and m1.
OPENQASM 2.0;
include "qelib1.inc";
qreg q[3];
creg m0[1];
creg m1[1];
creg out[1];

ry(1.2) q[0];            // the state to send

h q[1];                  // shared Bell pair between q[1] and q[2]
cx q[1], q[2];

cx q[0], q[1];           // Bell measurement of q[0], q[1]
h q[0];
measure q[0] -> m0[0];
measure q[1] -> m1[0];

if (m1 == 1) x q[2];     // corrections
if (m0 == 1) z q[2];

ry(-1.2) q[2];           // undo the preparation: q[2] is back to |0>
measure q[2] -> out[0];
