mod board;
mod check_package;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(version, about = "Junji tools: package check and JSON board")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check the packaged skill templates and the verbs that quote them.
    CheckPackage {
        /// Repository root that contains skills/junji. Defaults to the checkout containing the working directory.
        #[arg(long)]
        root: Option<PathBuf>,
    },
    /// Inspect a JSON board or move its selected phase one step.
    Board(board::BoardArgs),
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::CheckPackage { root } => {
            check_package::run(root)?;
            println!("junji package check passed");
        }
        Command::Board(args) => println!("{}", board::run(args)?),
    }
    Ok(())
}
