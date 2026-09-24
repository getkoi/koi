//! The reviewed binding between Junji's verification bar and Yokai's executable gate.

use crate::config::RunConfig;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A missing, changed or unusable gate must be reviewed before execution.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Settings(#[from] crate::settings::Error),
    #[error(transparent)]
    Yaml(#[from] serde_yaml::Error),
}

fn read(path: &Path) -> Result<String, Error> {
    std::fs::read_to_string(path).map_err(|source| Error::Io {
        path: path.into(),
        source,
    })
}

/// Exact reviewed inputs. Stored content avoids opaque or version-dependent hashes.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    pub verification_bar: String,
    pub scripts: BTreeMap<String, String>,
}

/// Extract the section only, so unrelated CONTEXT edits do not invalidate a gate.
pub fn verification_bar(context: &str) -> Result<String, Error> {
    let mut lines = context.lines();
    let Some(heading) = lines.find(|line| line.starts_with("## Verification bar")) else {
        return Err(Error::Invalid(
            "CONTEXT.md has no Verification bar — prepare the project with Junji first".into(),
        ));
    };
    let mut bar = format!("{heading}\n");
    for line in lines.take_while(|line| !line.starts_with("## ")) {
        bar.push_str(line);
        bar.push('\n');
    }
    if bar.trim() == heading.trim() {
        return Err(Error::Invalid(
            "CONTEXT.md Verification bar is empty".into(),
        ));
    }
    Ok(bar.trim_end().into())
}

/// Capture the current bar and discovered scripts. Missing or unreadable inputs fail closed.
pub fn capture(cfg: &RunConfig) -> Result<Review, Error> {
    capture_folder(&cfg.working_folder)
}

fn capture_folder(working_folder: &Path) -> Result<Review, Error> {
    let verification_bar = verification_bar(&read(&working_folder.join("CONTEXT.md"))?)?;
    let scripts =
        crate::sensors::discover(&crate::config::project_home_of(working_folder).join("sensors"))
            .map_err(|e| Error::Invalid(format!("cannot discover sensors: {e}")))?;
    if scripts.is_empty() {
        return Err(Error::Invalid(
            "no sensor scripts — run interactive `yokai` to prepare and review the gate".into(),
        ));
    }
    let mut contents = BTreeMap::new();
    for script in scripts {
        contents.insert(format!("{}.sh", script.name), read(&script.path)?);
    }
    Ok(Review {
        verification_bar,
        scripts: contents,
    })
}

/// Durable receipt survives consolidation; changed verification or scripts require another review.
pub fn path(cfg: &RunConfig) -> PathBuf {
    cfg.project_home().join("gate-review.yml")
}

/// Read-only readiness check. Test failures are separate from this preparation check.
pub fn check(cfg: &RunConfig) -> Result<(), Error> {
    check_folder(&cfg.working_folder)
}

/// Recheck the binding during Build and Seal, including edits made within a running phase.
pub fn check_folder(working_folder: &Path) -> Result<(), Error> {
    let current = capture_folder(working_folder)?;
    let receipt = crate::config::project_home_of(working_folder).join("gate-review.yml");
    let saved: Review = serde_yaml::from_str(&read(&receipt)?)?;
    if current != saved {
        return Err(Error::Invalid("verification bar or sensor scripts changed since review — run interactive `yokai` to reconcile the gate".into()));
    }
    Ok(())
}

/// Validate shell syntax without running a check or rewriting a failing sensor.
pub async fn validate(review: &Review) -> Result<(), Error> {
    use std::process::Stdio;
    use tokio::io::AsyncWriteExt;
    for (name, content) in &review.scripts {
        if !valid_name(name) {
            return Err(Error::Invalid(format!("invalid sensor filename: {name}")));
        }
        let mut child = tokio::process::Command::new("bash")
            .args(["-n", "-s"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|source| Error::Io {
                path: PathBuf::from(name),
                source,
            })?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(content.as_bytes())
                .await
                .map_err(|source| Error::Io {
                    path: PathBuf::from(name),
                    source,
                })?;
        }
        let output = child.wait_with_output().await.map_err(|source| Error::Io {
            path: PathBuf::from(name),
            source,
        })?;
        if !output.status.success() {
            return Err(Error::Invalid(format!(
                "unusable sensor {name}: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }
    }
    if review.scripts.is_empty() {
        return Err(Error::Invalid(
            "gate must contain at least one sensor".into(),
        ));
    }
    Ok(())
}

/// Sensor names are direct visible `.sh` children; proposals cannot escape the sensor directory.
pub fn valid_name(name: &str) -> bool {
    !name.starts_with('.')
        && name.ends_with(".sh")
        && name.len() > 3
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
}

/// Save only after the caller obtains human review of these exact contents.
pub fn record(cfg: &RunConfig, reviewed: &Review) -> Result<(), Error> {
    if capture(cfg)? != *reviewed {
        return Err(Error::Invalid(
            "gate changed during review — review again".into(),
        ));
    }
    crate::settings::write(&path(cfg), &serde_yaml::to_value(reviewed)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, RunConfig) {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = RunConfig::for_tests("claude");
        cfg.repo = dir.path().into();
        cfg.working_folder = dir.path().join(".koi/run");
        std::fs::create_dir_all(&cfg.working_folder).unwrap();
        std::fs::create_dir_all(cfg.sensors_dir()).unwrap();
        std::fs::write(
            cfg.context_path(),
            "# Context\n## Verification bar\n- bash check.sh\n## Standing overrides\nKeep me\n",
        )
        .unwrap();
        std::fs::write(cfg.sensors_dir().join("10-test.sh"), "exit 1\n").unwrap();
        (dir, cfg)
    }

    #[tokio::test]
    async fn reviewed_failing_check_is_preserved_and_changes_invalidate_review() {
        let (_dir, cfg) = fixture();
        let reviewed = capture(&cfg).unwrap();
        validate(&reviewed).await.unwrap();
        record(&cfg, &reviewed).unwrap();
        check(&cfg).unwrap();
        assert!(
            !crate::sensors::run(&cfg.repo, &cfg.sensors_dir(), None)
                .await
                .unwrap()
                .passed
        );
        std::fs::write(cfg.sensors_dir().join("10-test.sh"), "exit 0\n").unwrap();
        assert!(check(&cfg).is_err());
    }

    #[test]
    fn changed_bar_requires_reconciliation_but_other_sections_do_not() {
        let (_dir, cfg) = fixture();
        record(&cfg, &capture(&cfg).unwrap()).unwrap();
        let text = std::fs::read_to_string(cfg.context_path()).unwrap();
        std::fs::write(
            cfg.context_path(),
            text.replace("Keep me", "Updated directive"),
        )
        .unwrap();
        check(&cfg).unwrap();
        std::fs::write(cfg.context_path(), text.replace("check.sh", "new-check.sh")).unwrap();
        assert!(check(&cfg).is_err());
    }

    #[tokio::test]
    async fn malformed_shell_is_unusable() {
        let review = Review {
            verification_bar: "test".into(),
            scripts: BTreeMap::from([("test.sh".into(), "if\n".into())]),
        };
        assert!(validate(&review).await.is_err());
        assert!(!valid_name("../escape.sh"));
    }
}
