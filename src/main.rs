// Copyright 2026 Metastacks LLC
// SPDX-License-Identifier: Apache-2.0

use clap::Parser;
use std::io::IsTerminal;
use std::process;

use sklz::cli::SklzCli;

fn main() {
    let cli = SklzCli::parse();

    // No subcommand: launch TUI if interactive, print help otherwise
    if cli.command.is_none() {
        if std::io::stdout().is_terminal() {
            let rt = tokio::runtime::Runtime::new().expect("failed to create tokio runtime");
            if let Err(e) = rt.block_on(sklz::tui::run()) {
                eprintln!("TUI error: {:#}", e);
                process::exit(1);
            }
        } else {
            use clap::CommandFactory;
            SklzCli::command().print_help().unwrap();
        }
        return;
    }

    let rt = tokio::runtime::Runtime::new().expect("failed to create tokio runtime");
    if let Err(e) = rt.block_on(sklz::cli::dispatch(cli)) {
        eprintln!("Error: {:#}", e);
        process::exit(1);
    }
}