//! Interactive y/N on a TTY.

use anyhow::{bail, Result};
use std::io::{self, BufRead, IsTerminal, Write};

pub fn confirm(prompt: &str) -> Result<bool> {
    let stdin = io::stdin();
    if !stdin.is_terminal() {
        bail!("pass --yes to continue without a TTY");
    }
    eprint!("{prompt}");
    io::stderr().flush()?;
    let mut line = String::new();
    stdin.lock().read_line(&mut line)?;
    let t = line.trim();
    Ok(t.eq_ignore_ascii_case("y") || t.eq_ignore_ascii_case("yes"))
}
