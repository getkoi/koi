//! One-line summaries of Tori's structured progress events (tool-call
//! lifecycle, plan, session info, commands, mode, config, non-text blocks;
//! ADR-0069), shared by the TUI stream and headless output.
//!
//! Deliberately minimal: a compact line per event that is worth a line, nothing
//! for intermediate tool-call statuses. Richer views (tool-call lifecycle, diff
//! view, plan checklist, session title) replace this later. Payloads arrive
//! already redacted and bounded by Tori; headless redacts again what it prints.

use tori::{ProgressEvent, ToolContent, ToolKind, ToolStatus};

/// How a summary line is shown: like a tool call, a file edit, or a notice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineKind {
    Tool,
    File,
    Notice,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub kind: LineKind,
    pub text: String,
}

fn line(kind: LineKind, text: String) -> Option<Line> {
    Some(Line { kind, text })
}

/// Most command names listed in the one-line command summary.
const COMMAND_NAMES_SHOWN: usize = 5;

/// The summary line for a structured event, or `None` when it is not worth a
/// line (an intermediate tool-call status, an empty change) or the event is
/// not one of the structured kinds.
pub fn describe(ev: &ProgressEvent) -> Option<Line> {
    match ev {
        ProgressEvent::ToolCall(tc) => {
            let diff = tc.first_diff();
            if tc.status == Some(ToolStatus::Failed) {
                let title = tc.title.as_deref().unwrap_or("tool");
                return line(LineKind::Notice, format!("✗ {title} failed"));
            }
            if tc.started {
                let edited = tc
                    .locations
                    .iter()
                    .flatten()
                    .next()
                    .map(|l| l.path.clone())
                    .or_else(|| diff.map(|d| d.path.clone()));
                if tc.kind == Some(ToolKind::Edit) {
                    if let Some(path) = edited {
                        return line(LineKind::File, path);
                    }
                }
                let title = tc.title.clone().unwrap_or_default();
                return match tc.kind {
                    Some(kind) if kind != ToolKind::Other => {
                        line(LineKind::Tool, format!("{title} · {}", kind.as_str()))
                    }
                    _ => line(LineKind::Tool, title),
                };
            }
            let d = diff?;
            let omitted = tc
                .content
                .iter()
                .flatten()
                .any(|c| matches!(c, ToolContent::Omitted { .. }));
            line(
                LineKind::File,
                format!(
                    "{} · +{} −{}{}",
                    d.path,
                    d.new_lines,
                    d.old_lines,
                    if d.truncated || omitted {
                        " (preview cut)"
                    } else {
                        ""
                    }
                ),
            )
        }
        ProgressEvent::NonTextContent { thought, block } => {
            let mut text = format!(
                "{}{} block",
                if *thought { "reasoning " } else { "" },
                block.kind.as_str()
            );
            for part in [&block.mime_type, &block.name, &block.uri]
                .into_iter()
                .flatten()
            {
                text.push_str(" · ");
                text.push_str(part);
            }
            line(LineKind::Notice, text)
        }
        ProgressEvent::Plan(plan) => {
            let (done, total) = plan.progress();
            let now = plan
                .entries
                .iter()
                .find(|e| e.status == tori::PlanStatus::InProgress)
                .map(|e| format!(" · now: {}", e.content))
                .unwrap_or_default();
            line(LineKind::Notice, format!("plan {done}/{total} done{now}"))
        }
        ProgressEvent::SessionInfo(info) => match &info.title {
            Some(Some(title)) => line(LineKind::Notice, format!("session title: {title}")),
            Some(None) => line(LineKind::Notice, "session title cleared".into()),
            None => None,
        },
        ProgressEvent::AvailableCommands(list) => {
            let mut names: Vec<String> = list
                .commands
                .iter()
                .take(COMMAND_NAMES_SHOWN)
                .map(|c| format!("/{}", c.name))
                .collect();
            if list.commands.len() > COMMAND_NAMES_SHOWN || list.truncated {
                names.push("…".into());
            }
            let n = list.commands.len();
            line(
                LineKind::Notice,
                format!(
                    "{n} command{}{}{}",
                    if n == 1 { "" } else { "s" },
                    if names.is_empty() { "" } else { ": " },
                    names.join(" ")
                ),
            )
        }
        ProgressEvent::Mode { id, name } => line(
            LineKind::Notice,
            format!("mode: {}", name.as_deref().unwrap_or(id)),
        ),
        ProgressEvent::ConfigChanged(values) if !values.is_empty() => line(
            LineKind::Notice,
            values
                .iter()
                .map(|v| format!("{}: {}", v.name, v.value))
                .collect::<Vec<_>>()
                .join(", "),
        ),
        _ => None,
    }
}

/// A structured event that gets no line (e.g. an intermediate tool-call
/// status): it shows the agent is alive but must not break a streamed line.
pub fn is_silent(ev: &ProgressEvent) -> bool {
    matches!(
        ev,
        ProgressEvent::ToolCall(_)
            | ProgressEvent::NonTextContent { .. }
            | ProgressEvent::Plan(_)
            | ProgressEvent::SessionInfo(_)
            | ProgressEvent::AvailableCommands(_)
            | ProgressEvent::Mode { .. }
            | ProgressEvent::ConfigChanged(_)
    ) && describe(ev).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tori::{DiffPreview, ToolCallEvent, ToolLocation};

    fn call(started: bool, status: ToolStatus) -> ToolCallEvent {
        ToolCallEvent {
            id: "c1".into(),
            started,
            title: started.then(|| "Edit config.json".into()),
            kind: started.then_some(ToolKind::Edit),
            status: Some(status),
            locations: started.then(|| {
                vec![ToolLocation {
                    path: "config.json".into(),
                    line: None,
                }]
            }),
            content: None,
        }
    }

    #[test]
    fn tool_lifecycle_lines_start_diff_and_failure_only() {
        let start = ProgressEvent::ToolCall(call(true, ToolStatus::Pending));
        assert_eq!(
            describe(&start),
            Some(Line {
                kind: LineKind::File,
                text: "config.json".into()
            })
        );
        let running = ProgressEvent::ToolCall(call(false, ToolStatus::InProgress));
        assert!(describe(&running).is_none());
        assert!(is_silent(&running));
        let mut done = call(false, ToolStatus::Completed);
        done.content = Some(vec![ToolContent::Diff(DiffPreview::new(
            "config.json".into(),
            Some("a\n".into()),
            "a\nb\n".into(),
        ))]);
        assert_eq!(
            describe(&ProgressEvent::ToolCall(done)).unwrap().text,
            "config.json · +2 −1"
        );
        let failed = ProgressEvent::ToolCall(call(false, ToolStatus::Failed));
        assert_eq!(describe(&failed).unwrap().text, "✗ tool failed");
        let mut run = call(true, ToolStatus::Pending);
        run.kind = Some(ToolKind::Execute);
        run.title = Some("cargo test".into());
        assert_eq!(
            describe(&ProgressEvent::ToolCall(run)),
            Some(Line {
                kind: LineKind::Tool,
                text: "cargo test · execute".into()
            })
        );
    }

    #[test]
    fn other_structured_events_get_one_compact_line() {
        let plan = ProgressEvent::Plan(tori::PlanSnapshot {
            entries: vec![
                tori::PlanEntry {
                    content: "read".into(),
                    priority: tori::PlanPriority::High,
                    status: tori::PlanStatus::Completed,
                },
                tori::PlanEntry {
                    content: "write".into(),
                    priority: tori::PlanPriority::Low,
                    status: tori::PlanStatus::InProgress,
                },
            ],
            truncated: false,
        });
        assert_eq!(describe(&plan).unwrap().text, "plan 1/2 done · now: write");
        let mode = ProgressEvent::Mode {
            id: "code".into(),
            name: None,
        };
        assert_eq!(describe(&mode).unwrap().text, "mode: code");
        let untitled = ProgressEvent::SessionInfo(tori::SessionInfo {
            title: None,
            updated_at: Some(Some("2026-12-04T00:00:00Z".into())),
        });
        assert!(is_silent(&untitled));
        assert!(!is_silent(&ProgressEvent::AgentText("x".into())));
    }
}
