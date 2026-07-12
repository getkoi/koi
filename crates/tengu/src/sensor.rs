//! Sensors — the checks tengu runs after each iteration to judge the produced
//! code (CONTEXT.md › Sensor). Two kinds are planned; P2 ships the computational
//! one: a deterministic command, exit 0 ⇒ pass. It is the relocated `gate.sh`,
//! generalized from "a script path" to "any `bash -c` command" so a caller can
//! point a sensor at `bash scripts/golden.sh`, `cargo test`, a pipeline, etc.
//!
//! Computational sensors are deterministic. The inferential sensor — the judge —
//! lives in `judge.rs`: its output is *findings*, not a pass/exit code, and its
//! role is to *veto* convergence rather than gate it, so it is modeled separately
//! rather than as a variant here.

use anyhow::Result;
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;

/// Kept tail length for sensor stdout/stderr (char-boundary safe).
pub const OUTPUT_TAIL_CHARS: usize = 2000;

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
    /// Run the command in `repo`. Exit 0 ⇒ passed. Captures only the last
    /// [`OUTPUT_TAIL_CHARS`] of combined stdout+stderr (streaming — never holds
    /// the full output in memory).
    pub async fn sense(&self, repo: &Path) -> Result<SensorOutcome> {
        let mut child = Command::new("bash")
            .arg("-c")
            .arg(&self.command)
            .current_dir(repo)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let tail = Arc::new(Mutex::new(RollingTail::new(OUTPUT_TAIL_CHARS)));

        let t_out = {
            let t = Arc::clone(&tail);
            async move {
                if let Some(out) = stdout {
                    drain_shared(out, &t).await;
                }
            }
        };
        let t_err = {
            let t = Arc::clone(&tail);
            async move {
                if let Some(err) = stderr {
                    drain_shared(err, &t).await;
                }
            }
        };
        tokio::join!(t_out, t_err);

        let status = child.wait().await?;
        let output_tail = match Arc::try_unwrap(tail) {
            Ok(m) => m.into_inner().unwrap().into_string(),
            Err(a) => a.lock().unwrap().buf.clone(),
        };

        Ok(SensorOutcome {
            name: self.name.clone(),
            authoritative: self.authoritative,
            passed: status.success(),
            code: status.code(),
            output_tail,
        })
    }
}

/// Last-N-characters buffer that never grows beyond `cap` Unicode scalars.
struct RollingTail {
    cap: usize,
    buf: String,
}

impl RollingTail {
    fn new(cap: usize) -> Self {
        Self {
            cap,
            buf: String::new(),
        }
    }

    fn push_bytes(&mut self, bytes: &[u8]) {
        self.buf.push_str(&String::from_utf8_lossy(bytes));
        trim_to_chars(&mut self.buf, self.cap);
    }

    fn into_string(self) -> String {
        self.buf
    }
}

async fn drain_shared(mut reader: impl AsyncRead + Unpin, tail: &Mutex<RollingTail>) {
    let mut buf = [0u8; 8192];
    loop {
        match reader.read(&mut buf).await {
            Ok(0) => break,
            Ok(n) => tail.lock().unwrap().push_bytes(&buf[..n]),
            Err(_) => break,
        }
    }
}

/// Keep the last `n` Unicode scalar values of `s`, trimming on a char boundary.
pub fn trim_to_chars(s: &mut String, n: usize) {
    let count = s.chars().count();
    if count <= n {
        return;
    }
    let skip = count - n;
    if let Some((i, _)) = s.char_indices().nth(skip) {
        s.drain(..i);
    }
}

/// Last `n` characters, char-boundary safe (no intermediate `Vec<char>`).
#[cfg(test)]
pub fn tail_chars(s: &str, n: usize) -> String {
    let count = s.chars().count();
    if count <= n {
        return s.to_string();
    }
    s.chars().skip(count - n).collect()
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

    #[test]
    fn tail_chars_keeps_last_n() {
        assert_eq!(tail_chars("abcdef", 3), "def");
        assert_eq!(tail_chars("ab", 5), "ab");
        assert_eq!(tail_chars("日本語テスト", 3), "テスト");
    }

    #[test]
    fn trim_to_chars_in_place() {
        let mut s = String::from("abcdefghij");
        trim_to_chars(&mut s, 4);
        assert_eq!(s, "ghij");
    }

    #[tokio::test]
    async fn exit_zero_passes() {
        let o = sensor("true", true).sense(Path::new(".")).await.unwrap();
        assert!(o.passed);
        assert_eq!(o.code, Some(0));
    }

    #[tokio::test]
    async fn exit_nonzero_fails() {
        let o = sensor("false", true).sense(Path::new(".")).await.unwrap();
        assert!(!o.passed);
    }

    #[tokio::test]
    async fn captures_output_tail() {
        let o = sensor("echo hello", true)
            .sense(Path::new("."))
            .await
            .unwrap();
        assert!(o.output_tail.contains("hello"));
    }

    #[tokio::test]
    async fn caps_huge_output() {
        let o = sensor("python3 -c \"print('x'*50000)\"", true)
            .sense(Path::new("."))
            .await
            .unwrap();
        assert!(o.passed);
        assert!(o.output_tail.chars().count() <= OUTPUT_TAIL_CHARS);
        assert!(o.output_tail.contains('x'));
    }
}
