//! `koi baku` CLI behaviour: read-only views of the session folders the baku skill writes.

use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const INDEX: &str = "\
# Baku session

Started: 2026-12-09 10:00 · Directory: /work/koi

## Threads

| id | state | title | where it stands |
| --- | --- | --- | --- |
| notices | ripe | Notices | One line per reply |

## Runs

| id | kind | state | thread | repository | branch | result |
| --- | --- | --- | --- | --- | --- | --- |
| r1 | plan | waiting | notices | /work/koi | baku/notices-r1 | Plan written |

## Pending

| id | run | thread | decision |
| --- | --- | --- | --- |
| p1 | r1 | notices | Which spec format? |
";

fn koi(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_koi"))
        .arg("baku")
        .args(args)
        .env("KOI_BAKU_DIR", dir)
        .env("KOI_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap()
}

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).unwrap()
}

fn session(root: &Path, id: &str) {
    let dir = root.join(id);
    fs::create_dir_all(dir.join("threads")).unwrap();
    fs::create_dir_all(dir.join("briefs")).unwrap();
    fs::write(dir.join("INDEX.md"), INDEX).unwrap();
    fs::write(dir.join("threads/notices.md"), "# Notices\n\nThe thread.\n").unwrap();
    fs::write(dir.join("briefs/notices.md"), "# Add notices\n").unwrap();
    fs::write(
        dir.join("ARCHIVE.md"),
        "## Threads\n\n| id | state | title | where it stands |\n| --- | --- | --- | --- |\n\
         | old | harvested | Old | Brief written |\n",
    )
    .unwrap();
}

#[test]
fn an_empty_home_says_how_to_start_a_session() {
    let root = tempfile::tempdir().unwrap();
    let out = koi(root.path(), &[]);
    assert_eq!(out.status.code(), Some(0));
    assert!(stdout(&out).contains("Run /baku"), "{}", stdout(&out));
    let out = koi(root.path(), &["show"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no baku sessions"));
}

#[test]
fn list_show_thread_and_brief_read_a_session_and_leave_it_unchanged() {
    let root = tempfile::tempdir().unwrap();
    session(root.path(), "e90463d4-aaaa");
    let before = fs::read_to_string(root.path().join("e90463d4-aaaa/INDEX.md")).unwrap();

    let list = stdout(&koi(root.path(), &[]));
    assert!(
        list.contains("e90463d4-aaaa") && list.contains("1 thread (1 ripe) · 1 run · 1 pending"),
        "{list}"
    );
    let json: Value =
        serde_json::from_str(&stdout(&koi(root.path(), &["list", "--json"]))).unwrap();
    assert_eq!(json[0]["runs"][0]["branch"], "baku/notices-r1");

    let show = stdout(&koi(root.path(), &["show", "e904"]));
    assert!(show.contains("Session e90463d4-aaaa"), "{show}");
    assert!(
        show.contains("p1  r1  notices  Which spec format?"),
        "{show}"
    );
    let json: Value =
        serde_json::from_str(&stdout(&koi(root.path(), &["show", "--json"]))).unwrap();
    assert_eq!(json["pending"][0]["decision"], "Which spec format?");
    assert_eq!(json["archived_threads"][0]["id"], "old");
    assert!(show.contains("Archived: 1 thread, 0 runs."), "{show}");
    let all = stdout(&koi(root.path(), &["show", "--all"]));
    assert!(all.contains("harvested  old  Old  Brief written"), "{all}");

    assert_eq!(
        stdout(&koi(root.path(), &["thread", "notices"])),
        "# Notices\n\nThe thread.\n"
    );
    assert_eq!(
        stdout(&koi(root.path(), &["brief", "notices", "--session", "e9"])),
        "# Add notices\n"
    );
    let missing = koi(root.path(), &["thread", "nope"]);
    assert_eq!(missing.status.code(), Some(1));
    assert_eq!(koi(root.path(), &["show", "zzz"]).status.code(), Some(1));

    assert_eq!(
        fs::read_to_string(root.path().join("e90463d4-aaaa/INDEX.md")).unwrap(),
        before
    );
}

#[test]
fn without_a_folder_named_the_sessions_of_this_directory_are_read() {
    let root = tempfile::tempdir().unwrap();
    session(&root.path().join(".baku"), "e90463d4-aaaa");
    let deep = root.path().join("src/deep");
    fs::create_dir_all(&deep).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_koi"))
        .arg("baku")
        .current_dir(&deep)
        .env_remove("KOI_BAKU_DIR")
        .env("KOI_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap();
    assert!(stdout(&out).contains("e90463d4-aaaa"), "{}", stdout(&out));
}
