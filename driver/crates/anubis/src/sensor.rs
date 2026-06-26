//! Sensors — the checks anubis runs after each iteration to judge the produced
//! code (CONTEXT.md › Sensor). Two kinds are planned; P2 ships the computational
//! one: a deterministic command, exit 0 ⇒ pass. It is the relocated `gate.sh`,
//! generalized from "a script path" to "any `bash -c` command" so a caller can
//! point a sensor at `bash scripts/golden.sh`, `cargo test`, a pipeline, etc.
//!
//! `Sensor` is an enum with a single variant today; the inferential judge (P3)
//! becomes a second variant, so the loop's `Vec<Sensor>` surface stays stable.

use anyhow::Result;
use std::path::Path;
use std::process::Stdio;
use tokio::process::Command;

/// A check anubis can run. One variant today; P3 adds `Inferential` (the judge).
#[derive(Debug, Clone)]
pub enum Sensor {
    /// A deterministic command; exit 0 ⇒ pass. The relocated, generalized gate.
    Computational(ComputationalSensor),
}

/// A deterministic sensor: a shell command run via `bash -c` in the repo.
#[derive(Debug, Clone)]
pub struct ComputationalSensor {
    /// Display name (the CLI uses the command string itself).
    pub name: String,
    /// The command, run as `bash -c <command>` with `cwd = repo`.
    pub command: String,
    /// Whether this sensor gates convergence. Computational sensors may be either
    /// authoritative or advisory; the judge (P3) is always advisory.
    pub authoritative: bool,
}

/// The result of running one sensor. `authoritative` is copied from the sensor
/// so convergence is a pure function over a slice of outcomes.
#[derive(Debug, Clone)]
pub struct SensorOutcome {
    pub name: String,
    pub authoritative: bool,
    pub passed: bool,
    pub code: Option<i32>,
    pub output_tail: String,
}

impl ComputationalSensor {
    /// Run the command in `repo`. Exit 0 ⇒ passed. Captures the tail of combined
    /// stdout+stderr for the feedback thread.
    pub async fn sense(&self, repo: &Path) -> Result<SensorOutcome> {
        let output = Command::new("bash")
            .arg("-c")
            .arg(&self.command)
            .current_dir(repo)
            .stdin(Stdio::null())
            .output()
            .await?;

        let mut combined = String::from_utf8_lossy(&output.stdout).into_owned();
        combined.push_str(&String::from_utf8_lossy(&output.stderr));

        Ok(SensorOutcome {
            name: self.name.clone(),
            authoritative: self.authoritative,
            passed: output.status.success(),
            code: output.status.code(),
            output_tail: tail(&combined, 2000),
        })
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sensor(command: &str, authoritative: bool) -> ComputationalSensor {
        ComputationalSensor {
            name: command.into(),
            command: command.into(),
            authoritative,
        }
    }

    #[tokio::test]
    async fn passes_on_exit_zero() {
        let o = sensor("exit 0", true).sense(Path::new(".")).await.unwrap();
        assert!(o.passed);
        assert_eq!(o.code, Some(0));
        assert!(o.authoritative);
    }

    #[tokio::test]
    async fn reports_nonzero_code() {
        let o = sensor("exit 3", false).sense(Path::new(".")).await.unwrap();
        assert!(!o.passed);
        assert_eq!(o.code, Some(3));
        assert!(!o.authoritative);
    }

    #[tokio::test]
    async fn captures_output_tail() {
        let o = sensor("echo hello; exit 1", true)
            .sense(Path::new("."))
            .await
            .unwrap();
        assert!(o.output_tail.contains("hello"));
    }

    #[test]
    fn tail_is_char_boundary_safe() {
        let s = "é".repeat(10);
        assert_eq!(tail(&s, 3).chars().count(), 3);
    }
}
