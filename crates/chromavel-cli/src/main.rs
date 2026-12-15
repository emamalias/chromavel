//! The `chromavel` binary: parses arguments, runs the command, prints the result.

#![forbid(unsafe_code)]

use std::process::ExitCode;

use chromavel_cli::{Cli, run};
use clap::Parser;

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(&cli.command) {
        Ok(report) => {
            #[expect(clippy::print_stdout, reason = "the CLI's output layer")]
            {
                println!("{report}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("chromavel: {error}");
            ExitCode::FAILURE
        }
    }
}
