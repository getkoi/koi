//! The Cockpit detail pane for a **focused phase** other than the streamed one. It
//! shows disk records only — the BACKLOG entry, ledger rows and the phase plan — and
//! never a transcript: the agent stream is a live monitor, not an archive (ADR-0025).
use super::*;

/// Disk records behind one focused phase, re-read when focus, the backlog or the
/// ledger changes.
pub(super) struct PhaseDetail {
    pub(super) id: String,
    plan: PlanSource,
    /// The body under the phase's BACKLOG heading (Seal's summary once `[done]`).
    backlog: Option<String>,
}

enum PlanSource {
    File { name: String, text: String },
    Missing,
    Unreadable(String),
}

impl PhaseDetail {
    pub(super) fn load(cfg: &RunConfig, phase: &Phase) -> Self {
        let plan = match crate::acts::existing_phase_plan(cfg, phase) {
            Ok(Some(path)) => match std::fs::read_to_string(&path) {
                Ok(text) => PlanSource::File {
                    name: path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    text,
                },
                Err(e) => PlanSource::Unreadable(format!("{}: {e}", path.display())),
            },
            Ok(None) => PlanSource::Missing,
            Err(e) => PlanSource::Unreadable(e.to_string()),
        };
        let backlog = std::fs::read_to_string(cfg.backlog_path())
            .ok()
            .and_then(|text| backlog::section(&text, &phase.id).map(str::to_string));
        Self {
            id: phase.id.clone(),
            plan,
            backlog,
        }
    }
}

pub(super) fn render(f: &mut Frame, s: &mut UiState, area: Rect, th: &Theme) {
    let Some(phase) = s.focused_phase().cloned() else {
        return;
    };
    if s.phase_detail.as_ref().is_none_or(|d| d.id != phase.id) {
        s.phase_detail = Some(PhaseDetail::load(&s.cfg, &phase));
    }
    let lines = s
        .phase_detail
        .as_ref()
        .map(|d| detail_lines(th, d, &s.ledger))
        .unwrap_or_default();

    let block = Block::bordered()
        .title(detail_title(th, &phase))
        .border_style(fg(th.border));
    let inner = block.inner(area);
    // A one-column gutter on the left; the right column belongs to the scrollbar so
    // wrapped text never sits under it.
    let text_area = Rect {
        x: inner.x.saturating_add(1),
        width: inner.width.saturating_sub(2),
        ..inner
    };
    let paragraph = Paragraph::new(lines).wrap(Wrap { trim: false });
    let n_lines = paragraph.line_count(text_area.width);
    s.detail_viewport_h = inner.height;
    s.detail_max_scroll = (n_lines as u16).saturating_sub(inner.height);
    s.detail_scroll = s.detail_scroll.min(s.detail_max_scroll);
    f.render_widget(block, area);
    f.render_widget(paragraph.scroll((s.detail_scroll, 0)), text_area);
    paint_overflow_scrollbars(
        f,
        inner,
        th,
        OverflowScroll {
            n_lines,
            viewport_h: inner.height,
            scroll_y: s.detail_scroll,
            content_w: 0,
            viewport_w: inner.width,
            scroll_x: 0,
        },
    );
}

/// ` phase · P2 · done · Esc live ` — which phase, and its BACKLOG status.
fn detail_title(th: &Theme, phase: &Phase) -> Line<'static> {
    let status = phase.status.tag().trim_matches(['[', ']']);
    let status_color = match phase.status {
        PhaseStatus::Done => th.done,
        PhaseStatus::Todo => th.mute,
        PhaseStatus::Planning | PhaseStatus::Building | PhaseStatus::Sealing => th.run,
    };
    let mut spans = vec![
        Span::styled(" phase ", bold(th.agent)),
        Span::styled(format!("· {} ", phase.id), fg(th.turn)),
        Span::styled(format!("· {status} "), bold(status_color)),
    ];
    if phase.gated {
        spans.push(Span::styled("· gated ", fg(th.halt)));
    }
    spans.push(Span::styled("· Esc live ", fg(th.mute)));
    Line::from(spans)
}

/// Summary first (BACKLOG entry, ledger rows), then the plan as written. Without a
/// plan file the BACKLOG entry stands in for it, under a "not planned yet" note.
fn detail_lines(th: &Theme, detail: &PhaseDetail, ledger: &[RunRecord]) -> Vec<Line<'static>> {
    let mut out = Vec::new();
    let backlog = detail.backlog.as_deref().filter(|b| !b.is_empty());
    let runs: Vec<Line<'static>> = ledger
        .iter()
        .filter(|r| r.kind.is_phase() && r.phase == detail.id)
        .map(|r| ledger_line(th, r))
        .collect();
    match &detail.plan {
        PlanSource::File { name, text } => {
            if let Some(body) = backlog {
                push_section(&mut out, th, "backlog");
                out.extend(markdown_lines(th, body));
            }
            if !runs.is_empty() {
                push_section(&mut out, th, "runs");
                out.extend(runs);
            }
            push_section(&mut out, th, &format!("plan · {name}"));
            out.extend(markdown_lines(th, text));
        }
        PlanSource::Missing | PlanSource::Unreadable(_) => {
            if !runs.is_empty() {
                push_section(&mut out, th, "runs");
                out.extend(runs);
            }
            let note = match &detail.plan {
                PlanSource::Unreadable(e) => format!("plan unreadable ({e}) · showing BACKLOG"),
                _ => "not planned yet · showing BACKLOG".to_string(),
            };
            if !out.is_empty() {
                out.push(Line::default());
            }
            out.push(Line::styled(
                note,
                fg(th.mute).add_modifier(Modifier::ITALIC),
            ));
            out.push(Line::default());
            match backlog {
                Some(body) => out.extend(markdown_lines(th, body)),
                None => out.push(Line::styled("no BACKLOG notes for this phase", fg(th.mute))),
            }
        }
    }
    out
}

fn push_section(out: &mut Vec<Line<'static>>, th: &Theme, label: &str) {
    if !out.is_empty() {
        out.push(Line::default());
    }
    out.push(Line::styled(label.to_string(), bold(th.turn)));
}

/// Light markdown styling, no parsing: accent headings, muted list markers and
/// fences, tinted fenced code. Unusual markdown degrades to plain text.
fn markdown_lines(th: &Theme, text: &str) -> Vec<Line<'static>> {
    let mut fenced = false;
    text.lines()
        .map(|line| {
            let trimmed = line.trim_start();
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                fenced = !fenced;
                return Line::styled(line.to_string(), fg(th.mute));
            }
            if fenced {
                return Line::styled(line.to_string(), fg(th.tool));
            }
            if trimmed.starts_with('#') {
                return Line::styled(line.to_string(), bold(th.turn));
            }
            match list_marker_len(trimmed) {
                Some(n) => {
                    let (marker, rest) = line.split_at(line.len() - trimmed.len() + n);
                    Line::from(vec![
                        Span::styled(marker.to_string(), fg(th.mute)),
                        Span::styled(rest.to_string(), fg(th.agent)),
                    ])
                }
                None => Line::styled(line.to_string(), fg(th.agent)),
            }
        })
        .collect()
}

/// Byte length of a leading `- `, `* `, `+ ` or `12. ` list marker.
fn list_marker_len(s: &str) -> Option<usize> {
    if ["- ", "* ", "+ "].iter().any(|m| s.starts_with(m)) {
        return Some(2);
    }
    let digits = s.bytes().take_while(u8::is_ascii_digit).count();
    (digits > 0 && s[digits..].starts_with(". ")).then_some(digits + 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_marker_len_covers_bullets_and_ordinals() {
        assert_eq!(
            ["- a", "* a", "12. a", "-a", "3.a", "plain"].map(list_marker_len),
            [Some(2), Some(2), Some(4), None, None, None]
        );
    }

    #[test]
    fn markdown_lines_keep_every_source_line() {
        let text = "# Title\n- item\n```\n# not a heading\n```\nprose";
        let rendered: Vec<String> = markdown_lines(&THEMES[0], text)
            .iter()
            .map(|l| l.to_string())
            .collect();
        assert_eq!(rendered, text.lines().collect::<Vec<_>>());
    }

    #[test]
    fn fenced_hash_lines_are_code_not_headings() {
        let th = &THEMES[0];
        let lines = markdown_lines(th, "```\n# shell comment\n```");
        assert_eq!(lines[1].style.fg, Some(th.tool));
    }
}
