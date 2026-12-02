use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
fn board(path: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_junji-tools"))
        .arg("board")
        .arg("--board")
        .arg(path)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn moves_preserve_card_content_and_finish_the_run() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("BOARD.json");
    let tasks = json!([{"id":"P0","title":"Start","status":"todo","description":"Scope"},{"id":"P1","title":"Finish","status":"todo","gated":true,"yokai":{"model-tier":"high"}}]);
    let original = json!({"nextAction":"/junji next","tasks":tasks}).to_string();
    fs::write(&path, &original).unwrap();
    let response = |args: &[&str]| {
        let out = board(&path, args);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    assert_eq!(response(&["status"])["phase"], tasks[0]);
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    for status in ["planning", "building", "sealing"] {
        assert_eq!(response(&["move"])["phase"]["status"], status);
    }
    assert!(!board(&path, &["move"]).status.success());
    response(&["move", "--outcome", "Verified"]);
    fs::create_dir(tmp.path().join("phases")).unwrap();
    fs::write(tmp.path().join("phases/phase-01-finish.md"), "plan").unwrap();
    assert!(!board(&path, &["move"]).status.success());
    assert_eq!(
        response(&["move", "--allow-gated"])["phase"]["status"],
        "building"
    );
    response(&["move", "--allow-gated"]);
    let done = response(&["move", "--allow-gated", "--outcome", "Verified"]);
    assert_eq!(done["phase"]["yokai"], tasks[1]["yokai"]);
    assert_eq!(done["nextAction"], "/junji consolidate");
    assert_eq!(response(&["status"])["phase"], Value::Null);
}

#[test]
fn refuses_missing_malformed_conflicting_and_paused_boards_without_writing() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("BOARD.json");
    let failure = |args: &[&str]| {
        let out = board(&path, args);
        assert!(!out.status.success());
        String::from_utf8_lossy(&out.stderr).into_owned()
    };
    assert!(failure(&["status"]).contains("Opening"));
    fs::write(&path, "{\"nextAction\": ").unwrap();
    failure(&["status"]);
    let paused =
        json!({"nextAction":"/junji refine","tasks":[{"id":"P0","title":"A","status":"todo"}]})
            .to_string();
    fs::write(&path, &paused).unwrap();
    assert!(failure(&["move"]).contains("/junji refine"));
    let two = json!({"nextAction":"/junji next","tasks":[
        {"id":"P0","title":"A","status":"building"},
        {"id":"P1","title":"B","status":"sealing"}]})
    .to_string();
    fs::write(&path, &two).unwrap();
    assert!(failure(&["move"]).contains("Multiple phases"));
    fs::write(tmp.path().join("BACKLOG.md"), "# legacy\n").unwrap();
    assert!(failure(&["status"]).contains("BACKLOG.md"));
    assert_eq!(fs::read_to_string(&path).unwrap(), two);
}
