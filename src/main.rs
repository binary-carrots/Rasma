use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let outcome = rasma::cli::run(std::env::args_os());
    // There is nobody left to tell if writing fails, for example because the
    // output was piped into `head`.
    if !outcome.out.is_empty() {
        let _ = writeln!(std::io::stdout(), "{}", outcome.out);
    }
    if !outcome.err.is_empty() {
        let _ = writeln!(std::io::stderr(), "{}", outcome.err);
    }
    ExitCode::from(outcome.exit)
}
