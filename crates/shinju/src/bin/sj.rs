//! Alias for `shinju` — same binary entry point.

use std::process::ExitCode;

fn main() -> ExitCode {
    shinju::cli_main()
}
