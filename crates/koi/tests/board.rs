//! `koi board` CLI behaviour, ported from the former `junji-tools.cjs` suite: same flags,
//! outputs, messages and exit codes (0 success, 1 board error, 2 usage error).

use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn koi(args: &[&str], cwd: Option<&Path>) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_koi"));
    cmd.args(args)
        .env_remove("RUST_BACKTRACE")
        .env_remove("RUST_LIB_BACKTRACE")
        .env("KOI_NO_UPDATE_CHECK", "1");
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    cmd.output().unwrap()
}

fn board(path: &Path, args: &[&str]) -> Output {
    let mut all = vec!["board", "--board", path.to_str().unwrap()];
    all.extend_from_slice(args);
    koi(&all, None)
}

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).unwrap()
}

fn stderr(out: &Output) -> String {
    String::from_utf8(out.stderr.clone()).unwrap()
}

fn response(path: &Path, args: &[&str]) -> Value {
    let out = board(path, args);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    serde_json::from_str(&stdout(&out)).unwrap()
}

#[test]
fn moves_preserve_card_content_and_finish_the_run() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("BOARD.json");
    let tasks = json!([
        {"id": "P0", "title": "Start", "status": "todo", "description": "Scope"},
        {"id": "P1", "title": "Finish", "status": "todo", "gated": true, "yokai": {"model-tier": "high"}}
    ]);
    let original = json!({"nextAction": "/junji next", "tasks": tasks}).to_string();
    fs::write(&path, &original).unwrap();
    assert_eq!(response(&path, &["status"])["phase"], tasks[0]);
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    for status in ["planning", "building", "sealing"] {
        assert_eq!(response(&path, &["move"])["phase"]["status"], status);
    }
    assert_ne!(board(&path, &["move"]).status.code(), Some(0));
    response(&path, &["move", "--outcome", "Verified"]);
    fs::create_dir(dir.path().join("phases")).unwrap();
    fs::write(dir.path().join("phases/phase-01-finish.md"), "plan").unwrap();
    assert_ne!(board(&path, &["move"]).status.code(), Some(0));
    assert_eq!(
        response(&path, &["move", "--allow-gated"])["phase"]["status"],
        "building"
    );
    response(&path, &["move", "--allow-gated"]);
    let done = response(&path, &["move", "--allow-gated", "--outcome", "Verified"]);
    assert_eq!(done["phase"]["yokai"], tasks[1]["yokai"]);
    assert_eq!(done["phase"]["description"], "Verified");
    assert_eq!(done["nextAction"], "/junji consolidate");
    assert_eq!(response(&path, &["status"])["phase"], Value::Null);
    let mut names: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["BOARD.json", "phases"]);
}

#[test]
fn refuses_missing_malformed_conflicting_and_paused_boards_without_writing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("BOARD.json");
    let failure = |args: &[&str]| {
        let out = board(&path, args);
        assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
        stderr(&out)
    };
    assert!(failure(&["status"]).contains("Opening"));
    fs::write(&path, r#"{"nextAction": "#).unwrap();
    failure(&["status"]);
    let paused = json!({"nextAction": "/junji refine", "tasks": [{"id": "P0", "title": "A", "status": "todo"}]});
    fs::write(&path, paused.to_string()).unwrap();
    assert!(failure(&["move"]).contains("/junji refine"));
    let two = json!({"nextAction": "/junji next", "tasks": [
        {"id": "P0", "title": "A", "status": "building"},
        {"id": "P1", "title": "B", "status": "sealing"}
    ]})
    .to_string();
    fs::write(&path, &two).unwrap();
    assert!(failure(&["move"]).contains("Multiple phases"));
    fs::write(dir.path().join("BACKLOG.md"), "# legacy\n").unwrap();
    assert!(failure(&["status"]).contains("BACKLOG.md"));
    assert_eq!(fs::read_to_string(&path).unwrap(), two);
}

#[test]
fn writes_pretty_json_with_a_trailing_newline_and_keeps_the_mode() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("BOARD.json");
    fs::write(
        &path,
        r#"{"nextAction":"/junji next","tasks":[{"id":"P0","status":"todo","x":"é"}]}"#,
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    }
    let out = board(&path, &["move"]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        stdout(&out),
        "{\"nextAction\":\"/junji next\",\"phase\":{\"id\":\"P0\",\"status\":\"planning\",\"x\":\"é\"}}\n"
    );
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "{\n  \"nextAction\": \"/junji next\",\n  \"tasks\": [\n    {\n      \"id\": \"P0\",\n      \"status\": \"planning\",\n      \"x\": \"é\"\n    }\n  ]\n}\n"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o640
        );
    }
}

#[test]
fn reports_board_errors_with_their_causes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("BOARD.json");
    let missing = dir.path().join("missing.json");
    assert_eq!(
        stderr(&board(&missing, &["status"])),
        format!(
            "Error: Opening {}\n\nCaused by:\n    No such file or directory (os error 2)\n",
            missing.display()
        )
    );
    let next = "/junji next";
    let cases: Vec<(Value, Vec<&str>, &str)> = vec![
        (
            json!({"nextAction": next, "tasks": [{"id": "P0", "status": "todo", "gated": 1}]}),
            vec!["move"],
            "Expected gated to be a boolean",
        ),
        (
            json!({"nextAction": next, "tasks": [{"id": "P0", "status": "todo", "gated": true}]}),
            vec!["move"],
            "Gated phase requires explicit authorization",
        ),
        (
            json!({"nextAction": next, "tasks": [{"id": "Px", "status": "todo"}]}),
            vec!["move"],
            "Expected a numeric phase ID, got Px",
        ),
        (
            json!({"nextAction": next, "tasks": [{"id": "P0", "status": "weird"}]}),
            vec!["status"],
            "Unknown status on P0",
        ),
        (
            json!({"nextAction": next, "tasks": [{"id": "P0"}, {"id": "P0"}]}),
            vec!["status"],
            "Unknown status on P0",
        ),
        (
            json!({"nextAction": next, "tasks": [{"id": "P0", "status": "done"}, {"id": "P0", "status": "done"}]}),
            vec!["status"],
            "Duplicate phase ID P0",
        ),
        (
            json!({"nextAction": next, "tasks": [{"status": "todo"}]}),
            vec!["status"],
            "Missing phase ID",
        ),
        (
            json!({"nextAction": next, "tasks": {}}),
            vec!["status"],
            "Expected a tasks array",
        ),
        (json!({"tasks": []}), vec!["status"], "Missing nextAction"),
        (
            json!({"nextAction": next, "tasks": []}),
            vec!["move"],
            "No unfinished phase",
        ),
        (
            json!({"nextAction": next, "tasks": [{"id": "P0", "status": "sealing"}]}),
            vec!["move"],
            "Supply the verified outcome with --outcome",
        ),
        (
            json!({"nextAction": next, "tasks": [{"id": "P0", "status": "sealing"}]}),
            vec!["move", "--outcome", " "],
            "Outcome cannot be empty",
        ),
        (
            json!({"nextAction": next, "tasks": [{"id": "P0", "status": "building"}]}),
            vec!["move", "--outcome", "x"],
            "--outcome applies only when marking a phase done",
        ),
    ];
    for (content, args, message) in cases {
        let text = content.to_string();
        fs::write(&path, &text).unwrap();
        let out = board(&path, &args);
        assert_eq!(out.status.code(), Some(1), "{text} {args:?}");
        assert_eq!(
            stderr(&out),
            format!("Error: {message}\n"),
            "{text} {args:?}"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }
}

#[test]
fn a_pending_phase_with_one_saved_plan_enters_building_and_two_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("BOARD.json");
    let phases = dir.path().join("phases");
    fs::create_dir(&phases).unwrap();
    fs::write(phases.join("phase-3.md"), "no title dash, ignored").unwrap();
    fs::create_dir(phases.join("phase-03-dir.md")).unwrap();
    fs::write(
        &path,
        json!({"nextAction": "/junji next", "tasks": [{"id": "P3", "status": "todo"}]}).to_string(),
    )
    .unwrap();
    assert_eq!(response(&path, &["status"])["phase"]["status"], "todo");
    fs::write(phases.join("phase-03-a.md"), "plan").unwrap();
    fs::write(phases.join("phase-3-b.md"), "plan").unwrap();
    assert_eq!(
        stderr(&board(&path, &["move"])),
        "Error: Multiple saved plans match P3\n"
    );
    fs::remove_file(phases.join("phase-3-b.md")).unwrap();
    assert_eq!(response(&path, &["move"])["phase"]["status"], "building");
}

#[test]
fn usage_errors_exit_2() {
    let usage = |args: &[&str], message: &str| {
        let out = koi(args, None);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        let text = stderr(&out);
        assert!(
            text.starts_with(&format!("error: {message}")),
            "{args:?}: {text}"
        );
    };
    usage(&["foo"], "unrecognized subcommand 'foo'");
    usage(
        &["board", "move", "--bogus"],
        "unexpected argument '--bogus' found",
    );
    usage(
        &["board", "move", "--outcome"],
        "a value is required for '--outcome <OUTCOME>' but none was supplied",
    );
    usage(
        &["board", "move", "--outcome", "a", "--outcome", "b"],
        "the argument '--outcome <OUTCOME>' cannot be used multiple times",
    );
    usage(
        &["board", "status", "--board", "x"],
        "unexpected argument '--board' found",
    );
    usage(
        &["board", "--board"],
        "a value is required for '--board <BOARD>' but none was supplied",
    );
    let bare = koi(&["board"], None);
    assert_eq!(bare.status.code(), Some(2));
    assert!(
        stderr(&bare).starts_with("Inspect a JSON board"),
        "{}",
        stderr(&bare)
    );
    let help = koi(&["board", "move", "--help"], None);
    assert_eq!(help.status.code(), Some(0));
    assert!(stdout(&help).contains("--allow-gated"));
    let version = stdout(&koi(&["--version"], None));
    assert_eq!(version, format!("koi {}\n", env!("CARGO_PKG_VERSION")));
}

#[test]
fn defaults_to_the_board_in_the_working_directory() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join(".koi/run")).unwrap();
    fs::write(
        dir.path().join(".koi/run/BOARD.json"),
        json!({"nextAction": "/junji plan", "tasks": []}).to_string(),
    )
    .unwrap();
    let out = koi(&["board", "status"], Some(dir.path()));
    assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
    assert_eq!(
        serde_json::from_str::<Value>(&stdout(&out)).unwrap(),
        json!({"nextAction": "/junji plan", "completed": 0, "total": 0, "phases": [], "phase": null})
    );
}
