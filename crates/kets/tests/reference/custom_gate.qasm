OPENQASM 2.0;
include "qelib1.inc";
qreg q[4];
gate mix(a, b) x, y { rx(a/2) x; cx x, y; ry(-b*2 + pi^2/4) y; }
h q;
mix(0.3, sin(0.7)) q[0], q[3];
mix(-pi/3, ln(2)) q[2], q[1];
