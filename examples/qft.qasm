// Quantum Fourier transform on 3 qubits, then its inverse.
// The input |101> = 5 is restored, so expect "101" every time.
OPENQASM 2.0;
include "qelib1.inc";

gate qft3 a, b, c {
  h c; cp(pi/2) b, c; cp(pi/4) a, c;
  h b; cp(pi/2) a, b;
  h a;
  swap a, c;
}

gate iqft3 a, b, c {
  swap a, c;
  h a;
  cp(-pi/2) a, b; h b;
  cp(-pi/4) a, c; cp(-pi/2) b, c; h c;
}

qreg q[3];
creg c[3];
x q[0];
x q[2];
qft3 q[0], q[1], q[2];
iqft3 q[0], q[1], q[2];
measure q -> c;
