use std::fs;
use std::io::BufRead;
use std::path::Path;
use std::process::{Command, Output};

use eventsource_stream::Eventsource;
use futures_util::StreamExt;
use orihon::artifact::{ArtifactId, SourceRevision};
use orihon::server::{descriptor_path, read_descriptor};
use tempfile::TempDir;

#[tokio::test]
async fn clean_project_runs_init_ignore_new_check_open_feedback_reuse_and_stop() {
    let project = TempDir::new().expect("project");
    let runtime = TempDir::new().expect("runtime");

    assert_success(&run(project.path(), runtime.path(), &["init"]));
    assert_success(&run(project.path(), runtime.path(), &["ignore", "--yes"]));
    assert_success(&run(
        project.path(),
        runtime.path(),
        &[
            "new",
            "first-review",
            "--archetype",
            "proposal",
            "--title",
            "First review",
        ],
    ));
    assert_success(&run(
        project.path(),
        runtime.path(),
        &[
            "check",
            ".koi/orihon/artifacts/drafts/first-review",
            "--format",
            "json",
        ],
    ));

    let opened = run(
        project.path(),
        runtime.path(),
        &["open", "first-review", "--no-browser"],
    );
    assert_success(&opened);
    let opened_text = String::from_utf8_lossy(&opened.stdout);
    assert!(opened_text.starts_with("opened http://127.0.0.1:"));
    let reader_url = opened_text
        .split_whitespace()
        .nth(1)
        .expect("reader URL")
        .split('?')
        .next()
        .expect("base URL")
        .trim_end_matches('/');

    reqwest::Client::new()
        .post(format!("{reader_url}/v1/artifacts/first-review/batches"))
        .json(&serde_json::json!({
            "items": [{
                "kind": "response",
                "question_id": "first-review-question",
                "value": "continue"
            }]
        }))
        .send()
        .await
        .expect("submit feedback")
        .error_for_status()
        .expect("accepted feedback");

    let feedback = run(
        project.path(),
        runtime.path(),
        &["feedback", "first-review", "--format", "jsonl"],
    );
    assert_success(&feedback);
    assert!(String::from_utf8_lossy(&feedback.stdout).contains("\"type\":\"batch_submitted\""));

    let timed_out = run(
        project.path(),
        runtime.path(),
        &[
            "feedback",
            "first-review",
            "--since",
            "1",
            "--wait",
            "100ms",
        ],
    );
    assert_success(&timed_out);
    assert!(timed_out.stdout.is_empty());

    let waiting = Command::new(env!("CARGO_BIN_EXE_orihon"))
        .arg("--repo")
        .arg(project.path())
        .args(["feedback", "first-review", "--since", "1", "--wait", "2s"])
        .current_dir(project.path())
        .env("ORIHON_RUNTIME_DIR", runtime.path())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("waiting feedback process");
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    reqwest::Client::new()
        .post(format!("{reader_url}/v1/artifacts/first-review/batches"))
        .json(&serde_json::json!({
            "items": [{
                "kind": "response",
                "question_id": "first-review-question",
                "value": "bounded-wait"
            }]
        }))
        .send()
        .await
        .expect("submit waited feedback")
        .error_for_status()
        .expect("accepted waited feedback");
    let waited = waiting.wait_with_output().expect("wait output");
    assert_success(&waited);
    assert!(String::from_utf8_lossy(&waited.stdout).contains("\"seq\":2"));

    let mut watcher = Command::new(env!("CARGO_BIN_EXE_orihon"))
        .arg("--repo")
        .arg(project.path())
        .args(["watch", "first-review", "--since", "2"])
        .current_dir(project.path())
        .env("ORIHON_RUNTIME_DIR", runtime.path())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("watch process");
    let stdout = watcher.stdout.take().expect("watch stdout");
    let (line_sender, line_receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = std::io::BufReader::new(stdout).read_line(&mut line);
        let _ = line_sender.send(line);
    });
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    reqwest::Client::new()
        .post(format!("{reader_url}/v1/artifacts/first-review/batches"))
        .json(&serde_json::json!({
            "items": [{
                "kind": "response",
                "question_id": "first-review-question",
                "value": "watch"
            }]
        }))
        .send()
        .await
        .expect("submit watched feedback")
        .error_for_status()
        .expect("accepted watched feedback");
    let watched = line_receiver
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("watched line");
    watcher.kill().expect("stop watcher");
    let _ = watcher.wait();
    assert!(watched.contains("\"seq\":3"), "{watched}");

    let source_path = project
        .path()
        .join(".koi/orihon/artifacts/drafts/first-review/artifact.mdx");
    let events_response = reqwest::Client::new()
        .get(format!("{reader_url}/v1/artifacts/first-review/events"))
        .send()
        .await
        .expect("events response")
        .error_for_status()
        .expect("events status");
    let mut event_stream = events_response.bytes_stream().eventsource();
    let updated_source = fs::read_to_string(&source_path)
        .expect("source")
        .replace("First review", "Updated review");
    fs::write(&source_path, &updated_source).expect("valid source update");
    let revision_event = tokio::time::timeout(std::time::Duration::from_secs(2), async {
        while let Some(event) = event_stream.next().await {
            let event = event.expect("SSE event");
            if event.event == "revision_changed" {
                return event;
            }
        }
        panic!("revision stream ended")
    })
    .await
    .expect("revision event");
    assert!(revision_event.data.contains("sha256:"));
    let mut live_source = String::new();
    for _ in 0..30 {
        live_source = reqwest::get(format!("{reader_url}/v1/artifacts/first-review/source"))
            .await
            .expect("source response")
            .text()
            .await
            .expect("source text");
        if live_source.contains("Updated review") {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(live_source.contains("Updated review"));
    let descriptor = read_descriptor(
        &descriptor_path(
            runtime.path(),
            project.path(),
            &ArtifactId::parse("first-review").expect("id"),
        )
        .expect("descriptor path"),
    )
    .expect("updated descriptor");
    assert_eq!(
        descriptor.source_revision,
        SourceRevision::from_bytes(updated_source.as_bytes())
    );
    fs::write(
        project
            .path()
            .join(".koi/orihon/artifacts/drafts/first-review/assets/new.svg"),
        "<svg />",
    )
    .expect("asset update");
    let asset_event = tokio::time::timeout(std::time::Duration::from_secs(2), async {
        while let Some(event) = event_stream.next().await {
            let event = event.expect("asset SSE event");
            if event.event == "revision_changed" {
                return event;
            }
        }
        panic!("asset stream ended")
    })
    .await
    .expect("asset reload event");
    assert!(asset_event
        .data
        .contains(descriptor.source_revision.as_str()));

    fs::write(&source_path, "{dangerous()}").expect("invalid source update");
    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    let retained = reqwest::get(format!("{reader_url}/v1/artifacts/first-review/source"))
        .await
        .expect("retained response")
        .text()
        .await
        .expect("retained source");
    let diagnostics: serde_json::Value = reqwest::get(format!(
        "{reader_url}/v1/artifacts/first-review/diagnostics"
    ))
    .await
    .expect("diagnostics response")
    .json()
    .await
    .expect("diagnostics JSON");
    assert!(retained.contains("Updated review"));
    assert_eq!(diagnostics[0]["rule"], "orihon/no-expression");

    let reused = run(
        project.path(),
        runtime.path(),
        &["open", "first-review", "--no-browser"],
    );
    assert_success(&reused);
    assert!(String::from_utf8_lossy(&reused.stdout).starts_with("reused http://127.0.0.1:"));

    let stopped = run(project.path(), runtime.path(), &["stop", "first-review"]);
    assert_success(&stopped);
    assert_eq!(String::from_utf8_lossy(&stopped.stdout).trim(), "stopped");

    let feedback_closed = run(
        project.path(),
        runtime.path(),
        &["feedback", "first-review", "--format", "jsonl"],
    );
    assert!(
        !feedback_closed.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&feedback_closed.stdout),
        String::from_utf8_lossy(&feedback_closed.stderr)
    );
    assert!(
        String::from_utf8_lossy(&feedback_closed.stderr).contains("artifact is not open"),
        "stderr:\n{}",
        String::from_utf8_lossy(&feedback_closed.stderr)
    );
}

fn run(project: &Path, runtime: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_orihon"))
        .arg("--repo")
        .arg(project)
        .args(arguments)
        .current_dir(project)
        .env("ORIHON_RUNTIME_DIR", runtime)
        .output()
        .expect("run orihon")
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
