//! Lossless configuration layering and explicit, recoverable legacy migration.

use serde_yaml::{Mapping, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

/// A configuration operation failed; original files are never replaced with defaults.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path}: {source}")]
    Yaml {
        path: PathBuf,
        source: serde_yaml::Error,
    },
    #[error("{0}")]
    Invalid(String),
}

fn io(path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        path: path.into(),
        source,
    }
}

/// Durable settings shared by all efforts in this project home.
pub fn durable_path(working_folder: &Path) -> PathBuf {
    crate::config::project_home_of(working_folder).join("yokai.yml")
}

/// Read a YAML mapping. Only NotFound means absent; unreadable/empty files are errors.
pub fn read(path: &Path) -> Result<Option<Value>, Error> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return match std::fs::symlink_metadata(path) {
                Ok(_) => Err(io(path, e)),
                Err(missing) if missing.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(other) => Err(io(path, other)),
            };
        }
        Err(e) => return Err(io(path, e)),
    };
    let value: Value = serde_yaml::from_str(&text).map_err(|source| Error::Yaml {
        path: path.into(),
        source,
    })?;
    if !value.is_mapping() {
        return Err(Error::Invalid(format!(
            "{} must contain a YAML mapping (use {{}} for defaults)",
            path.display()
        )));
    }
    Ok(Some(value))
}

/// Recursively merge mappings; lists/scalars replace, and explicit null clears a value.
pub fn merge(base: &mut Value, overlay: Value) {
    match (base, overlay) {
        (Value::Mapping(base), Value::Mapping(overlay)) => {
            for (key, value) in overlay {
                merge(base.entry(key).or_insert(Value::Null), value);
            }
        }
        (base, overlay) => *base = overlay,
    }
}

/// Validate partial settings without dropping fields during a save.
pub fn validate(path: &Path, value: &Value) -> Result<(), Error> {
    serde_yaml::from_value::<crate::config::ProjectConfig>(value.clone()).map_err(|source| {
        Error::Yaml {
            path: path.into(),
            source,
        }
    })?;
    Ok(())
}

/// Existing legacy files that need explicit migration before runtime resolution.
pub fn legacy_paths(working_folder: &Path) -> Result<Vec<PathBuf>, Error> {
    let paths = [
        working_folder.join("config.yml"),
        crate::config::project_home_of(working_folder).join("sandbox.yml"),
    ];
    let mut found = Vec::new();
    for path in paths {
        match std::fs::symlink_metadata(&path) {
            Ok(_) => found.push(path),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(io(&path, e)),
        }
    }
    Ok(found)
}

/// Load durable settings followed by optional effort overrides, without writing anything.
pub fn load(working_folder: &Path) -> Result<Value, Error> {
    if !legacy_paths(working_folder)?.is_empty() {
        return Err(Error::Invalid("legacy configuration found — run `yokai migrate`; conflicts require explicit resolution".into()));
    }
    let durable = durable_path(working_folder);
    let effort = working_folder.join("yokai.yml");
    let mut value = Value::Mapping(Mapping::new());
    let paths = std::iter::once(&durable).chain((durable != effort).then_some(&effort));
    for path in paths {
        if let Some(layer) = read(path)? {
            validate(path, &layer)?;
            if path == &effort && durable != effort && layer.get("gate_review").is_some() {
                return Err(Error::Invalid(
                    "gate_review belongs in durable .koi/yokai.yml, not effort overrides".into(),
                ));
            }
            if path == &durable && durable != effort && layer.get("phases").is_some() {
                return Err(Error::Invalid(
                    "phase overrides belong in .koi/run/yokai.yml, not durable settings".into(),
                ));
            }
            merge(&mut value, layer);
        }
    }
    Ok(value)
}

/// Drop a leftover `swarm:` block, the removed `permission:` key (ADR-0066) and
/// `phases.*.strategy` the next time a file is saved.
fn omit_retired_execution_fields(value: &mut Value) {
    let Some(map) = value.as_mapping_mut() else {
        return;
    };
    map.remove(Value::String("swarm".into()));
    map.remove(Value::String("permission".into()));
    let Some(phases) = map
        .get_mut(Value::String("phases".into()))
        .and_then(Value::as_mapping_mut)
    else {
        return;
    };
    for phase in phases.values_mut() {
        if let Some(phase) = phase.as_mapping_mut() {
            phase.remove(Value::String("strategy".into()));
        }
    }
}

/// Atomically replace one validated mapping, retaining all unedited YAML values.
pub fn write(path: &Path, value: &Value) -> Result<(), Error> {
    let mut value = value.clone();
    omit_retired_execution_fields(&mut value);
    let text = serde_yaml::to_string(&value).map_err(|source| Error::Yaml {
        path: path.into(),
        source,
    })?;
    let parent = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| io(parent, e))?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent).map_err(|e| io(parent, e))?;
    tmp.write_all(text.as_bytes()).map_err(|e| io(path, e))?;
    tmp.as_file().sync_all().map_err(|e| io(path, e))?;
    tmp.persist(path).map_err(|e| io(path, e.error))?;
    Ok(())
}

/// Explicit precedence selected by the user when legacy and new values conflict.
#[derive(Clone, Copy, Debug)]
pub enum Preference {
    Legacy,
    New,
}

fn conflicts(old: &Value, new: &Value, prefix: &str, found: &mut Vec<String>) {
    if let (Value::Mapping(old), Value::Mapping(new)) = (old, new) {
        for (key, value) in old {
            if let Some(other) = new.get(key) {
                let key = key.as_str().unwrap_or("?");
                let path = if prefix.is_empty() {
                    key.into()
                } else {
                    format!("{prefix}.{key}")
                };
                conflicts(value, other, &path, found);
            }
        }
    } else if old != new {
        found.push(prefix.into());
    }
}

/// Migrate legacy settings into durable Yokai configuration. Validate before writing,
/// retain byte-for-byte `.legacy` originals, and never modify method documents or sensors.
pub fn migrate(
    working_folder: &Path,
    preference: Option<Preference>,
) -> Result<Vec<String>, Error> {
    let legacy = legacy_paths(working_folder)?;
    if legacy.is_empty() {
        load(working_folder)?;
        return Ok(Vec::new());
    }
    let durable_path = durable_path(working_folder);
    let effort_path = working_folder.join("yokai.yml");
    let mut old = Value::Mapping(Mapping::new());
    for path in &legacy {
        if let Some(value) = read(path)? {
            if path.file_name().is_some_and(|n| n == "sandbox.yml") {
                serde_yaml::from_value::<crate::config::SandboxFileConfig>(value.clone()).map_err(
                    |source| Error::Yaml {
                        path: path.clone(),
                        source,
                    },
                )?;
                old["sandbox"] = value;
            } else {
                validate(path, &value)?;
                merge(&mut old, value);
            }
        }
    }
    let mut durable = read(&durable_path)?.unwrap_or(Value::Mapping(Mapping::new()));
    let mut effort = if effort_path != durable_path {
        read(&effort_path)?
    } else {
        None
    };
    validate(&durable_path, &durable)?;
    if durable_path != effort_path && durable.get("phases").is_some() {
        return Err(Error::Invalid(
            "move phase overrides to .koi/run/yokai.yml before migrating".into(),
        ));
    }
    if let Some(effort) = &effort {
        validate(&effort_path, effort)?;
    }
    let mut found = Vec::new();
    conflicts(&old, &durable, "durable", &mut found);
    if let Some(effort) = &effort {
        conflicts(&old, effort, "effort", &mut found);
    }
    if !found.is_empty() && preference.is_none() {
        return Err(Error::Invalid(format!("migration conflicts: {} — reconcile the files or run `yokai migrate --prefer legacy|new`", found.join(", "))));
    }
    match preference {
        Some(Preference::Legacy) => {
            // Patch only colliding effort fields so a legacy choice is effective at runtime.
            if let Some(effort) = &mut effort {
                replace_conflicts(effort, &old);
            }
            merge(&mut durable, old);
        }
        _ => {
            merge(&mut old, durable);
            durable = old;
        }
    }
    validate(&durable_path, &durable)?;
    // Check all backup destinations before any mutation, including interrupted retries.
    let mut originals = Vec::new();
    for path in &legacy {
        let bytes = std::fs::read(path).map_err(|e| io(path, e))?;
        let backup = path.with_extension("yml.legacy");
        match std::fs::read(&backup) {
            Ok(previous) if previous != bytes => {
                return Err(Error::Invalid(format!(
                    "{} contains a different original; preserve it elsewhere before retrying",
                    backup.display()
                )))
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(io(&backup, e)),
        }
        originals.push((path, backup, bytes));
    }
    for (_, backup, bytes) in &originals {
        std::fs::write(backup, bytes).map_err(|e| io(backup, e))?;
    }
    write(&durable_path, &durable)?;
    if let Some(effort) = effort {
        write(&effort_path, &effort)?;
    }
    for (path, _, _) in originals {
        std::fs::remove_file(path).map_err(|e| io(path, e))?;
    }
    Ok(found)
}

fn replace_conflicts(target: &mut Value, source: &Value) {
    if let (Value::Mapping(target), Value::Mapping(source)) = (&mut *target, source) {
        for (key, value) in target {
            if let Some(old) = source.get(key) {
                replace_conflicts(value, old);
            }
        }
    } else {
        *target = source.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let run = dir.path().join(".koi/run");
        std::fs::create_dir_all(&run).unwrap();
        (dir, run)
    }

    fn put(path: &Path, text: &str) {
        std::fs::write(path, text).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn dangling_settings_link_is_unreadable_not_missing() {
        let (_dir, run) = fixture();
        let path = durable_path(&run);
        std::os::unix::fs::symlink("missing.yml", &path).unwrap();
        assert!(matches!(read(&path), Err(Error::Io { .. })));
        assert!(load(&run).is_err());
        assert!(path.symlink_metadata().unwrap().file_type().is_symlink());
    }

    #[test]
    fn nested_maps_inherit_lists_replace_and_null_clears() {
        let (_dir, run) = fixture();
        put(&durable_path(&run), "build:\n  judge: false\n  max_iters: 8\n  guides: [one, two]\ntiers:\n  retry_after_secs: 90\n  medium: [{agent: claude}, {agent: codex}]\nsandbox:\n  backend: apple\n  memory: 16g\n");
        put(&run.join("yokai.yml"), "build:\n  max_iters: null\n  guides: []\ntiers:\n  medium: [{agent: cursor}]\nsandbox:\n  cpus: 6\n");
        let value = load(&run).unwrap();
        assert_eq!(value["build"]["judge"], false);
        assert!(value["build"]["max_iters"].is_null());
        assert_eq!(value["build"]["guides"].as_sequence().unwrap().len(), 0);
        assert_eq!(value["tiers"]["medium"].as_sequence().unwrap().len(), 1);
        assert_eq!(value["tiers"]["retry_after_secs"], 90);
        assert_eq!(value["sandbox"]["memory"], "16g");
        assert_eq!(value["sandbox"]["cpus"], 6);
    }

    #[test]
    fn legacy_migration_preserves_all_values_and_active_work_and_is_repeatable() {
        let (_dir, run) = fixture();
        let legacy = "agent: codex\nagent_timeout_secs: 72\nsensor_timeout_secs: 13\nbuild:\n  guides: [docs/style.md]\n  judge_model: custom\nroles:\n  plan: {tier: high}\ntiers:\n  retry_after_secs: 8\n  medium: [{agent: codex, model: custom, effort: high, speed: fast}]\nrecovery:\n  repair: true\n  model: custom-repair\n  max_grants: 5\n";
        put(&run.join("config.yml"), legacy);
        put(&run.parent().unwrap().join("sandbox.yml"), "enabled: true\nbackend: apple\nimage: custom:1\nname: custom-vm\nmemory: 24g\ncpus: 7\n");
        for name in ["METHOD.md", "CONTEXT.md", "BACKLOG.md", "ledger.jsonl"] {
            put(&run.join(name), "customized active work\n");
        }
        assert!(load(&run).is_err());
        migrate(&run, None).unwrap();
        let value = load(&run).unwrap();
        let original: Value = serde_yaml::from_str(legacy).unwrap();
        for (key, expected) in original.as_mapping().unwrap() {
            assert_eq!(&value[key], expected);
        }
        assert_eq!(value["sandbox"]["memory"], "24g");
        assert_eq!(value["sandbox"]["cpus"], 7);
        assert_eq!(
            std::fs::read_to_string(run.join("config.yml.legacy")).unwrap(),
            legacy
        );
        for name in ["METHOD.md", "CONTEXT.md", "BACKLOG.md", "ledger.jsonl"] {
            assert_eq!(
                std::fs::read_to_string(run.join(name)).unwrap(),
                "customized active work\n"
            );
        }
        migrate(&run, None).unwrap();
        assert_eq!(load(&run).unwrap(), value);
    }

    #[test]
    fn conflicts_require_explicit_choice_without_writes_and_legacy_choice_beats_effort() {
        let (_dir, run) = fixture();
        put(
            &run.join("config.yml"),
            "agent_timeout_secs: 20\nbuild: {judge: false}\n",
        );
        put(&durable_path(&run), "agent_timeout_secs: 40\n");
        put(
            &run.join("yokai.yml"),
            "agent_timeout_secs: 60\nsensor_timeout_secs: 91\n",
        );
        let err = migrate(&run, None).unwrap_err().to_string();
        assert!(
            err.contains("durable.agent_timeout_secs") && err.contains("effort.agent_timeout_secs")
        );
        assert!(!run.join("config.yml.legacy").exists());
        assert_eq!(
            std::fs::read_to_string(durable_path(&run)).unwrap(),
            "agent_timeout_secs: 40\n"
        );
        migrate(&run, Some(Preference::Legacy)).unwrap();
        let value = load(&run).unwrap();
        assert_eq!(value["agent_timeout_secs"], 20);
        assert_eq!(value["sensor_timeout_secs"], 91);
        assert_eq!(value["build"]["judge"], false);
    }

    #[test]
    fn explicit_new_choice_retains_nonconflicting_legacy_fields() {
        let (_dir, run) = fixture();
        put(
            &run.join("config.yml"),
            "agent_timeout_secs: 20\nsensor_timeout_secs: 13\n",
        );
        put(&durable_path(&run), "agent_timeout_secs: 40\n");
        migrate(&run, Some(Preference::New)).unwrap();
        let value = load(&run).unwrap();
        assert_eq!(value["agent_timeout_secs"], 40);
        assert_eq!(value["sensor_timeout_secs"], 13);
    }

    #[test]
    fn malformed_or_unreadable_files_are_never_defaults() {
        let (_dir, run) = fixture();
        let path = run.join("config.yml");
        put(&path, "build: [malformed");
        assert!(migrate(&run, None).is_err());
        assert!(!durable_path(&run).exists());
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        assert!(migrate(&run, None).is_err());
        assert!(!durable_path(&run).exists());
    }

    #[test]
    fn partial_migration_retry_accepts_identical_backups_and_output() {
        let (_dir, run) = fixture();
        put(&run.join("config.yml"), "agent: codex\n");
        put(&run.join("config.yml.legacy"), "agent: codex\n");
        put(&durable_path(&run), "agent: codex\n");
        migrate(&run, None).unwrap();
        assert!(!run.join("config.yml").exists());
        assert_eq!(load(&run).unwrap()["agent"], "codex");
    }

    #[test]
    fn consolidation_removes_effort_state_and_keeps_durable_settings() {
        let (_dir, run) = fixture();
        put(&durable_path(&run), "agent_timeout_secs: 80\n");
        put(&run.join("yokai.yml"), "agent_timeout_secs: 20\n");
        put(&run.join("ledger.jsonl"), "previous cost accounting");
        std::fs::remove_dir_all(&run).unwrap();
        std::fs::create_dir(&run).unwrap();
        assert_eq!(load(&run).unwrap()["agent_timeout_secs"], 80);
        assert!(!run.join("ledger.jsonl").exists());
    }
}
