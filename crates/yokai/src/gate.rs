//! The verification gate. The gate is an executable script in the working
//! folder; its exit code is the verdict. This keeps the driver language- and
//! tooling-agnostic — the script composes whatever `CONTEXT.md`'s verification
//! bar requires (fmt, lint, tests, the correctness oracle).

use crate::domain::GateOutcome;
use anyhow::Result;
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;

/// Kept tail length for gate stdout/stderr (char-boundary safe).
const OUTPUT_TAIL_CHARS: usize = 2000;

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

    let mut child = Command::new("bash")
        .arg(gate_script)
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

    Ok(GateOutcome {
        passed: status.success(),
        code: status.code(),
        output_tail,
    })
}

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

fn trim_to_chars(s: &mut String, n: usize) {
    let count = s.chars().count();
    if count <= n {
        return;
    }
    let skip = count - n;
    if let Some((i, _)) = s.char_indices().nth(skip) {
        s.drain(..i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_keeps_last_n() {
        let mut s = String::from("abcdefghij");
        trim_to_chars(&mut s, 4);
        assert_eq!(s, "ghij");
    }
}
