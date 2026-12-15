//! CLI-level checks ensure unattended startup never performs onboarding writes.
use std::path::Path;
use std::process::{Command, Output};

fn run(repo: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_yokai"))
        .args(args)
        .arg("--repo")
        .arg(repo)
        .env_remove("YOKAI_SANDBOX_INNER")
        .env_remove("YOKAI_THEME")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn noninteractive_and_headless_missing_setup_do_not_write_defaults() {
    for args in [
        vec![],
        vec!["--headless"],
        vec!["configure"],
        vec!["setup"],
        vec!["setup", "--headless"],
        vec!["doctor"],
    ] {
        let repo = tempfile::tempdir().unwrap();
        let result = run(repo.path(), &args);
        assert!(!result.status.success());
        assert!(!repo.path().join(".koi").exists());
    }
}

#[test]
fn sandbox_reentry_rejects_explicit_setup_without_writing() {
    let repo = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_yokai"))
        .args(["setup", "--repo"])
        .arg(repo.path())
        .env("YOKAI_SANDBOX_INNER", "1")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("interactive terminal on the host"));
    assert!(!repo.path().join(".koi").exists());
}

#[test]
fn unattended_legacy_configuration_is_left_byte_identical() {
    let repo = tempfile::tempdir().unwrap();
    let run_dir = repo.path().join(".koi/run");
    std::fs::create_dir_all(&run_dir).unwrap();
    let legacy = "agent: codex\nagent_timeout_secs: 27\n";
    std::fs::write(run_dir.join("config.yml"), legacy).unwrap();
    let result = run(repo.path(), &["--headless"]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("yokai migrate"));
    assert_eq!(
        std::fs::read_to_string(run_dir.join("config.yml")).unwrap(),
        legacy
    );
    assert!(!repo.path().join(".koi/yokai.yml").exists());
}

#[test]
fn prepared_project_without_review_exits_before_agent_execution() {
    let repo = tempfile::tempdir().unwrap();
    let run_dir = repo.path().join(".koi/run");
    std::fs::create_dir_all(&run_dir).unwrap();
    std::fs::write(
        repo.path().join(".koi/yokai.yml"),
        "agent: unavailable-agent\n",
    )
    .unwrap();
    std::fs::write(
        run_dir.join("CONTEXT.md"),
        "## Verification bar\nbash checks.sh\n",
    )
    .unwrap();
    std::fs::write(run_dir.join("METHOD.md"), "Customized method\n").unwrap();
    std::fs::write(run_dir.join("BACKLOG.md"), "### [todo] P0 - Work\n").unwrap();
    let result = run(repo.path(), &["--headless"]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("gate is not ready"));
    assert!(!repo.path().join(".koi/sensors").exists());
    assert!(!run_dir.join("ledger.jsonl").exists());
}

#[test]
fn migration_is_an_explicit_noninteractive_operation_and_does_not_create_an_effort() {
    let repo = tempfile::tempdir().unwrap();
    let run_dir = repo.path().join(".koi/run");
    std::fs::create_dir_all(&run_dir).unwrap();
    std::fs::write(run_dir.join("config.yml"), "agent: codex\n").unwrap();
    assert!(run(repo.path(), &["migrate"]).status.success());
    assert!(repo.path().join(".koi/yokai.yml").is_file());
    assert!(run_dir.join("config.yml.legacy").is_file());
    assert!(!run_dir.join("METHOD.md").exists());
}

#[test]
fn prepared_files_work_without_a_skill_and_do_not_authorize_human_gates() {
    let repo = tempfile::tempdir().unwrap();
    assert!(Command::new("git")
        .args(["init", "-q"])
        .arg(repo.path())
        .status()
        .unwrap()
        .success());
    let mut cfg = yokai::RunConfig::for_tests("unavailable-agent");
    cfg.repo = repo.path().into();
    cfg.working_folder = repo.path().join(".koi/run");
    std::fs::create_dir_all(&cfg.working_folder).unwrap();
    std::fs::create_dir_all(cfg.sensors_dir()).unwrap();
    std::fs::write(
        yokai::settings::durable_path(&cfg.working_folder),
        "agent: unavailable-agent\n",
    )
    .unwrap();
    std::fs::write(cfg.method_path(), "# Customized project method\n").unwrap();
    std::fs::write(
        cfg.context_path(),
        "## Verification bar\nbash .koi/sensors/check.sh\n",
    )
    .unwrap();
    std::fs::write(cfg.sensors_dir().join("check.sh"), "exit 0\n").unwrap();
    yokai::gate_review::record(&cfg, &yokai::gate_review::capture(&cfg).unwrap()).unwrap();
    std::fs::write(cfg.backlog_path(), "### [done] P0 - Finished\n").unwrap();
    let completed = run(repo.path(), &["--headless"]);
    assert!(
        completed.status.success(),
        "{}",
        String::from_utf8_lossy(&completed.stderr)
    );
    assert!(String::from_utf8_lossy(&completed.stdout).contains("complete"));
    let source = "### [gated] [todo] P0 - Human decision\n";
    std::fs::write(cfg.backlog_path(), source).unwrap();
    let sources = yokai::assessment::capture(&cfg).unwrap();
    yokai::assessment::record(
        &cfg,
        &sources,
        std::collections::BTreeMap::from([(
            "P0".into(),
            yokai::config::PhaseOverride {
                tier: Some(yokai::ModelTier::Medium),
                strategy: None,
                reason: Some("Human decision fixture".into()),
                reviewed_sha256: None,
            },
        )]),
    )
    .unwrap();
    let mapping = std::fs::read(cfg.working_folder.join("yokai.yml")).unwrap();
    let gated = run(repo.path(), &["--headless"]);
    assert_eq!(gated.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&gated.stderr).contains("gated"));
    assert_eq!(std::fs::read_to_string(cfg.backlog_path()).unwrap(), source);
    assert_eq!(
        std::fs::read(cfg.working_folder.join("yokai.yml")).unwrap(),
        mapping
    );
    // A new-format project makes the same gate decision using its board alone.
    std::fs::remove_file(cfg.backlog_path()).unwrap();
    std::fs::remove_file(cfg.working_folder.join("yokai.yml")).unwrap();
    std::fs::write(
        cfg.working_folder.join("PLAN.html"),
        "<article>Plan</article>",
    )
    .unwrap();
    std::fs::write(
        cfg.working_folder.join("NOTES.md"),
        "## Carry-forward decisions\n",
    )
    .unwrap();
    let source = r#"{"nextAction":"/junji next","tasks":[{"id":"P0","title":"Human decision","description":"Await sign-off","status":"todo","gated":true,"yokai":{"model-tier":"medium","reason":"Human decision fixture"}}]}"#;
    let board = cfg.working_folder.join("BOARD.json");
    std::fs::write(&board, source).unwrap();
    let gated = run(repo.path(), &["--headless"]);
    assert_eq!(
        gated.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&gated.stderr)
    );
    assert!(String::from_utf8_lossy(&gated.stderr).contains("gated"));
    assert_eq!(std::fs::read_to_string(board).unwrap(), source);
    assert!(!cfg.ledger_path().exists());
}

#[test]
fn missing_assessment_stops_but_complete_skill_mapping_needs_no_receipt() {
    let repo = tempfile::tempdir().unwrap();
    let mut cfg = yokai::RunConfig::for_tests("unavailable-agent");
    cfg.repo = repo.path().into();
    cfg.working_folder = repo.path().join(".koi/run");
    std::fs::create_dir_all(&cfg.working_folder).unwrap();
    std::fs::create_dir_all(cfg.sensors_dir()).unwrap();
    std::fs::write(
        yokai::settings::durable_path(&cfg.working_folder),
        // Tiers differ, so every unfinished phase needs a choice.
        "agent: unavailable-agent\ntiers:\n  high:\n    - {agent: unavailable-agent, model: big}\n",
    )
    .unwrap();
    std::fs::write(cfg.context_path(), "## Verification bar\nbash check.sh\n").unwrap();
    std::fs::write(cfg.method_path(), "Prepared method\n").unwrap();
    std::fs::write(
        cfg.backlog_path(),
        "### [todo] P0 - Update parser\nEmpty inputs.\n",
    )
    .unwrap();
    std::fs::write(cfg.sensors_dir().join("check.sh"), "exit 0\n").unwrap();
    yokai::gate_review::record(&cfg, &yokai::gate_review::capture(&cfg).unwrap()).unwrap();
    let missing = run(repo.path(), &["--headless"]);
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("no phase assessment"));
    assert!(!cfg.working_folder.join("yokai.yml").exists());
    std::fs::write(cfg.working_folder.join("yokai.yml"), "phases:\n  P0:\n    tier: medium\n    strategy: plain\n    reason: Bounded parser change\n").unwrap();
    let mapping = cfg.working_folder.join("yokai.yml");
    let saved = std::fs::read(&mapping).unwrap();
    // Reach the human gate, never an agent turn, after accepting skill-written choices.
    assert!(Command::new("git")
        .args(["init", "-q"])
        .arg(repo.path())
        .status()
        .unwrap()
        .success());
    std::fs::write(
        cfg.backlog_path(),
        "### [gated] [todo] P0 - Update parser\nNested inputs.\n",
    )
    .unwrap();
    let accepted = run(repo.path(), &["--headless"]);
    assert_eq!(
        accepted.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&accepted.stderr)
    );
    assert!(String::from_utf8_lossy(&accepted.stderr).contains("gated"));
    assert_eq!(
        std::fs::read(cfg.working_folder.join("yokai.yml")).unwrap(),
        saved
    );
    assert!(!cfg.ledger_path().exists());
}

#[test]
fn bundled_guidance_needs_neither_project_setup_nor_installed_skills() {
    let repo = tempfile::tempdir().unwrap();
    for operation in ["sensors", "assess", "sandbox", "setup"] {
        let output = run(repo.path(), &["guidance", operation]);
        assert!(output.status.success());
        assert!(!output.stdout.is_empty());
        assert!(!repo.path().join(".koi").exists());
    }
}

#[test]
fn sandbox_smoke_entry_only_runs_staged_checks_and_never_prepares_a_project() {
    let repo = tempfile::tempdir().unwrap();
    let run_dir = repo.path().join(".koi/run");
    let stage = run_dir.join(".yokai-sensor-review-test");
    let scripts = stage.join("scripts");
    std::fs::create_dir_all(&scripts).unwrap();
    let settings = "agent: unavailable-agent\n";
    std::fs::write(repo.path().join(".koi/yokai.yml"), settings).unwrap();
    std::fs::write(repo.path().join("check.sh"), "exit 1\n").unwrap();
    std::fs::write(scripts.join("10-test.sh"), "bash check.sh\n").unwrap();
    std::fs::write(scripts.join("20-test.sh"), "exit 0\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_yokai"))
        .arg("--repo")
        .arg(repo.path())
        .arg("--smoke-sensors")
        .arg(&scripts)
        .env("YOKAI_SANDBOX_INNER", "1")
        .env_remove("YOKAI_THEME")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let results: serde_json::Value =
        serde_json::from_slice(&std::fs::read(stage.join("smoke.json")).unwrap()).unwrap();
    assert_eq!(results[0]["passed"], false);
    assert_eq!(results[1]["passed"], true);
    assert_eq!(
        std::fs::read_to_string(repo.path().join(".koi/yokai.yml")).unwrap(),
        settings
    );
    assert!(!repo.path().join(".koi/sensors").exists());
    assert!(!run_dir.join("yokai.yml").exists());
    assert!(!run_dir.join("ledger.jsonl").exists());
}

#[test]
fn preparation_subcommands_are_removed_but_helper_guidance_remains() {
    let repo = tempfile::tempdir().unwrap();
    for old in ["configure", "sensors", "assess"] {
        let output = run(repo.path(), &[old]);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("unrecognized subcommand"));
    }
    assert!(run(repo.path(), &["guidance", "sensors"]).status.success());
    assert!(!repo.path().join(".koi").exists());
}

#[test]
fn skill_metadata_matches_runtime_for_host_and_both_sandbox_backends() {
    let repo = tempfile::tempdir().unwrap();
    let mut cfg = yokai::RunConfig::for_tests("unused");
    cfg.repo = repo.path().into();
    cfg.working_folder = repo.path().join(".koi/run");
    std::fs::create_dir_all(&cfg.working_folder).unwrap();
    std::fs::create_dir_all(cfg.sensors_dir()).unwrap();
    std::fs::write(
        cfg.context_path(),
        "## Verification bar\nbash checks.sh\n\n## Other\nKeep me.\n",
    )
    .unwrap();
    std::fs::write(cfg.sensors_dir().join("10-check.sh"), "bash checks.sh\n").unwrap();
    std::fs::write(cfg.sandbox_dockerfile(), "FROM project-base\n").unwrap();
    let script =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills/yokai/scripts/gate_metadata.py");
    for (environment, backend) in [
        ("host", yokai::SandboxBackend::Docker),
        ("sandbox", yokai::SandboxBackend::Docker),
        ("sandbox", yokai::SandboxBackend::Apple),
    ] {
        cfg.sandbox.enabled = environment == "sandbox";
        cfg.sandbox.backend = backend;
        cfg.sandbox.image = Some("project:test".into());
        let output = Command::new("python3")
            .arg(&script)
            .arg("--repo")
            .arg(repo.path())
            .args([
                "--environment",
                environment,
                "--backend",
                backend.as_str(),
                "--image",
                "project:test",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let metadata: serde_yaml::Value = serde_json::from_slice(&output.stdout).unwrap();
        let mut settings = serde_yaml::Value::Mapping(Default::default());
        settings["gate_review"] = metadata;
        yokai::settings::write(&yokai::gate_review::path(&cfg), &settings).unwrap();
        yokai::gate_review::check(&cfg).unwrap();
        if cfg.sandbox.enabled {
            std::fs::write(cfg.sandbox_dockerfile(), "FROM changed-base\n").unwrap();
            assert!(yokai::gate_review::check(&cfg).is_err());
            std::fs::write(cfg.sandbox_dockerfile(), "FROM project-base\n").unwrap();
        }
    }
}
