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

/// Exact inputs shown to the human; full contents are never persisted in new metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
/// An empty script set is a valid gate only once a human reviewed it as such
/// ([`check_folder`]): the project then runs without checks, on the judge alone.
pub fn capture(cfg: &RunConfig) -> Result<Review, Error> {
    capture_folder(&cfg.working_folder)
}

fn capture_folder(working_folder: &Path) -> Result<Review, Error> {
    let verification_bar = verification_bar(&read(&working_folder.join("CONTEXT.md"))?)?;
    let scripts =
        crate::sensors::discover(&crate::config::project_home_of(working_folder).join("sensors"))
            .map_err(|e| Error::Invalid(format!("cannot discover sensors: {e}")))?;
    let mut contents = BTreeMap::new();
    for script in scripts {
        contents.insert(format!("{}.sh", script.name), read(&script.path)?);
    }
    Ok(Review {
        verification_bar,
        scripts: contents,
    })
}

/// Compact, versioned binding stored under `gate_review` in durable Yokai settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metadata {
    pub version: u8,
    pub bar_sha256: String,
    pub scripts: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment_sha256: Option<String>,
}

pub(crate) fn fingerprint(text: &str) -> String {
    sha256_hex(text.as_bytes())
}

/// Lowercase hex sha256 of `bytes`.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

impl Review {
    pub fn metadata(&self) -> Metadata {
        Metadata {
            version: 1,
            environment_sha256: None,
            bar_sha256: fingerprint(&self.verification_bar),
            scripts: self
                .scripts
                .iter()
                .map(|(name, body)| (name.clone(), fingerprint(body)))
                .collect(),
        }
    }
}

/// True when the reviewed gate is "no checks": no sensor scripts, by a saved human choice.
pub fn runs_without_checks(cfg: &RunConfig) -> bool {
    capture(cfg).is_ok_and(|review| review.scripts.is_empty()) && check(cfg).is_ok()
}

/// Durable settings contain fingerprints, not duplicate script bodies.
pub fn path(cfg: &RunConfig) -> PathBuf {
    crate::settings::durable_path(&cfg.working_folder)
}

pub fn legacy_path(cfg: &RunConfig) -> PathBuf {
    cfg.project_home().join("gate-review.yml")
}

/// Read-only readiness check. Test failures are separate from this preparation check.
pub fn check(cfg: &RunConfig) -> Result<(), Error> {
    check_folder(&cfg.working_folder)?;
    let value = crate::settings::read(&path(cfg))?.unwrap_or_default();
    let saved: Metadata = serde_yaml::from_value(value["gate_review"].clone())?;
    if saved.environment_sha256.as_deref() != Some(environment_fingerprint(cfg)?.as_str()) {
        return Err(Error::Invalid("execution environment needs smoke checks and review — open preparation with `yokai`; existing scripts can be reused".into()));
    }
    Ok(())
}

/// Bind approval to the selected environment and repository-owned environment inputs.
/// The same identity is computed outside and inside a sandbox; `--host` changes it.
pub fn environment_fingerprint(cfg: &RunConfig) -> Result<String, Error> {
    let mut parts = vec![if cfg.sandbox.enabled {
        format!(
            "sandbox:{:?}:{}",
            cfg.sandbox.backend,
            cfg.sandbox.resolved_image()
        )
    } else {
        "host".into()
    }];
    if cfg.sandbox.enabled {
        for name in [
            crate::config::SANDBOX_DOCKERFILE_NAME,
            crate::config::SETUP_SCRIPT_NAME,
        ] {
            let file = cfg.project_home().join(name);
            match std::fs::read_to_string(&file) {
                Ok(text) => parts.push(format!("{name}:{}", fingerprint(&text))),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    parts.push(format!("{name}:missing"))
                }
                Err(source) => return Err(Error::Io { path: file, source }),
            }
        }
    }
    Ok(fingerprint(&parts.join("\n")))
}

/// Recheck the binding during Build and Seal, including edits made within a running phase.
pub fn check_folder(working_folder: &Path) -> Result<(), Error> {
    let current = capture_folder(working_folder)?.metadata();
    let config = crate::settings::durable_path(working_folder);
    let value = crate::settings::read(&config)?.unwrap_or_default();
    let Some(metadata) = value.get("gate_review") else {
        if current.scripts.is_empty() {
            return Err(Error::Invalid(
                "no sensor scripts — run interactive `yokai` to add checks or choose to run without them".into(),
            ));
        }
        return Err(Error::Invalid("gate review missing from .koi/yokai.yml — run interactive `yokai` (legacy receipts require migration)".into()));
    };
    let saved: Metadata = serde_yaml::from_value(metadata.clone())?;
    if !matches!(saved.version, 1 | 2)
        || current.bar_sha256 != saved.bar_sha256
        || current.scripts != saved.scripts
    {
        return Err(Error::Invalid("verification bar or sensor scripts changed since review — run interactive `yokai` to reconcile the gate".into()));
    }
    Ok(())
}

/// Explicit migration only: a legacy receipt must still describe the exact current gate.
/// Preserve conflicting or stale receipts for interactive reconciliation.
pub fn migrate_legacy(cfg: &RunConfig) -> Result<bool, Error> {
    let old = legacy_path(cfg);
    match std::fs::symlink_metadata(&old) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(source) => return Err(Error::Io { path: old, source }),
        Ok(_) => {}
    }
    let saved: Review = serde_yaml::from_str(&read(&old)?)?;
    if capture(cfg)? != saved {
        return Err(Error::Invalid(
            "legacy gate review is stale; review current checks with `yokai` — nothing migrated"
                .into(),
        ));
    }
    if let Some(value) = crate::settings::read(&path(cfg))? {
        if let Some(existing) = value.get("gate_review") {
            let metadata: Metadata = serde_yaml::from_value(existing.clone())?;
            if metadata != saved.metadata() {
                return Err(Error::Invalid(
                    "legacy and current gate reviews conflict; reconcile with `yokai`".into(),
                ));
            }
        }
    }
    // Old receipts prove content review, but cannot prove which environment was smoked.
    let path = path(cfg);
    let mut value =
        crate::settings::read(&path)?.unwrap_or(serde_yaml::Value::Mapping(Default::default()));
    value["gate_review"] = serde_yaml::to_value(saved.metadata())?;
    crate::settings::write(&path, &value)?;
    std::fs::remove_file(&old).map_err(|source| Error::Io { path: old, source })?;
    Ok(true)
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
    let path = path(cfg);
    let mut value =
        crate::settings::read(&path)?.unwrap_or(serde_yaml::Value::Mapping(Default::default()));
    value["gate_review"] = serde_yaml::to_value(Metadata {
        version: 2,
        environment_sha256: Some(environment_fingerprint(cfg)?),
        ..reviewed.metadata()
    })?;
    crate::settings::validate(&path, &value)?;
    crate::settings::write(&path, &value)?;
    let old = legacy_path(cfg);
    match std::fs::remove_file(&old) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(source) => return Err(Error::Io { path: old, source }),
    }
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
    #[test]
    fn compact_metadata_preserves_settings_without_duplicate_scripts() {
        let (_dir, cfg) = fixture();
        std::fs::write(
            path(&cfg),
            "build: {guides: [docs/style.md]}\nsensor_timeout_secs: 42\n",
        )
        .unwrap();
        record(&cfg, &capture(&cfg).unwrap()).unwrap();
        let value = crate::settings::read(&path(&cfg)).unwrap().unwrap();
        assert_eq!(value["sensor_timeout_secs"], 42);
        assert_eq!(value["build"]["guides"][0], "docs/style.md");
        assert_eq!(
            value["gate_review"]["scripts"]["10-test.sh"]
                .as_str()
                .unwrap()
                .len(),
            64
        );
        assert!(!std::fs::read_to_string(path(&cfg))
            .unwrap()
            .contains("exit 1"));
        assert!(!legacy_path(&cfg).exists());
        check(&cfg).unwrap();
    }

    #[test]
    fn legacy_migration_requires_an_exact_match_and_is_repeatable() {
        let (_dir, cfg) = fixture();
        let review = capture(&cfg).unwrap();
        let old = serde_yaml::to_string(&review).unwrap();
        std::fs::write(legacy_path(&cfg), &old).unwrap();
        std::fs::write(cfg.sensors_dir().join("10-test.sh"), "exit 0\n").unwrap();
        assert!(migrate_legacy(&cfg).is_err());
        assert_eq!(std::fs::read_to_string(legacy_path(&cfg)).unwrap(), old);
        assert!(!path(&cfg).exists());
        std::fs::write(cfg.sensors_dir().join("10-test.sh"), "exit 1\n").unwrap();
        assert!(migrate_legacy(&cfg).unwrap());
        assert!(!legacy_path(&cfg).exists());
        assert!(!migrate_legacy(&cfg).unwrap());
        check_folder(&cfg.working_folder).unwrap();
        assert!(check(&cfg)
            .unwrap_err()
            .to_string()
            .contains("environment needs smoke"));
    }
}
