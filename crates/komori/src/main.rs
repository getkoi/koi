//! komori — watch unresolved review threads and drive one turn each.

use anyhow::Result;
use clap::Parser;

#[derive(Parser, Debug)]
#[command(
    name = "komori",
    version,
    about = "Watch unresolved review threads and drive one turn each"
)]
struct Cli {}

fn main() -> Result<()> {
    let _cli = Cli::parse();
    Ok(())
}
