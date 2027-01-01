//! Dedicated stdio bridge shipped with both VST3s. It has no project,
//! application or generic CLI entry point. One installation serves both.
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    if let Some(flag) = args.next() {
        if flag == "--version" && args.next().is_none() {
            println!("Lada VST3 MCP {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        eprintln!("Usage: lada-vst-mcp [--version]");
        return ExitCode::from(2);
    }
    match edo::mcp::serve_vst() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
