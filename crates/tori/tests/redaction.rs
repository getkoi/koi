//! Sensor: a secret planted in the process environment never reaches a
//! consumer through any `ProgressEvent` the emitter produces — every string
//! field of every variant, including the structured ones (ADR-0069). A new
//! text-bearing variant or field must be planted here too.
//!
//! Its own test binary (one process, one test) so the environment is set before
//! the redactor reads it once.

use tori::{
    progress_channel, BlockKind, CommandInfo, CommandList, ConfigValue, DiffPreview, NonTextBlock,
    PlanEntry, PlanPriority, PlanSnapshot, PlanStatus, ProgressEmitter, ProgressEvent, SessionInfo,
    ToolCallEvent, ToolContent, ToolKind, ToolLocation, ToolStatus,
};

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
    // Every string field of every structured variant (ADR-0069) carries it.
    let block = || NonTextBlock {
        kind: BlockKind::Resource,
        mime_type: Some(format!("text/{SECRET}")),
        uri: Some(format!("file:///{SECRET}.env")),
        name: Some(SECRET.to_string()),
        text: Some(format!("API_TOKEN={SECRET}\n")),
        truncated: false,
    };
    em.emit(ProgressEvent::ToolCall(ToolCallEvent {
        id: format!("call-{SECRET}"),
        started: true,
        title: Some(format!("curl -H 'X-Token: {SECRET}'")),
        kind: Some(ToolKind::Edit),
        status: Some(ToolStatus::Completed),
        locations: Some(vec![ToolLocation {
            path: format!("/tmp/{SECRET}/notes.md"),
            line: Some(3),
        }]),
        content: Some(vec![
            ToolContent::Text {
                text: format!("output {SECRET}"),
                truncated: false,
            },
            // The secret straddles the diff cap, so a cut-then-redact would leak half.
            ToolContent::Diff(DiffPreview::new(
                format!("/srv/{SECRET}.rs"),
                Some(format!("let key = \"{SECRET}\";\n")),
                format!(
                    "{}{SECRET}\n",
                    "x".repeat(tori::events::DIFF_SIDE_BYTES - SECRET.len() / 2)
                ),
            )),
            ToolContent::Block(block()),
        ]),
    }));
    em.emit(ProgressEvent::NonTextContent {
        thought: false,
        block: block(),
    });
    em.emit(ProgressEvent::Plan(PlanSnapshot {
        entries: vec![PlanEntry {
            content: format!("rotate {SECRET}"),
            priority: PlanPriority::High,
            status: PlanStatus::InProgress,
        }],
        truncated: false,
    }));
    em.emit(ProgressEvent::SessionInfo(SessionInfo {
        title: Some(Some(format!("Fix {SECRET}"))),
        updated_at: Some(Some(SECRET.to_string())),
    }));
    em.emit(ProgressEvent::AvailableCommands(CommandList {
        commands: vec![CommandInfo {
            name: SECRET.to_string(),
            description: format!("uses {SECRET}"),
            hint: Some(SECRET.to_string()),
        }],
        truncated: false,
    }));
    em.emit(ProgressEvent::Mode {
        id: SECRET.to_string(),
        name: Some(SECRET.to_string()),
    });
    em.emit(ProgressEvent::ConfigChanged(vec![ConfigValue {
        id: SECRET.to_string(),
        name: SECRET.to_string(),
        category: Some(SECRET.to_string()),
        value: SECRET.to_string(),
    }]));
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
    let mut structured = 0;
    while let Some(ev) = rx.recv().await {
        n += 1;
        if !matches!(
            ev,
            ProgressEvent::AgentText(_)
                | ProgressEvent::Thought(_)
                | ProgressEvent::Notice(_)
                | ProgressEvent::Raw(_)
        ) {
            structured += 1;
        }
        let text = format!("{ev:?}");
        assert!(!text.contains(SECRET), "secret leaked: {text}");
        // Half a secret is a leak too (a cap cut before redaction leaves one).
        assert!(
            !text.contains(&SECRET[..SECRET.len() / 2]),
            "part of the secret leaked: {text}"
        );
        assert!(!text.contains("\\u{1b}"), "escape leaked: {text}");
    }
    assert!(n > 0, "expected events");
    assert_eq!(structured, 7, "every structured variant was checked");
    assert_eq!(tori::redact(&format!("x {SECRET} y")), "x [redacted] y");
}
