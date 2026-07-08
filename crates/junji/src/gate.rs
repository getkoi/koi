//! The verification gate. The gate is an executable script in the working
//! folder; its exit code is the verdict. This keeps the driver language- and
//! tooling-agnostic — the script composes whatever `CONTEXT.md`'s verification
//! bar requires (fmt, lint, tests, the correctness oracle).

use crate::domain::GateOutcome;
use anyhow::Result;
use std::path::Path;
use std::process::Stdio;
use tokio::process::Command;

/// Run `bash <gate_script>` in `repo`. Exit 0 ⇒ passed.
pub async fn run(repo: &Path, gate_script: &Path) -> Result<GateOutcome> {
    if !gate_script.exists() {
        return Ok(GateOutcome {
            passed: false,
            code: None,
            output_tail: format!(
                "no gate script at {} — create it (exit 0 ⇒ pass)",
                gate_script.display()
            ),
        });
    }

    let output = Command::new("bash")
        .arg(gate_script)
        .current_dir(repo)
        .stdin(Stdio::null())
        .output()
        .await?;

    let mut combined = String::from_utf8_lossy(&output.stdout).into_owned();
    combined.push_str(&String::from_utf8_lossy(&output.stderr));

    Ok(GateOutcome {
        passed: output.status.success(),
        code: output.status.code(),
        output_tail: tail(&combined, 2000),
    })
}

/// Last `n` characters, char-boundary safe.
fn tail(s: &str, n: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= n {
        s.to_string()
    } else {
        chars[chars.len() - n..].iter().collect()
    }
}
