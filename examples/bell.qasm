// Bell state: two qubits that always agree.
// Expect only "00" and "11", about half each.
OPENQASM 2.0;
include "qelib1.inc";
qreg q[2];
creg c[2];

h q[0];          // put q[0] in superposition
cx q[0], q[1];   // entangle q[1] with q[0]
measure q -> c;
