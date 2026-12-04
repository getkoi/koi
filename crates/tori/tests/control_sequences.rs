//! Sensor: a terminal control sequence planted in agent text never reaches a
//! consumer through any `ProgressEvent` the emitter produces — every string
//! field of every variant, including the structured ones (ADR-0069) — nor
//! through a `ToriError` message. A new text-bearing variant, field or error
//! path must be planted here too.
//!
//! Tori strips control sequences only; it does not filter content
//! (`crates/tori/SECURITY.md`).

use std::collections::BTreeMap;
use std::path::PathBuf;
use tori::{
    progress_channel, AgentLaunch, BlockKind, CommandInfo, CommandList, ConfigValue, DiffPreview,
    FixedLaunches, NonTextBlock, PlanEntry, PlanPriority, PlanSnapshot, PlanStatus,
    ProgressEmitter, ProgressEvent, ResolveAgent, SessionInfo, ToolCallEvent, ToolContent,
    ToolKind, ToolLocation, ToolStatus,
};

/// A window-title OSC, a colour CSI, a C1 CSI (clear screen), a BEL and a NUL.
const PLANT: &str = "\u{1b}]0;koi-planted-title\u{7}\u{1b}[1;31m\u{9b}2J\u{7}\u{0}";

/// What `{:?}` shows for each planted control character, plus the OSC payload.
const LEAKS: &[&str] = &["\\u{1b}", "\\u{7}", "\\u{9b}", "\\0", "koi-planted-title"];

fn assert_clean(what: &str, text: &str) {
    for leak in LEAKS {
        assert!(!text.contains(leak), "{leak} leaked in {what}: {text}");
    }
}

#[tokio::test]
async fn planted_control_sequences_never_appear_in_events_or_errors() {
    let (tx, mut rx) = progress_channel();
    let em = ProgressEmitter::new(tx);

    // Agent text with the sequences split across chunk boundaries at every offset.
    let line = format!("using {PLANT} for the call\n");
    for i in (1..line.len()).filter(|&i| line.is_char_boundary(i)) {
        em.emit(ProgressEvent::AgentText(line[..i].to_string()));
        em.emit(ProgressEvent::AgentText(line[i..].to_string()));
    }
    for chunk in ["thinking about ", &PLANT[..9], &PLANT[9..], " now"] {
        em.emit(ProgressEvent::Thought(chunk.to_string()));
    }
    // Every string field of every structured variant (ADR-0069) carries it.
    let block = || NonTextBlock {
        kind: BlockKind::Resource,
        mime_type: Some(format!("text/{PLANT}")),
        uri: Some(format!("file:///{PLANT}.env")),
        name: Some(PLANT.to_string()),
        text: Some(format!("API_TOKEN={PLANT}\n")),
        truncated: false,
    };
    em.emit(ProgressEvent::ToolCall(ToolCallEvent {
        id: format!("call-{PLANT}"),
        started: true,
        title: Some(format!("curl -H 'X-Token: {PLANT}'")),
        kind: Some(ToolKind::Edit),
        status: Some(ToolStatus::Completed),
        locations: Some(vec![ToolLocation {
            path: format!("/tmp/{PLANT}/notes.md"),
            line: Some(3),
        }]),
        content: Some(vec![
            ToolContent::Text {
                text: format!("output {PLANT}"),
                truncated: false,
            },
            // The sequences straddle the diff cap: stripped first, then cut.
            ToolContent::Diff(DiffPreview::new(
                format!("/srv/{PLANT}.rs"),
                Some(format!("let key = \"{PLANT}\";\n")),
                format!("{}{PLANT}\n", "x".repeat(tori::events::DIFF_SIDE_BYTES - 6)),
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
            content: format!("rotate {PLANT}"),
            priority: PlanPriority::High,
            status: PlanStatus::InProgress,
        }],
        truncated: false,
    }));
    em.emit(ProgressEvent::SessionInfo(SessionInfo {
        title: Some(Some(format!("Fix {PLANT}"))),
        updated_at: Some(Some(PLANT.to_string())),
    }));
    em.emit(ProgressEvent::AvailableCommands(CommandList {
        commands: vec![CommandInfo {
            name: PLANT.to_string(),
            description: format!("uses {PLANT}"),
            hint: Some(PLANT.to_string()),
        }],
        truncated: false,
    }));
    em.emit(ProgressEvent::Mode {
        id: PLANT.to_string(),
        name: Some(PLANT.to_string()),
    });
    em.emit(ProgressEvent::ConfigChanged(vec![ConfigValue {
        id: PLANT.to_string(),
        name: PLANT.to_string(),
        category: Some(PLANT.to_string()),
        value: PLANT.to_string(),
    }]));
    em.emit(ProgressEvent::Notice(format!(
        "error: auth failed for {PLANT}"
    )));
    // The shape the connector re-emits for the adapter's stderr tail.
    em.emit(ProgressEvent::Raw(format!(
        "stderr: \u{1b}[31mfatal\u{1b}[0m invalid key {PLANT}"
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
        assert_clean("event", &format!("{ev:?}"));
    }
    assert!(n > 0, "expected events");
    assert_eq!(structured, 7, "every structured variant was checked");
    assert_eq!(tori::sanitize(&format!("x {PLANT}y")), "x y");

    // Error paths: an agent name or program path carrying the sequences.
    let agent = format!("agent{PLANT}");
    let err = FixedLaunches::default().resolve(&agent).unwrap_err();
    assert_clean("resolver error", &format!("{err:?}"));
    let launch = AgentLaunch {
        program: PathBuf::from(format!("relative{PLANT}")),
        args: Vec::new(),
        env: BTreeMap::new(),
    };
    assert_clean(
        "launch error",
        &format!("{:?}", launch.check(&agent).unwrap_err()),
    );
    let launch = AgentLaunch {
        program: PathBuf::from(format!("/nonexistent/koi{PLANT}")),
        ..launch
    };
    assert_clean(
        "missing program error",
        &format!("{:?}", launch.check(&agent).unwrap_err()),
    );
}
