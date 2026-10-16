use koi_board::board;
use serde_json::{json, Value};
use std::{
    path::Path,
    process::{Command, Output},
};
fn cli(repo: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_junji-board"))
        .current_dir(repo)
        .args(args)
        .output()
        .unwrap()
}
fn ok(repo: &Path, args: &[&str]) -> Value {
    let out = cli(repo, args);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    if out.stdout.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&out.stdout).unwrap()
    }
}
fn git(repo: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(repo)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}
#[test]
fn board_operations_need_neither_python_nor_yokai() {
    let repo = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_junji-board"))
            .env("PATH", "")
            .current_dir(repo.path())
            .args(args)
            .output()
            .unwrap()
    };
    let init = run(&["init", "--title", "Example"]);
    assert!(init.status.success());
    let path = repo.path().join(".koi/board.json");
    let mut b: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    b["custom"] = json!({"preserve":true});
    std::fs::write(&path, serde_json::to_vec(&b).unwrap()).unwrap();
    std::fs::write(
        repo.path().join("patch.json"),
        json!({"effort":{"carry_forward":"Preserved state"}}).to_string(),
    )
    .unwrap();
    assert!(run(&["apply", "--revision", "1", "--input", "patch.json"])
        .status
        .success());
    assert!(!run(&["apply", "--revision", "1", "--input", "patch.json"])
        .status
        .success());
    let show = run(&["show"]);
    assert!(show.status.success());
    let b: Value = serde_json::from_slice(&show.stdout).unwrap();
    assert_eq!(b["custom"], json!({"preserve":true}));
    assert!(!repo.path().join(".koi/board.py").exists());
    assert!(!repo.path().join(".koi/yokai.yml").exists());
}

#[test]
fn concurrent_cli_updates_have_one_revision_winner() {
    let repo = tempfile::tempdir().unwrap();
    ok(repo.path(), &["init", "--title", "Concurrent updates"]);
    std::fs::write(
        repo.path().join("patch.json"),
        json!({"effort":{"carry_forward":"One revision winner"}}).to_string(),
    )
    .unwrap();
    let spawn = || {
        Command::new(env!("CARGO_BIN_EXE_junji-board"))
            .current_dir(repo.path())
            .args(["apply", "--revision", "1", "--input", "patch.json"])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap()
    };
    let first = spawn();
    let second = spawn();
    let results = [
        first.wait_with_output().unwrap(),
        second.wait_with_output().unwrap(),
    ];
    assert_eq!(results.iter().filter(|out| out.status.success()).count(), 1);
    assert_eq!(ok(repo.path(), &["show"])["revision"], 2);
}
#[test]
fn migration_cli_and_library_share_the_same_contract() {
    let repo = tempfile::tempdir().unwrap();
    let wf = repo.path().join(".koi/run");
    std::fs::create_dir_all(&wf).unwrap();
    let original="# Example\n**Next action:** `/junji next`\n## Carry-forward decisions\nKeep π\n## Tasks\n### [swarm] [high] [done] P0 - Foundation\nDone\n### [gated] [todo] P3 - Migration\ndepends_on: P0.\nUser scope\n";
    std::fs::write(wf.join("BACKLOG.md"), original).unwrap();
    ok(repo.path(), &["migrate"]);
    let standalone = board::read(&board::path(&wf)).unwrap();
    let mut native = board::from_markdown(original).unwrap();
    native.project_id = standalone.project_id.clone();
    assert_eq!(
        serde_json::to_value(standalone).unwrap(),
        serde_json::to_value(native).unwrap()
    );
    assert_eq!(
        std::fs::read_to_string(wf.join("BACKLOG.md.legacy")).unwrap(),
        original
    );
}
#[test]
fn consolidate_archives_outcomes_and_commit_addressed_plans() {
    let repo = tempfile::tempdir().unwrap();
    let repo = repo.path();
    git(repo, &["init", "-q"]);
    git(repo, &["config", "user.name", "Test"]);
    git(repo, &["config", "user.email", "test@example.com"]);
    ok(repo, &["init", "--title", "Work"]);
    let plan = ".koi/run/phases/phase-00-work.md";
    std::fs::create_dir_all(repo.join(".koi/run/phases")).unwrap();
    std::fs::write(
        repo.join(plan),
        "## Outcome\nDelivered and verified.\n## Goal & scope\nWork\n",
    )
    .unwrap();
    std::fs::create_dir(repo.join("docs")).unwrap();
    std::fs::write(repo.join("docs/spec.md"), "Completed specification").unwrap();
    let wf = repo.join(".koi/run");
    let b = board::read(&board::path(&wf)).unwrap();
    let draft = serde_json::from_value(
        json!({"cards":[{"label":"work","title":"Work","description":"Scope"}]}),
    )
    .unwrap();
    let (pending, saved) = koi_board::proposal::propose(&wf, b.revision, draft).unwrap();
    koi_board::proposal::accept(&wf, pending.revision, &saved.id).unwrap();
    std::fs::write(
        repo.join("patch.json"),
        json!({"cards":[{"phase_id":"P0","plan":plan,"status":"done"}]}).to_string(),
    )
    .unwrap();
    ok(repo, &["apply", "--revision", "3", "--input", "patch.json"]);
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-qm", "Completed work"]);
    let commit = git(repo, &["rev-parse", "HEAD"]).trim().to_owned();
    ok(
        repo,
        &[
            "visibility",
            "verified",
            "--phase",
            "P0",
            "--commit",
            &commit,
        ],
    );
    ok(
        repo,
        &[
            "consolidate",
            "--revision",
            "4",
            "--deliverable",
            "docs/spec.md",
        ],
    );
    let b = ok(repo, &["show"]);
    assert!(b["active_effort"].is_null());
    assert_eq!(
        b["efforts"][0]["cards"][0]["outcome"],
        "Delivered and verified."
    );
    assert_eq!(
        b["efforts"][0]["cards"][0]["archived_plan"],
        json!({"path":plan,"commit":commit})
    );
}
#[test]
fn reshape_retires_unstarted_cards_and_prevents_identity_reuse() {
    let mut b =
        board::from_markdown("### [done] P0 - Completed\n### [todo] P1 - Merge\nScope\n").unwrap();
    assert!(koi_board::operations::apply(
        &mut b,
        &json!({"remove":[{"phase_id":"P0","reason":"cannot erase history"}]})
    )
    .is_err());
    koi_board::operations::apply(
        &mut b,
        &json!({"remove":[{"phase_id":"P1","reason":"Merged into another card"}]}),
    )
    .unwrap();
    assert_eq!(
        b.active().unwrap().extra["retired_cards"][0]["card"]["description"],
        "Scope"
    );
    assert!(koi_board::operations::apply(
        &mut b,
        &json!({"cards":[{"phase_id":"P1","title":"Reused"}]})
    )
    .is_err());
}

#[test]
fn standalone_proposal_commands_review_accept_and_discard_exact_drafts() {
    let repo = tempfile::tempdir().unwrap();
    ok(repo.path(), &["init", "--title", "CLI review"]);
    std::fs::write(
        repo.path().join("draft.json"),
        json!({"cards":[{"label":"first","title":"First","description":"Reviewed scope"}]})
            .to_string(),
    )
    .unwrap();
    let out = cli(
        repo.path(),
        &["propose", "--revision", "1", "--input", "draft.json"],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("NEW [first]"));
    let b = ok(repo.path(), &["show"]);
    let id = b["efforts"][0]["pending_proposal"]["id"].as_str().unwrap();
    assert!(cli(repo.path(), &["show-proposal"]).status.success());
    assert!(!cli(
        repo.path(),
        &[
            "accept-proposal",
            "--revision",
            "2",
            "--proposal",
            "old-proposal"
        ]
    )
    .status
    .success());
    ok(
        repo.path(),
        &["discard-proposal", "--revision", "2", "--proposal", id],
    );
    assert!(ok(repo.path(), &["show"])["efforts"][0]["cards"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(cli(
        repo.path(),
        &["propose", "--revision", "3", "--input", "draft.json"]
    )
    .status
    .success());
    assert!(cli(
        repo.path(),
        &[
            "propose",
            "--revision",
            "4",
            "--input",
            ".koi/run/BACKLOG.proposed.json"
        ]
    )
    .status
    .success());
    let b = ok(repo.path(), &["show"]);
    let id = b["efforts"][0]["pending_proposal"]["id"].as_str().unwrap();
    ok(
        repo.path(),
        &["accept-proposal", "--revision", "5", "--proposal", id],
    );
    assert_eq!(
        ok(repo.path(), &["show"])["efforts"][0]["cards"][0]["phase_id"],
        "P0"
    );
}

#[test]
fn direct_apply_cannot_create_cards_or_overwrite_accepted_scope() {
    let repo = tempfile::tempdir().unwrap();
    ok(repo.path(), &["init", "--title", "No decomposition bypass"]);
    std::fs::write(repo.path().join("patch.json"),json!({"cards":[{"phase_id":"P0","title":"Unreviewed card","description":"Different scope"}]}).to_string()).unwrap();
    let output = cli(
        repo.path(),
        &["apply", "--revision", "1", "--input", "patch.json"],
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("propose and accept-proposal"));
    assert!(ok(repo.path(), &["show"])["efforts"][0]["cards"]
        .as_array()
        .unwrap()
        .is_empty());
    let wf = repo.path().join(".koi/run");
    let (pending,saved)=koi_board::proposal::propose(&wf,1,serde_json::from_value(json!({"cards":[{"label":"accepted","title":"Reviewed","description":"Original scope"}]})).unwrap()).unwrap();
    let accepted = koi_board::proposal::accept(&wf, pending.revision, &saved.id).unwrap();
    let output = cli(
        repo.path(),
        &[
            "apply",
            "--revision",
            &accepted.revision.to_string(),
            "--input",
            "patch.json",
        ],
    );
    assert!(!output.status.success());
    assert_eq!(
        ok(repo.path(), &["show"])["efforts"][0]["cards"][0]["description"],
        "Original scope"
    );
}

#[test]
fn retired_auth_and_proxy_commands_are_unavailable_without_reading_project_state() {
    let repo = tempfile::tempdir().unwrap();
    for action in ["login", "mcp", "discover"] {
        let out = cli(repo.path(), &["visibility", action]);
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("invalid value"));
    }
    let out = cli(
        repo.path(),
        &["visibility", "prepare", "--auth-method", "api-token"],
    );
    assert!(!out.status.success());
    assert!(!repo.path().join(".koi").exists());
}

#[test]
fn preparation_rejects_invalid_board_url_before_agent_or_credential_access() {
    let repo = tempfile::tempdir().unwrap();
    ok(repo.path(), &["init", "--title", "Read-only setup"]);
    let before = std::fs::read(repo.path().join(".koi/board.json")).unwrap();
    let out = cli(
        repo.path(),
        &[
            "visibility",
            "prepare",
            "--board-url",
            "http://example.atlassian.net/boards/2",
            "--agent",
            "not-an-agent",
        ],
    );
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("HTTPS Jira Cloud board URL"));
    assert_eq!(
        before,
        std::fs::read(repo.path().join(".koi/board.json")).unwrap()
    );
    assert!(!repo.path().join(".koi/adapters/jira.json").exists());
}

#[test]
fn sandbox_cannot_start_host_visibility() {
    let repo = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_junji-board"))
        .env("YOKAI_SANDBOX_INNER", "1")
        .current_dir(repo.path())
        .args(["visibility", "sync"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("managed on the host"));
}
