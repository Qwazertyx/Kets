// Grover search over 3 qubits for the marked item |101>.
// Two iterations amplify it to ~94.5% probability (classically: 1/8).
OPENQASM 2.0;
include "qelib1.inc";

// Flip the phase of |101>.
gate oracle a, b, c {
  x b;
  h c; ccx a, b, c; h c;
  x b;
}

// Reflect about the uniform superposition.
gate diffuser a, b, c {
  h a; h b; h c;
  x a; x b; x c;
  h c; ccx a, b, c; h c;
  x a; x b; x c;
  h a; h b; h c;
}

qreg q[3];
creg c[3];
h q;
oracle q[0], q[1], q[2];
diffuser q[0], q[1], q[2];
oracle q[0], q[1], q[2];
diffuser q[0], q[1], q[2];
measure q -> c;
