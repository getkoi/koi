//! `koi board status|move`: one compact JSON object on success (exit 0), `Error: …` on a board
//! error (exit 1), clap's usage error on bad arguments (exit 2).

use std::path::PathBuf;
use std::process::ExitCode;

#[derive(clap::Args, Debug)]
#[command(arg_required_else_help = true)]
pub struct Args {
    #[arg(long, default_value = koi_board::DEFAULT_BOARD)]
    board: PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Subcommand, Debug)]
enum Command {
    /// Show progress, the ordered phase list, the next action, and the full selected phase
    Status,
    /// Select the current phase and record one workflow step per call
    Move {
        /// Verified outcome to record when sealing a phase
        #[arg(long)]
        outcome: Option<String>,
        /// Use only when the run already has human authorization
        #[arg(long)]
        allow_gated: bool,
    },
}

pub fn run(args: &Args) -> ExitCode {
    let result = match &args.command {
        Command::Status => koi_board::status(&args.board),
        Command::Move {
            outcome,
            allow_gated,
        } => koi_board::advance(
            &args.board,
            &koi_board::Move {
                outcome: outcome.as_deref(),
                allow_gated: *allow_gated,
            },
        ),
    };
    match result {
        Ok(value) => {
            println!("{value}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("Error: {e:?}");
            ExitCode::FAILURE
        }
    }
}
