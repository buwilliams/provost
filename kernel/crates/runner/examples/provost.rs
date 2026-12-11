//! The command line `provost`, built beside the runner's tests so that the
//! stand-in agent they start can call Provost's commands as a real agent
//! does: by this program, with the token in its environment. It is the same
//! code as the binary's command line (`provost_cli::run`), and nothing else.

fn main() -> std::process::ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    std::process::ExitCode::from(provost_cli::run(&words))
}
