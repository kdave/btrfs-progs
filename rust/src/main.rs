mod cmds;
mod messages;
mod print_tree;
mod util;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// Same command and subcommand layout as `btrfs`.
#[derive(Parser)]
#[command(
    name = "btrfs-rs",
    version,
    about = "Experimental Rust implementation of btrfs-progs",
    infer_subcommands = true,
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Query various internal information
    InspectInternal(cmds::inspect_internal::Args),
}

fn clap_exit(e: clap::Error) -> ExitCode {
    let _ = e.print();
    // Usage errors exit with 1 like `btrfs`, help and version with 0
    ExitCode::from(if e.use_stderr() { 1 } else { 0 })
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => return clap_exit(e),
    };

    let result = match cli.command {
        Command::InspectInternal(args) => cmds::inspect_internal::run(args),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(cmds::Failed) => ExitCode::FAILURE,
    }
}
