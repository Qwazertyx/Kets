//! OpenQASM 2.0 front-end.
//!
//! Supports the language of the OpenQASM 2.0 paper (arXiv:1707.03429):
//! registers, `U`/`CX`, custom `gate` definitions, `measure`, `reset`,
//! `barrier`, `if`, register broadcasting and arithmetic parameters.
//! `include "qelib1.inc";` enables the standard library, plus the extra gates
//! Qiskit emits (`sx`, `p`, `rzz`, `cp`, `swap`, ...).

use crate::Error;
use crate::circuit::{Circuit, MAX_QUBITS, Op, Register};
use crate::gates::{self, Matrix2};
use std::collections::HashMap;
use std::f64::consts::PI;

/// Most classical bits a program may declare.
pub const MAX_CLBITS: usize = 1 << 16;
/// Most operations a program may expand to (custom gates can grow exponentially).
pub const MAX_OPS: usize = 1_000_000;
/// Most nodes in one parameter expression (bounds recursion depth).
const MAX_EXPR_NODES: usize = 256;

/// Parses OpenQASM 2.0 source into a [`Circuit`].
pub fn parse(src: &str) -> Result<Circuit, Error> {
    let tokens = lex(src)?;
    Parser {
        tokens,
        pos: 0,
        qregs: vec![],
        cregs: vec![],
        gates: HashMap::new(),
        stdlib: false,
        ops: vec![],
        expr_nodes: 0,
    }
    .program()
}

// ---------------------------------------------------------------- lexer

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Ident(String),
    Num(f64),
    Str(String),
    Sym(&'static str),
}

#[derive(Clone, Debug)]
struct Token {
    tok: Tok,
    line: usize,
}

const SYMBOLS: [&str; 15] = [
    "->", "==", ";", ",", "(", ")", "[", "]", "{", "}", "+", "-", "*", "/", "^",
];

fn lex(src: &str) -> Result<Vec<Token>, Error> {
    let mut out = vec![];
    for (n, line) in src.lines().enumerate() {
        let line_no = n + 1;
        let code = line.split("//").next().unwrap_or("");
        let mut rest = code;
        loop {
            rest = rest.trim_start();
            let Some(ch) = rest.chars().next() else { break };
            let push = |out: &mut Vec<Token>, tok| out.push(Token { tok, line: line_no });
            if ch.is_ascii_alphabetic() || ch == '_' {
                let end = rest
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(rest.len());
                push(&mut out, Tok::Ident(rest[..end].to_string()));
                rest = &rest[end..];
            } else if ch.is_ascii_digit() || ch == '.' {
                let end = number_end(rest);
                let value = rest[..end].parse().map_err(|_| {
                    Error::at(line_no, format!("invalid number `{}`", &rest[..end]))
                })?;
                push(&mut out, Tok::Num(value));
                rest = &rest[end..];
            } else if ch == '"' {
                let end = rest[1..]
                    .find('"')
                    .ok_or_else(|| Error::at(line_no, "unterminated string"))?;
                push(&mut out, Tok::Str(rest[1..=end].to_string()));
                rest = &rest[end + 2..];
            } else if let Some(sym) = SYMBOLS.iter().find(|s| rest.starts_with(**s)) {
                push(&mut out, Tok::Sym(sym));
                rest = &rest[sym.len()..];
            } else {
                return Err(Error::at(line_no, format!("unexpected character `{ch}`")));
            }
        }
    }
    Ok(out)
}

/// Length of the number literal at the start of `s` (digits, `.`, exponent).
fn number_end(s: &str) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
        i += 1;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        if j < b.len() && b[j].is_ascii_digit() {
            i = j;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
        }
    }
    i
}

// ---------------------------------------------------------------- AST

#[derive(Clone, Debug)]
enum Expr {
    Num(f64),
    Param(usize),
    Neg(Box<Expr>),
    Bin(char, Box<Expr>, Box<Expr>),
    Call(fn(f64) -> f64, Box<Expr>),
}

impl Expr {
    fn eval(&self, params: &[f64]) -> f64 {
        match self {
            Expr::Num(v) => *v,
            Expr::Param(i) => params[*i],
            Expr::Neg(e) => -e.eval(params),
            Expr::Call(f, e) => f(e.eval(params)),
            Expr::Bin(op, a, b) => {
                let (a, b) = (a.eval(params), b.eval(params));
                match op {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    '/' => a / b,
                    _ => a.powf(b),
                }
            }
        }
    }
}

/// A gate call inside a `gate` body; `args` index the definition's qubit arguments.
#[derive(Clone, Debug)]
struct BodyCall {
    name: String,
    params: Vec<Expr>,
    args: Vec<usize>,
    line: usize,
}

#[derive(Clone, Debug)]
struct GateDef {
    num_params: usize,
    num_args: usize,
    body: Vec<BodyCall>,
}

/// A program-level operand: a whole register or one element of it.
#[derive(Clone, Copy, Debug)]
enum Operand {
    Reg { start: usize, size: usize },
    Bit(usize),
}

// ---------------------------------------------------------------- parser

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    qregs: Vec<Register>,
    cregs: Vec<Register>,
    gates: HashMap<String, GateDef>,
    stdlib: bool,
    ops: Vec<Op>,
    /// Nodes parsed so far in the current expression.
    expr_nodes: usize,
}

impl Parser {
    fn line(&self) -> usize {
        self.tokens
            .get(self.pos)
            .or(self.tokens.last())
            .map_or(1, |t| t.line)
    }

    fn err<T>(&self, msg: impl Into<String>) -> Result<T, Error> {
        Err(Error::at(self.line(), msg))
    }

    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos).map(|t| &t.tok)
    }

    fn next(&mut self) -> Result<Tok, Error> {
        let tok = self.peek().cloned();
        self.pos += 1;
        tok.ok_or_else(|| Error::at(self.line(), "unexpected end of input"))
    }

    fn eat(&mut self, sym: &str) -> bool {
        let hit = matches!(self.peek(), Some(Tok::Sym(s)) if *s == sym);
        self.pos += hit as usize;
        hit
    }

    fn expect(&mut self, sym: &str) -> Result<(), Error> {
        if self.eat(sym) {
            Ok(())
        } else {
            self.err(format!("expected `{sym}`"))
        }
    }

    fn ident(&mut self) -> Result<String, Error> {
        match self.next()? {
            Tok::Ident(s) => Ok(s),
            _ => {
                self.pos -= 1;
                self.err("expected an identifier")
            }
        }
    }

    fn integer(&mut self) -> Result<usize, Error> {
        match self.next()? {
            Tok::Num(v) if v.fract() == 0.0 && v >= 0.0 => Ok(v as usize),
            _ => {
                self.pos -= 1;
                self.err("expected a non-negative integer")
            }
        }
    }

    fn program(mut self) -> Result<Circuit, Error> {
        if self.peek() == Some(&Tok::Ident("OPENQASM".into())) {
            self.pos += 1;
            match self.next()? {
                Tok::Num(v) if (2.0..3.0).contains(&v) => {}
                _ => return self.err("only OpenQASM 2.x is supported"),
            }
            self.expect(";")?;
        }
        while self.peek().is_some() {
            self.statement()?;
        }
        let mut circuit = Circuit::with_registers(self.qregs, self.cregs);
        for op in self.ops {
            circuit.push(op);
        }
        Ok(circuit)
    }

    fn statement(&mut self) -> Result<(), Error> {
        let line = self.line();
        let word = self.ident()?;
        match word.as_str() {
            "include" => {
                match self.next()? {
                    Tok::Str(f) if f == "qelib1.inc" => self.stdlib = true,
                    Tok::Str(f) => {
                        return self.err(format!(
                            "cannot include `{f}`: only qelib1.inc is available"
                        ));
                    }
                    _ => return self.err("expected a file name string"),
                }
                self.expect(";")
            }
            "qreg" | "creg" => {
                let name = self.ident()?;
                self.expect("[")?;
                let size = self.integer()?;
                self.expect("]")?;
                self.expect(";")?;
                if self.find_reg(&name).is_some() {
                    return self.err(format!("register `{name}` already declared"));
                }
                let (used, max, kind) = if word == "qreg" {
                    (
                        self.qregs.iter().map(|r| r.size).sum::<usize>(),
                        MAX_QUBITS,
                        "qubits",
                    )
                } else {
                    (
                        self.cregs.iter().map(|r| r.size).sum(),
                        MAX_CLBITS,
                        "classical bits",
                    )
                };
                if size > max - used {
                    return self.err(format!("too many {kind}: at most {max} in total"));
                }
                let regs = if word == "qreg" {
                    &mut self.qregs
                } else {
                    &mut self.cregs
                };
                let start = regs.iter().map(|r| r.size).sum();
                regs.push(Register { name, start, size });
                Ok(())
            }
            "gate" => self.gate_def(),
            "opaque" => self.err("opaque gates cannot be simulated"),
            "barrier" => {
                self.operands(true)?;
                Ok(())
            }
            "if" => {
                self.expect("(")?;
                let name = self.ident()?;
                let reg = self.cregs.iter().find(|r| r.name == name).cloned();
                let Some(reg) = reg else {
                    return self.err(format!("unknown classical register `{name}`"));
                };
                if reg.size > 64 {
                    return self.err("`if` supports registers of at most 64 bits");
                }
                self.expect("==")?;
                let value = self.integer()? as u64;
                self.expect(")")?;
                let start = self.ops.len();
                let line = self.line();
                let word = self.ident()?;
                self.quantum_op(&word, line)?;
                let ops = self.ops.split_off(start);
                self.ops.push(Op::If {
                    clbits: (reg.start..reg.start + reg.size).collect(),
                    value,
                    ops,
                });
                Ok(())
            }
            _ => self.quantum_op(&word, line),
        }
    }

    fn find_reg(&self, name: &str) -> Option<(bool, Register)> {
        let q = self
            .qregs
            .iter()
            .find(|r| r.name == name)
            .map(|r| (true, r.clone()));
        q.or_else(|| {
            self.cregs
                .iter()
                .find(|r| r.name == name)
                .map(|r| (false, r.clone()))
        })
    }

    /// Parses a comma-separated operand list up to `;`.
    fn operands(&mut self, quantum: bool) -> Result<Vec<Operand>, Error> {
        let mut out = vec![];
        loop {
            out.push(self.operand(quantum)?);
            if !self.eat(",") {
                break;
            }
        }
        self.expect(";")?;
        Ok(out)
    }

    fn operand(&mut self, quantum: bool) -> Result<Operand, Error> {
        let name = self.ident()?;
        let kind = if quantum { "quantum" } else { "classical" };
        let reg = match self.find_reg(&name) {
            Some((q, reg)) if q == quantum => reg,
            _ => return self.err(format!("unknown {kind} register `{name}`")),
        };
        if self.eat("[") {
            let i = self.integer()?;
            self.expect("]")?;
            if i >= reg.size {
                return self.err(format!("index {i} out of range for `{name}[{}]`", reg.size));
            }
            Ok(Operand::Bit(reg.start + i))
        } else {
            Ok(Operand::Reg {
                start: reg.start,
                size: reg.size,
            })
        }
    }

    /// Expands broadcast operands (`h q;`, `cx a, b;`) into concrete index lists.
    fn broadcast(&self, operands: &[Operand]) -> Result<Vec<Vec<usize>>, Error> {
        let mut size = None;
        for op in operands {
            if let Operand::Reg { size: s, .. } = op {
                if size.is_some_and(|n| n != *s) {
                    return self.err("registers in one statement must have the same size");
                }
                size = Some(*s);
            }
        }
        Ok((0..size.unwrap_or(1))
            .map(|k| {
                operands
                    .iter()
                    .map(|op| match op {
                        Operand::Reg { start, .. } => start + k,
                        Operand::Bit(i) => *i,
                    })
                    .collect()
            })
            .collect())
    }

    fn quantum_op(&mut self, word: &str, line: usize) -> Result<(), Error> {
        match word {
            "measure" => {
                let q = self.operand(true)?;
                self.expect("->")?;
                let c = self.operand(false)?;
                self.expect(";")?;
                if matches!(q, Operand::Reg { .. }) != matches!(c, Operand::Reg { .. }) {
                    return self.err("measure needs two registers or two single bits");
                }
                for pair in self.broadcast(&[q, c])? {
                    self.ops.push(Op::Measure {
                        qubit: pair[0],
                        clbit: pair[1],
                    });
                }
                Ok(())
            }
            "reset" => {
                let operand = self.operand(true)?;
                self.expect(";")?;
                for q in self.broadcast(&[operand])? {
                    self.ops.push(Op::Reset(q[0]));
                }
                Ok(())
            }
            name => {
                let params = if self.eat("(") {
                    self.expr_list(&[])?
                } else {
                    vec![]
                };
                let params: Vec<f64> = params.iter().map(|e| e.eval(&[])).collect();
                let operands = self.operands(true)?;
                for qubits in self.broadcast(&operands)? {
                    self.call(name, &params, &qubits, line, 0)?;
                }
                Ok(())
            }
        }
    }

    fn gate_def(&mut self) -> Result<(), Error> {
        let name = self.ident()?;
        // Library gates may be redefined (older exporters emit their own `sx`, `rzz`, ...).
        if self.gates.contains_key(&name) || name == "U" || name == "CX" {
            return self.err(format!("gate `{name}` already defined"));
        }
        let mut params = vec![];
        if self.eat("(") && !self.eat(")") {
            loop {
                params.push(self.ident()?);
                if !self.eat(",") {
                    break;
                }
            }
            self.expect(")")?;
        }
        let mut args = vec![];
        loop {
            args.push(self.ident()?);
            if !self.eat(",") {
                break;
            }
        }
        for (i, n) in params.iter().chain(&args).enumerate() {
            if n == "pi" || params.iter().chain(&args).take(i).any(|m| m == n) {
                return self.err(format!("invalid or duplicate name `{n}` in gate `{name}`"));
            }
        }
        self.expect("{")?;
        let mut body = vec![];
        while !self.eat("}") {
            let line = self.line();
            let callee = self.ident()?;
            let exprs = if self.eat("(") {
                self.expr_list(&params)?
            } else {
                vec![]
            };
            let mut call_args = vec![];
            loop {
                let a = self.ident()?;
                match args.iter().position(|x| *x == a) {
                    Some(i) => call_args.push(i),
                    None => return self.err(format!("unknown gate argument `{a}`")),
                }
                if !self.eat(",") {
                    break;
                }
            }
            self.expect(";")?;
            if callee == "barrier" {
                continue;
            }
            match self.arity(&callee) {
                Some((p, a)) if p == exprs.len() && a == call_args.len() => {}
                Some((p, a)) => {
                    return Err(Error::at(
                        line,
                        format!("`{callee}` takes {p} parameter(s) and {a} qubit(s)"),
                    ));
                }
                None => return Err(Error::at(line, format!("unknown gate `{callee}`"))),
            }
            body.push(BodyCall {
                name: callee,
                params: exprs,
                args: call_args,
                line,
            });
        }
        self.gates.insert(
            name,
            GateDef {
                num_params: params.len(),
                num_args: args.len(),
                body,
            },
        );
        Ok(())
    }

    // ------------------------------------------------------------ expressions

    /// Parses `e1, e2, ... )` (the opening paren is already consumed).
    fn expr_list(&mut self, names: &[String]) -> Result<Vec<Expr>, Error> {
        let mut out = vec![];
        if self.eat(")") {
            return Ok(out);
        }
        loop {
            self.expr_nodes = 0;
            out.push(self.expr(names)?);
            if !self.eat(",") {
                break;
            }
        }
        self.expect(")")?;
        Ok(out)
    }

    fn expr(&mut self, names: &[String]) -> Result<Expr, Error> {
        let mut lhs = self.term(names)?;
        loop {
            let op = if self.eat("+") {
                '+'
            } else if self.eat("-") {
                '-'
            } else {
                return Ok(lhs);
            };
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(self.term(names)?));
        }
    }

    fn term(&mut self, names: &[String]) -> Result<Expr, Error> {
        let mut lhs = self.unary(names)?;
        loop {
            let op = if self.eat("*") {
                '*'
            } else if self.eat("/") {
                '/'
            } else {
                return Ok(lhs);
            };
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(self.unary(names)?));
        }
    }

    fn unary(&mut self, names: &[String]) -> Result<Expr, Error> {
        self.expr_nodes += 1;
        if self.expr_nodes > MAX_EXPR_NODES {
            return self.err("expression too long or too deeply nested");
        }
        if self.eat("-") {
            return Ok(Expr::Neg(Box::new(self.unary(names)?)));
        }
        if self.eat("+") {
            return self.unary(names);
        }
        let base = self.primary(names)?;
        if self.eat("^") {
            // Right-associative, binds tighter than unary minus on its left.
            return Ok(Expr::Bin('^', Box::new(base), Box::new(self.unary(names)?)));
        }
        Ok(base)
    }

    fn primary(&mut self, names: &[String]) -> Result<Expr, Error> {
        match self.next()? {
            Tok::Num(v) => Ok(Expr::Num(v)),
            Tok::Sym("(") => {
                let e = self.expr(names)?;
                self.expect(")")?;
                Ok(e)
            }
            Tok::Ident(id) if id == "pi" => Ok(Expr::Num(PI)),
            Tok::Ident(id) => {
                if let Some(i) = names.iter().position(|n| *n == id) {
                    return Ok(Expr::Param(i));
                }
                let f: fn(f64) -> f64 = match id.as_str() {
                    "sin" => f64::sin,
                    "cos" => f64::cos,
                    "tan" => f64::tan,
                    "exp" => f64::exp,
                    "ln" => f64::ln,
                    "sqrt" => f64::sqrt,
                    _ => {
                        self.pos -= 1;
                        return self.err(format!("unknown identifier `{id}`"));
                    }
                };
                self.expect("(")?;
                let e = self.expr(names)?;
                self.expect(")")?;
                Ok(Expr::Call(f, Box::new(e)))
            }
            _ => {
                self.pos -= 1;
                self.err("expected an expression")
            }
        }
    }

    // ------------------------------------------------------------ gate expansion

    /// `(parameters, qubits)` of a gate, user-defined or built in.
    fn arity(&self, name: &str) -> Option<(usize, usize)> {
        self.gates
            .get(name)
            .map(|g| (g.num_params, g.num_args))
            .or_else(|| self.builtin_arity(name))
    }

    fn builtin_arity(&self, name: &str) -> Option<(usize, usize)> {
        let core = match name {
            "U" => Some((3, 1)),
            "CX" => Some((0, 2)),
            _ => None,
        };
        if core.is_some() || !self.stdlib {
            return core;
        }
        Some(match name {
            "id" | "x" | "y" | "z" | "h" | "s" | "sdg" | "t" | "tdg" | "sx" | "sxdg" => (0, 1),
            "u1" | "p" | "rx" | "ry" | "rz" | "u0" => (1, 1),
            "u2" => (2, 1),
            "u3" | "u" => (3, 1),
            "cx" | "cy" | "cz" | "ch" | "csx" | "swap" => (0, 2),
            "crx" | "cry" | "crz" | "cu1" | "cp" | "rxx" | "rzz" => (1, 2),
            "cu3" => (3, 2),
            "cu" => (4, 2),
            "ccx" | "cswap" => (0, 3),
            _ => return None,
        })
    }

    fn call(
        &mut self,
        name: &str,
        params: &[f64],
        qubits: &[usize],
        line: usize,
        depth: usize,
    ) -> Result<(), Error> {
        match self.arity(name) {
            Some((p, q)) if p == params.len() && q == qubits.len() => {}
            Some((p, q)) => {
                return Err(Error::at(
                    line,
                    format!("`{name}` takes {p} parameter(s) and {q} qubit(s)"),
                ));
            }
            None => {
                let hint = if self.stdlib {
                    ""
                } else {
                    " (did you forget `include \"qelib1.inc\";`?)"
                };
                return Err(Error::at(line, format!("unknown gate `{name}`{hint}")));
            }
        }
        if params.iter().any(|v| !v.is_finite()) {
            return Err(Error::at(
                line,
                format!("`{name}` got a parameter that is not a finite number"),
            ));
        }
        if self.ops.len() >= MAX_OPS {
            return Err(Error::at(
                line,
                format!("program expands to more than {MAX_OPS} operations"),
            ));
        }
        for (i, a) in qubits.iter().enumerate() {
            if qubits[..i].contains(a) {
                return Err(Error::at(
                    line,
                    format!("`{name}` applied to the same qubit twice"),
                ));
            }
        }
        if let Some(def) = self.gates.get(name).cloned() {
            if depth > 256 {
                return Err(Error::at(line, "gate definitions nested too deeply"));
            }
            for c in &def.body {
                let p: Vec<f64> = c.params.iter().map(|e| e.eval(params)).collect();
                let q: Vec<usize> = c.args.iter().map(|&i| qubits[i]).collect();
                self.call(&c.name, &p, &q, c.line, depth + 1)?;
            }
            return Ok(());
        }
        self.builtin(name, params, qubits);
        Ok(())
    }

    fn emit(&mut self, label: String, matrix: Matrix2, controls: &[usize], target: usize) {
        self.ops.push(Op::Gate {
            label,
            matrix,
            target,
            controls: controls.to_vec(),
        });
    }

    /// Emits a built-in gate. Arity has already been checked.
    fn builtin(&mut self, name: &str, a: &[f64], q: &[usize]) {
        use gates::*;
        let one = |m: Matrix2| (m, 0usize);
        let single = match name {
            "U" | "u3" | "u" => Some(one(u(a[0], a[1], a[2]))),
            "u2" => Some(one(u(PI / 2.0, a[0], a[1]))),
            "u1" | "p" => Some(one(p(a[0]))),
            "id" | "u0" => Some(one(id())),
            "x" => Some(one(x())),
            "y" => Some(one(y())),
            "z" => Some(one(z())),
            "h" => Some(one(h())),
            "s" => Some(one(s())),
            "sdg" => Some(one(sdg())),
            "t" => Some(one(t())),
            "tdg" => Some(one(tdg())),
            "sx" => Some(one(sx())),
            "sxdg" => Some(one(sxdg())),
            "rx" => Some(one(rx(a[0]))),
            "ry" => Some(one(ry(a[0]))),
            "rz" => Some(one(rz(a[0]))),
            "CX" | "cx" => Some((x(), 1)),
            "cy" => Some((y(), 1)),
            "cz" => Some((z(), 1)),
            "ch" => Some((h(), 1)),
            "csx" => Some((sx(), 1)),
            "crx" => Some((rx(a[0]), 1)),
            "cry" => Some((ry(a[0]), 1)),
            "crz" => Some((rz(a[0]), 1)),
            "cu1" | "cp" => Some((p(a[0]), 1)),
            "cu3" => Some((u(a[0], a[1], a[2]), 1)),
            "cu" => Some((with_phase(u(a[0], a[1], a[2]), a[3]), 1)),
            "ccx" => Some((x(), 2)),
            _ => None,
        };
        if let Some((m, n)) = single {
            // The last qubit is the target, the ones before it are controls;
            // the label names the gate on the target (`cp(θ)` -> `p(θ)`).
            let base = &name.to_lowercase()[n..];
            self.emit(label(base, a), m, &q[..n], q[n]);
            return;
        }
        let cx = |s: &mut Self, c: usize, t: usize| s.emit("x".into(), x(), &[c], t);
        match name {
            "swap" => {
                cx(self, q[0], q[1]);
                cx(self, q[1], q[0]);
                cx(self, q[0], q[1]);
            }
            "cswap" => {
                cx(self, q[2], q[1]);
                self.emit("x".into(), x(), &[q[0], q[1]], q[2]);
                cx(self, q[2], q[1]);
            }
            "rzz" => {
                cx(self, q[0], q[1]);
                self.emit(label("rz", a), rz(a[0]), &[], q[1]);
                cx(self, q[0], q[1]);
            }
            "rxx" => {
                q.iter().for_each(|&i| self.emit("h".into(), h(), &[], i));
                self.builtin("rzz", a, q);
                q.iter().for_each(|&i| self.emit("h".into(), h(), &[], i));
            }
            _ => unreachable!("arity table and builtin() disagree on `{name}`"),
        }
    }
}

/// `rx(π/2)`-style display name.
fn label(name: &str, params: &[f64]) -> String {
    if params.is_empty() {
        return name.into();
    }
    let p: Vec<String> = params.iter().map(|&v| angle(v)).collect();
    format!("{name}({})", p.join(","))
}

/// Writes simple multiples of π as fractions (`3π/4`), anything else as a decimal.
fn angle(v: f64) -> String {
    let r = v / PI;
    for q in 1..=8 {
        let n = (r * q as f64).round();
        if (r * q as f64 - n).abs() < 1e-9 {
            if n == 0.0 {
                return "0".into();
            }
            let sign = if n < 0.0 { "-" } else { "" };
            let num = if n.abs() == 1.0 {
                String::new()
            } else {
                n.abs().to_string()
            };
            let den = if q == 1 {
                String::new()
            } else {
                format!("/{q}")
            };
            return format!("{sign}{num}π{den}");
        }
    }
    let s = format!("{v:.3}");
    s.trim_end_matches('0').trim_end_matches('.').into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        assert_eq!(label("h", &[]), "h");
        assert_eq!(label("rx", &[PI / 2.0]), "rx(π/2)");
        assert_eq!(
            label("u", &[-3.0 * PI / 4.0, 0.0, 2.0 * PI]),
            "u(-3π/4,0,2π)"
        );
        assert_eq!(label("p", &[0.25]), "p(0.25)");
        let c =
            parse("include \"qelib1.inc\"; qreg q[2]; cp(pi/4) q[0], q[1]; ccx q[0], q[1], q[1];");
        assert!(c.is_err());
        let c = parse("include \"qelib1.inc\"; qreg q[3]; cp(pi/4) q[0], q[1]; CX q[1], q[2];")
            .unwrap();
        let labels: Vec<&str> = c
            .ops()
            .iter()
            .map(|op| match op {
                Op::Gate { label, .. } => label.as_str(),
                _ => "",
            })
            .collect();
        assert_eq!(labels, ["p(π/4)", "x"]);
    }

    fn counts(src: &str) -> crate::Counts {
        parse(src).unwrap().run(1000, 5).unwrap()
    }

    #[test]
    fn bell_program() {
        let c = counts(
            "OPENQASM 2.0;\ninclude \"qelib1.inc\";\nqreg q[2];\ncreg c[2];\nh q[0];\ncx q[0],q[1];\nmeasure q -> c;",
        );
        assert_eq!(c.keys().collect::<Vec<_>>(), ["00", "11"]);
    }

    #[test]
    fn broadcasting_and_registers() {
        let c = counts(
            "include \"qelib1.inc\"; qreg a[3]; creg b[3]; creg d[1]; x a; measure a -> b; measure a[0] -> d[0];",
        );
        assert_eq!(c["1 111"], 1000);
    }

    #[test]
    fn custom_gates_and_expressions() {
        // my(θ) = rx(θ) on a, so my(pi) flips |0> to |1>.
        let src = "include \"qelib1.inc\";
            gate my(theta) a { rx(theta/2 + theta/2) a; }
            gate pair a, b { my(2*pi/2) a; cx a, b; }
            qreg q[2]; creg c[2];
            pair q[0], q[1];
            measure q -> c;";
        assert_eq!(counts(src)["11"], 1000);
    }

    #[test]
    fn power_and_functions() {
        let src = "include \"qelib1.inc\"; qreg q[1]; creg c[1]; rx(-(-pi)^1 * sqrt(4)/2 + cos(0) - 1) q[0]; measure q -> c;";
        assert_eq!(counts(src)["1"], 1000);
    }

    #[test]
    fn if_statement() {
        let src = "include \"qelib1.inc\"; qreg q[2]; creg c[1]; creg d[1];
            x q[0]; measure q[0] -> c[0]; if (c == 1) x q[1]; measure q[1] -> d[0];";
        assert_eq!(counts(src)["1 1"], 1000);
    }

    #[test]
    fn errors_have_line_numbers() {
        let err = parse("qreg q[1];\nh q[0];").unwrap_err();
        assert_eq!(err.line, Some(2));
        assert!(err.to_string().contains("qelib1.inc"));
        for bad in [
            "qreg q[1]; U(1) q[0];",
            "qreg q[1]; qreg q[2];",
            "qreg q[2]; CX q[0], q[0];",
            "qreg q[1]; creg c[2]; measure q -> c;",
            "qreg q[1]; U(0,0,0) q[1];",
            "include \"other.inc\";",
            "OPENQASM 3.0;",
            "qreg q[1]; opaque g a;",
            "qreg q[1]; U(0,0,0) q[0]",
        ] {
            assert!(parse(bad).is_err(), "should reject: {bad}");
        }
    }

    #[test]
    fn comments_and_scientific_notation() {
        let src = "// hello\nqreg q[1]; creg c[1]; // trailing\nU(3.14159265358979e0, 0, 0) q[0]; measure q[0] -> c[0];";
        assert_eq!(counts(src)["1"], 1000);
    }
}
