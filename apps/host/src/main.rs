//! `hesper-host`: Hesper in a terminal, with its checks and lists.

fn main() -> std::process::ExitCode {
    let word = std::env::args().nth(1).unwrap_or_default();
    hesper_host::run(&word, hesper_host::Look::Terminal).unwrap_or_else(|why| {
        eprintln!("{why}");
        std::process::ExitCode::FAILURE
    })
}
