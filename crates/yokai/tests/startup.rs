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
        vec!["doctor"],
    ] {
        let repo = tempfile::tempdir().unwrap();
        let result = run(repo.path(), &args);
        assert!(!result.status.success());
        assert!(!repo.path().join(".koi").exists());
    }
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
    let gated = run(repo.path(), &["--headless"]);
    assert_eq!(gated.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&gated.stderr).contains("gated"));
    assert_eq!(std::fs::read_to_string(cfg.backlog_path()).unwrap(), source);
    assert!(!cfg.working_folder.join("yokai.yml").exists());
    assert!(!cfg.ledger_path().exists());
}
