//! The verification gate as a folder of atomic sensors (ADR-0029).
//!
//! Each `.koi/sensors/*.sh` script is one concern; exit 0 ⇒ pass. The driver
//! runs them in filename order, fail-fast. The aggregate verdict is the gate —
//! green iff every discovered script passes. Language- and tooling-agnostic:
//! scripts compose whatever `CONTEXT.md`'s verification bar requires.

use crate::domain::GateOutcome;
use anyhow::Result;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;

/// Kept tail length for sensor stdout/stderr (char-boundary safe).
const OUTPUT_TAIL_CHARS: usize = 2000;

/// Directory name under the project home.
pub const SENSORS_DIR_NAME: &str = "sensors";

/// One discovered sensor script.
#[derive(Debug, Clone)]
pub struct SensorScript {
    /// Absolute or project-relative path to the `.sh` file.
    pub path: PathBuf,
    /// Filename stem — sensor name in the TUI (e.g. `npm-test` from `npm-test.sh`).
    pub name: String,
}

/// List `*.sh` files under `sensors_dir`, sorted by filename. Non-files and
/// non-`.sh` entries are ignored. Missing directory ⇒ empty vec.
pub fn discover(sensors_dir: &Path) -> Result<Vec<SensorScript>> {
    if !sensors_dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut scripts = Vec::new();
    for entry in std::fs::read_dir(sensors_dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.ends_with(".sh") || name.starts_with('.') {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(name)
            .to_string();
        scripts.push(SensorScript { path, name: stem });
    }
    scripts.sort_by(|a, b| a.path.file_name().cmp(&b.path.file_name()));
    Ok(scripts)
}

/// True when at least one `*.sh` is present.
pub fn has_sensors(sensors_dir: &Path) -> bool {
    discover(sensors_dir)
        .map(|s| !s.is_empty())
        .unwrap_or(false)
}

/// Run all sensors under `sensors_dir` in `repo`, fail-fast. Exit 0 on each ⇒ passed.
/// `timeout` caps each script (default: [`tori::DEFAULT_SENSOR_TIMEOUT`]).
pub async fn run(
    repo: &Path,
    sensors_dir: &Path,
    timeout: Option<std::time::Duration>,
) -> Result<GateOutcome> {
    let scripts = discover(sensors_dir)?;
    if scripts.is_empty() {
        // Running without checks is a reviewed choice (`gate_review::check`), verified
        // before every phase; here an empty set has nothing to fail.
        return Ok(GateOutcome {
            passed: true,
            code: Some(0),
            output_tail: format!(
                "no checks at {}: this project runs without sensor scripts",
                sensors_dir.display()
            ),
            failed_sensor: None,
        });
    }

    let mut combined_tail = String::new();
    for script in &scripts {
        let outcome = run_one(repo, &script.path, timeout).await?;
        if !combined_tail.is_empty() {
            combined_tail.push('\n');
        }
        combined_tail.push_str(&format!("── {} ──\n", script.name));
        combined_tail.push_str(&outcome.output_tail);
        trim_to_chars(&mut combined_tail, OUTPUT_TAIL_CHARS);

        if !outcome.passed {
            return Ok(GateOutcome {
                passed: false,
                code: outcome.code,
                output_tail: combined_tail,
                failed_sensor: Some(script.name.clone()),
            });
        }
    }

    Ok(GateOutcome {
        passed: true,
        code: Some(0),
        output_tail: combined_tail,
        failed_sensor: None,
    })
}

/// Run a single sensor script with `bash`.
pub async fn run_one(
    repo: &Path,
    script: &Path,
    timeout: Option<std::time::Duration>,
) -> Result<GateOutcome> {
    use tori::DEFAULT_SENSOR_TIMEOUT;
    let budget = timeout.unwrap_or(DEFAULT_SENSOR_TIMEOUT);
    let mut child = Command::new("bash")
        .arg(script)
        .current_dir(repo)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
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
    let wait = async {
        tokio::join!(t_out, t_err);
        child.wait().await
    };

    let status = match tokio::time::timeout(budget, wait).await {
        Ok(Ok(status)) => status,
        Ok(Err(e)) => return Err(e.into()),
        Err(_) => {
            let _ = child.start_kill();
            let _ = child.wait().await;
            let mut output_tail = match Arc::try_unwrap(tail) {
                Ok(m) => m.into_inner().unwrap().into_string(),
                Err(a) => a.lock().unwrap().buf.clone(),
            };
            if !output_tail.is_empty() {
                output_tail.push('\n');
            }
            output_tail.push_str(&format!(
                "sensor timed out after {}s — process killed",
                budget.as_secs()
            ));
            return Ok(GateOutcome {
                passed: false,
                code: None,
                output_tail,
                failed_sensor: None,
            });
        }
    };

    let output_tail = match Arc::try_unwrap(tail) {
        Ok(m) => m.into_inner().unwrap().into_string(),
        Err(a) => a.lock().unwrap().buf.clone(),
    };

    Ok(GateOutcome {
        passed: status.success(),
        code: status.code(),
        output_tail,
        failed_sensor: None,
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
    use tempfile::tempdir;

    #[test]
    fn trim_keeps_last_n() {
        let mut s = String::from("abcdefghij");
        trim_to_chars(&mut s, 4);
        assert_eq!(s, "ghij");
    }

    #[test]
    fn discover_sorts_and_filters() {
        let dir = tempdir().unwrap();
        let sensors = dir.path().join("sensors");
        std::fs::create_dir_all(&sensors).unwrap();
        std::fs::write(sensors.join("20-b.sh"), "#!/usr/bin/env bash\nexit 0\n").unwrap();
        std::fs::write(sensors.join("10-a.sh"), "#!/usr/bin/env bash\nexit 0\n").unwrap();
        std::fs::write(sensors.join("readme.txt"), "nope").unwrap();
        std::fs::write(sensors.join(".hidden.sh"), "#!/usr/bin/env bash\nexit 0\n").unwrap();

        let found = discover(&sensors).unwrap();
        assert_eq!(
            found.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            vec!["10-a", "20-b"]
        );
    }

    #[tokio::test]
    async fn run_fail_fast_names_sensor() {
        let dir = tempdir().unwrap();
        let sensors = dir.path().join("sensors");
        std::fs::create_dir_all(&sensors).unwrap();
        std::fs::write(sensors.join("01-ok.sh"), "#!/usr/bin/env bash\nexit 0\n").unwrap();
        std::fs::write(sensors.join("02-bad.sh"), "#!/usr/bin/env bash\nexit 1\n").unwrap();
        std::fs::write(sensors.join("03-skip.sh"), "#!/usr/bin/env bash\nexit 0\n").unwrap();

        let o = run(dir.path(), &sensors, None).await.unwrap();
        assert!(!o.passed);
        assert_eq!(o.failed_sensor.as_deref(), Some("02-bad"));
    }

    #[tokio::test]
    async fn run_all_green() {
        let dir = tempdir().unwrap();
        let sensors = dir.path().join("sensors");
        std::fs::create_dir_all(&sensors).unwrap();
        std::fs::write(
            sensors.join("a.sh"),
            "#!/usr/bin/env bash\necho ok\nexit 0\n",
        )
        .unwrap();

        let o = run(dir.path(), &sensors, None).await.unwrap();
        assert!(o.passed);
        assert!(o.failed_sensor.is_none());
    }
}
