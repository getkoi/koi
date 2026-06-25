//! The run ledger — append-only JSONL, one object per phase run.

use crate::domain::RunRecord;
use anyhow::{Context, Result};
use std::io::Write;
use std::path::Path;

pub fn append(ledger_path: &Path, rec: &RunRecord) -> Result<()> {
    if let Some(parent) = ledger_path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    let line = serde_json::to_string(rec)?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(ledger_path)
        .with_context(|| format!("opening ledger {}", ledger_path.display()))?;
    writeln!(f, "{line}")?;
    Ok(())
}

pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
