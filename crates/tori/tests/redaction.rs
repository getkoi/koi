//! Sensor: a secret planted in the process environment never reaches a
//! consumer through any `ProgressEvent` the emitter produces.
//!
//! Its own test binary (one process, one test) so the environment is set before
//! the redactor reads it once.

use tori::{progress_channel, ProgressEmitter, ProgressEvent};

const SECRET: &str = "koi-planted-Secret-9f3a7c21";

#[tokio::test]
async fn planted_env_secret_never_appears_in_emitted_events() {
    // Edition 2021: `set_var` is safe. Set before anything calls `redact`.
    std::env::set_var("KOI_TEST_API_TOKEN", SECRET);

    let (tx, mut rx) = progress_channel();
    let em = ProgressEmitter::new(tx);

    // Agent text with the secret split across chunk boundaries at every offset.
    let line = format!("using token {SECRET} for the call\n");
    for i in 1..line.len() {
        em.emit(ProgressEvent::AgentText(line[..i].to_string()));
        em.emit(ProgressEvent::AgentText(line[i..].to_string()));
    }
    for chunk in ["thinking about ", &SECRET[..9], &SECRET[9..], " now"] {
        em.emit(ProgressEvent::Thought(chunk.to_string()));
    }
    em.emit(ProgressEvent::ToolCall {
        name: format!("curl -H 'X-Token: {SECRET}'"),
        detail: SECRET.to_string(),
    });
    em.emit(ProgressEvent::FileEdit {
        path: format!("/tmp/{SECRET}/notes.md"),
    });
    em.emit(ProgressEvent::Notice(format!(
        "error: auth failed for {SECRET}"
    )));
    // The shape the connector re-emits for the adapter's stderr tail.
    em.emit(ProgressEvent::Raw(format!(
        "stderr: \u{1b}[31mfatal\u{1b}[0m invalid key {SECRET}"
    )));
    em.flush();
    drop(em);

    let mut n = 0;
    while let Some(ev) = rx.recv().await {
        n += 1;
        let text = format!("{ev:?}");
        assert!(!text.contains(SECRET), "secret leaked: {text}");
        assert!(!text.contains("\\u{1b}"), "escape leaked: {text}");
    }
    assert!(n > 0, "expected events");
    assert_eq!(tori::redact(&format!("x {SECRET} y")), "x [redacted] y");
}
