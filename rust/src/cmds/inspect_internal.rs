//! `btrfs-rs inspect-internal`, see `cmds/inspect.c`.

use clap::{Args as ClapArgs, Subcommand};

use super::{inspect_dump_super, inspect_dump_tree, Result};

#[derive(ClapArgs)]
pub struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Dump superblock from a device in a textual form
    DumpSuper(inspect_dump_super::Args),
    /// Dump tree in a textual form
    DumpTree(inspect_dump_tree::Args),
}

pub fn run(args: Args) -> Result {
    match args.command {
        Command::DumpSuper(args) => inspect_dump_super::run(args),
        Command::DumpTree(args) => inspect_dump_tree::run(args),
    }
}
