use clap::{Parser, Subcommand};
use kets::Circuit;
use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

/// Run OpenQASM 2.0 quantum programs on your machine.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run a program and print the measurement histogram.
    Run {
        /// OpenQASM 2.0 file, or `-` for standard input.
        file: PathBuf,
        /// Number of shots.
        #[arg(short, long, default_value_t = 1024)]
        shots: u64,
        /// Random seed, for reproducible results.
        #[arg(long)]
        seed: Option<u64>,
        /// Print JSON instead of a table.
        #[arg(long)]
        json: bool,
    },
    /// Print the final state vector (measurements are ignored).
    State {
        /// OpenQASM 2.0 file, or `-` for standard input.
        file: PathBuf,
        /// Print JSON instead of a table.
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn load(file: &PathBuf) -> Result<Circuit, String> {
    let src = if file.as_os_str() == "-" {
        let mut s = String::new();
        std::io::stdin()
            .read_to_string(&mut s)
            .map_err(|e| e.to_string())?;
        s
    } else {
        std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?
    };
    let name = if file.as_os_str() == "-" {
        "<stdin>".into()
    } else {
        file.display().to_string()
    };
    Circuit::from_qasm(&src).map_err(|e| format!("{name}: {e}"))
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.command {
        Command::Run {
            file,
            shots,
            seed,
            json,
        } => {
            let seed = seed.unwrap_or_else(|| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_nanos() as u64)
            });
            let circuit = load(&file)?;
            if circuit.num_clbits() == 0 {
                return Err(
                    "the program declares no classical register to measure into; try `kets state`"
                        .into(),
                );
            }
            let counts = circuit.run(shots, seed).map_err(|e| e.to_string())?;
            if json {
                let body: Vec<String> =
                    counts.iter().map(|(k, v)| format!("\"{k}\":{v}")).collect();
                println!(
                    "{{\"shots\":{shots},\"seed\":{seed},\"counts\":{{{}}}}}",
                    body.join(",")
                );
                return Ok(());
            }
            let mut rows: Vec<_> = counts.into_iter().collect();
            rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            let width = rows.iter().map(|(k, _)| k.len()).max().unwrap_or(0);
            for (outcome, n) in rows {
                let p = n as f64 / shots as f64;
                let bar = "█".repeat((p * 40.0).round() as usize);
                println!("{outcome:>width$}  {n:>8}  {:>6.2}%  {bar}", p * 100.0);
            }
            println!("\n{shots} shots, seed {seed}");
        }
        Command::State { file, json } => {
            let state = load(&file)?.statevector().map_err(|e| e.to_string())?;
            let n = state.num_qubits();
            let amps = state.amplitudes();
            if json {
                let body: Vec<String> = amps
                    .iter()
                    .map(|a| format!("[{},{}]", a.re, a.im))
                    .collect();
                println!("{{\"num_qubits\":{n},\"amplitudes\":[{}]}}", body.join(","));
                return Ok(());
            }
            for (i, a) in amps.iter().enumerate() {
                if a.norm_sqr() < 1e-12 {
                    continue;
                }
                println!(
                    "|{i:0n$b}⟩  {:>+9.6} {:>+9.6}i   p = {:.6}",
                    a.re,
                    a.im,
                    a.norm_sqr()
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }
}
