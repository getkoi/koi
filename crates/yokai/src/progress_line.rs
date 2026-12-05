//! The cockpit's model of Tori's structured progress events (tool-call
//! lifecycle, plan, session info, commands, mode, config, non-text blocks;
//! ADR-0069), shared by the TUI stream and headless output.
//!
//! A [`Tracker`] folds the events of the live turn into state: one
//! [`ToolRow`] per tool-call id (title, kind, file and status accumulated
//! across the call's updates, with a short diff preview), the agent's plan,
//! the session title, the mode and how many commands the agent offers. Each
//! event yields at most one [`Update`] saying what changed, which the TUI turns
//! into a row it rewrites in place and headless into a compact line.
//!
//! Everything here is bounded (ADR-0025): at most [`TOOL_ROWS`] rows per turn
//! (finished rows are evicted first), [`PLAN_ROWS`] plan entries shown,
//! [`DIFF_PREVIEW_LINES`] preview lines of [`LINE_CHARS`] characters each. The
//! payloads already arrive sanitized (terminal control sequences stripped) and
//! bounded by Tori; headless sanitizes again whatever it prints.

use std::collections::VecDeque;
use tori::{DiffPreview, PlanStatus, ProgressEvent, ToolContent, ToolKind, ToolStatus};

/// Most tool-call rows one turn keeps.
pub const TOOL_ROWS: usize = 64;
/// Most plan entries shown; finished ones are dropped first.
pub const PLAN_ROWS: usize = 12;
/// Most `−`/`+` lines in a diff preview.
pub const DIFF_PREVIEW_LINES: usize = 4;
/// Most characters of any one shown line (title, path, preview line).
pub const LINE_CHARS: usize = 160;

/// Where a tool-call row stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowStatus {
    Pending,
    Running,
    Done,
    Failed,
    /// The turn ended (finished, aborted or killed) before the call did.
    Cancelled,
}

impl RowStatus {
    fn from_tool(s: ToolStatus) -> Self {
        match s {
            ToolStatus::Pending => RowStatus::Pending,
            ToolStatus::InProgress => RowStatus::Running,
            ToolStatus::Completed => RowStatus::Done,
            ToolStatus::Failed => RowStatus::Failed,
        }
    }

    pub fn is_finished(&self) -> bool {
        matches!(
            self,
            RowStatus::Done | RowStatus::Failed | RowStatus::Cancelled
        )
    }

    /// The glyph shown before a row.
    pub fn mark(&self) -> &'static str {
        match self {
            RowStatus::Pending => "·",
            RowStatus::Running => "⚙",
            RowStatus::Done => "✓",
            RowStatus::Failed => "✗",
            RowStatus::Cancelled => "⊘",
        }
    }
}

/// A diff reduced to what a row shows: counts and a few changed lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffView {
    pub path: String,
    /// Lines in the agent's full new / old texts.
    pub added: usize,
    pub removed: usize,
    pub new_file: bool,
    /// `('-' | '+', line)` pairs, at most [`DIFF_PREVIEW_LINES`].
    pub lines: Vec<(char, String)>,
    /// The preview leaves changed lines out (or Tori cut the texts).
    pub cut: bool,
}

impl DiffView {
    fn new(d: &DiffPreview, omitted: bool) -> Self {
        let old: Vec<&str> = d.old_text.as_deref().unwrap_or("").lines().collect();
        let new: Vec<&str> = d.new_text.lines().collect();
        let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
        // A cut text ends early, so its tail is not the file's tail: only strip
        // a common suffix when both sides are whole.
        let suffix = if d.truncated {
            0
        } else {
            old[prefix..]
                .iter()
                .rev()
                .zip(new[prefix..].iter().rev())
                .take_while(|(a, b)| a == b)
                .count()
        };
        let gone = &old[prefix..old.len() - suffix];
        let came = &new[prefix..new.len() - suffix];
        let minus = if came.is_empty() {
            DIFF_PREVIEW_LINES
        } else {
            DIFF_PREVIEW_LINES / 2
        }
        .min(gone.len());
        let plus = (DIFF_PREVIEW_LINES - minus).min(came.len());
        let lines: Vec<(char, String)> = gone[..minus]
            .iter()
            .map(|l| ('-', clip(l)))
            .chain(came[..plus].iter().map(|l| ('+', clip(l))))
            .collect();
        DiffView {
            path: clip(&d.path),
            added: d.new_lines,
            removed: d.old_lines,
            new_file: d.old_text.is_none(),
            cut: d.truncated || omitted || minus < gone.len() || plus < came.len(),
            lines,
        }
    }

    /// `+N −M`, `new file +N`, plus `· preview cut` when lines are left out.
    pub fn counts(&self) -> String {
        let mut s = if self.new_file {
            format!("new file +{}", self.added)
        } else {
            format!("+{} −{}", self.added, self.removed)
        };
        if self.cut {
            s.push_str(" · preview cut");
        }
        s
    }

    fn bytes(&self) -> usize {
        self.path.len() + self.lines.iter().map(|(_, l)| l.len() + 1).sum::<usize>()
    }
}

/// One tool call as the cockpit shows it, accumulated across its updates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolRow {
    pub id: String,
    pub title: String,
    pub kind: Option<ToolKind>,
    pub status: RowStatus,
    /// The first file the call touches.
    pub path: Option<String>,
    pub diff: Option<DiffView>,
}

impl ToolRow {
    /// The row's one-line text: title, then the file and kind when they add
    /// something, then the diff counts.
    pub fn text(&self) -> String {
        let mut s = if self.title.is_empty() {
            self.path.clone().unwrap_or_else(|| "tool".into())
        } else {
            self.title.clone()
        };
        // The file, unless the title already names it (agents often put a
        // relative path in the title and the absolute one in the location).
        if let Some(p) = &self.path {
            let name = p.rsplit('/').next().unwrap_or(p);
            if !s.contains(name) {
                s.push_str(" · ");
                s.push_str(p);
            }
        }
        // The kind, unless the title already says it ("Read …", "Edit …").
        match self.kind {
            Some(k)
                if k != ToolKind::Other
                    && k != ToolKind::Edit
                    && !s.to_lowercase().starts_with(k.as_str()) =>
            {
                s.push_str(" · ");
                s.push_str(k.as_str());
            }
            _ => {}
        }
        if let Some(d) = &self.diff {
            s.push_str(" · ");
            s.push_str(&d.counts());
        }
        match self.status {
            RowStatus::Failed => s.push_str(" · failed"),
            RowStatus::Cancelled => s.push_str(" · cancelled"),
            _ => {}
        }
        s
    }

    pub fn is_edit(&self) -> bool {
        self.diff.is_some() || matches!(self.kind, Some(ToolKind::Edit | ToolKind::Delete))
    }

    /// Bytes this row keeps (for the TUI's stream budget).
    pub fn bytes(&self) -> usize {
        self.id.len()
            + self.title.len()
            + self.path.as_ref().map_or(0, String::len)
            + self.diff.as_ref().map_or(0, DiffView::bytes)
    }
}

/// The agent's plan as shown: progress plus a bounded checklist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanView {
    pub done: usize,
    pub total: usize,
    pub rows: Vec<(PlanStatus, String)>,
    /// Entries not shown (finished ones first, then the tail).
    pub hidden: usize,
}

impl PlanView {
    fn new(plan: &tori::PlanSnapshot) -> Self {
        let (done, total) = plan.progress();
        let open = total - done;
        // Keep every open entry that fits, then fill with finished ones.
        let mut finished_room = PLAN_ROWS.saturating_sub(open);
        let mut open_room = PLAN_ROWS;
        let mut rows = Vec::new();
        for e in &plan.entries {
            let keep = if e.status == PlanStatus::Completed {
                finished_room > 0 && {
                    finished_room -= 1;
                    true
                }
            } else {
                open_room > 0 && {
                    open_room -= 1;
                    true
                }
            };
            if keep && rows.len() < PLAN_ROWS {
                rows.push((e.status, clip(&e.content)));
            }
        }
        let hidden = plan.entries.len() - rows.len() + usize::from(plan.truncated);
        PlanView {
            done,
            total,
            rows,
            hidden,
        }
    }

    /// `plan 1/3 done · now: <entry>`.
    pub fn summary(&self) -> String {
        let now = self
            .rows
            .iter()
            .find(|(s, _)| *s == PlanStatus::InProgress)
            .map(|(_, c)| format!(" · now: {c}"))
            .unwrap_or_default();
        format!("plan {}/{} done{now}", self.done, self.total)
    }

    pub fn bytes(&self) -> usize {
        self.rows.iter().map(|(_, c)| c.len()).sum()
    }
}

/// What one event changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Update {
    /// A tool-call row was added or changed. `first`: the row is new.
    /// `status_changed`: its status differs from before (always true when new).
    Tool {
        row: ToolRow,
        first: bool,
        status_changed: bool,
    },
    Plan(PlanView),
    /// The session title was set (`Some`) or cleared (`None`).
    Title(Option<String>),
    /// How many slash commands the agent offers (only when it changes).
    Commands(usize),
    Mode(String),
    /// Config values changed: `name: value, …`.
    Config(String),
    /// A non-text content block arrived: a one-line description.
    Block(String),
}

/// Folds structured progress events into cockpit state. One per consumer.
#[derive(Debug, Default)]
pub struct Tracker {
    rows: VecDeque<ToolRow>,
    title: Option<String>,
    commands: Option<usize>,
    mode: Option<String>,
}

impl Tracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    pub fn mode(&self) -> Option<&str> {
        self.mode.as_deref()
    }

    pub fn commands(&self) -> Option<usize> {
        self.commands
    }

    /// Rows kept for the live turn.
    pub fn rows(&self) -> impl Iterator<Item = &ToolRow> {
        self.rows.iter()
    }

    /// Fold one event in; `None` when it changes nothing worth showing (or is
    /// not a structured event).
    pub fn apply(&mut self, ev: &ProgressEvent) -> Option<Update> {
        match ev {
            ProgressEvent::SessionOpened { .. } => {
                // A new session: its title and offers start over.
                self.title = None;
                self.commands = None;
                self.mode = None;
                None
            }
            ProgressEvent::ToolCall(tc) => {
                let at = self.rows.iter().position(|r| r.id == tc.id);
                let first = at.is_none();
                let idx = match at {
                    Some(i) => i,
                    None => {
                        self.make_room();
                        self.rows.push_back(ToolRow {
                            id: tc.id.clone(),
                            title: String::new(),
                            kind: None,
                            status: RowStatus::Pending,
                            path: None,
                            diff: None,
                        });
                        self.rows.len() - 1
                    }
                };
                let row = &mut self.rows[idx];
                let before = row.status;
                if let Some(t) = &tc.title {
                    row.title = clip(t);
                }
                if tc.kind.is_some() {
                    row.kind = tc.kind;
                }
                if let Some(s) = tc.status {
                    // A cancelled row stays cancelled.
                    if row.status != RowStatus::Cancelled {
                        row.status = RowStatus::from_tool(s);
                    }
                }
                if let Some(locs) = &tc.locations {
                    if let Some(l) = locs.first() {
                        row.path = Some(clip(&l.path));
                    }
                }
                if let Some(content) = &tc.content {
                    let omitted = content
                        .iter()
                        .any(|c| matches!(c, ToolContent::Omitted { .. }));
                    if let Some(d) = tc.first_diff() {
                        row.diff = Some(DiffView::new(d, omitted));
                        if row.path.is_none() {
                            row.path = Some(clip(&d.path));
                        }
                    }
                }
                Some(Update::Tool {
                    row: row.clone(),
                    first,
                    status_changed: first || row.status != before,
                })
            }
            ProgressEvent::Plan(plan) => Some(Update::Plan(PlanView::new(plan))),
            ProgressEvent::SessionInfo(info) => {
                let title = info.title.clone()?;
                let title = title.map(|t| clip(&t));
                if title == self.title {
                    return None;
                }
                self.title = title.clone();
                Some(Update::Title(title))
            }
            ProgressEvent::AvailableCommands(list) => {
                let n = list.commands.len();
                if self.commands == Some(n) {
                    return None;
                }
                self.commands = Some(n);
                Some(Update::Commands(n))
            }
            ProgressEvent::Mode { id, name } => {
                let m = clip(name.as_deref().unwrap_or(id));
                if self.mode.as_deref() == Some(m.as_str()) {
                    return None;
                }
                self.mode = Some(m.clone());
                Some(Update::Mode(m))
            }
            ProgressEvent::ConfigChanged(values) if !values.is_empty() => {
                Some(Update::Config(clip(
                    &values
                        .iter()
                        .map(|v| format!("{}: {}", v.name, v.value))
                        .collect::<Vec<_>>()
                        .join(", "),
                )))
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
                Some(Update::Block(clip(&text)))
            }
            _ => None,
        }
    }

    /// The turn ended: mark every unfinished row cancelled, return those rows,
    /// and forget all rows (tool-call ids are only unique within a turn).
    pub fn finish_turn(&mut self) -> Vec<ToolRow> {
        let cancelled = self
            .rows
            .drain(..)
            .filter(|r| !r.status.is_finished())
            .map(|mut r| {
                r.status = RowStatus::Cancelled;
                r
            })
            .collect();
        cancelled
    }

    /// Evict before adding a row: the oldest finished row, else the oldest.
    fn make_room(&mut self) {
        while self.rows.len() >= TOOL_ROWS {
            match self.rows.iter().position(|r| r.status.is_finished()) {
                Some(i) => {
                    self.rows.remove(i);
                }
                None => {
                    self.rows.pop_front();
                }
            }
        }
    }
}

/// Is this a structured event (ADR-0069) the tracker handles?
pub fn is_structured(ev: &ProgressEvent) -> bool {
    matches!(
        ev,
        ProgressEvent::ToolCall(_)
            | ProgressEvent::NonTextContent { .. }
            | ProgressEvent::Plan(_)
            | ProgressEvent::SessionInfo(_)
            | ProgressEvent::AvailableCommands(_)
            | ProgressEvent::Mode { .. }
            | ProgressEvent::ConfigChanged(_)
    )
}

/// A shown line: at most [`LINE_CHARS`] characters, one line.
pub fn clip(s: &str) -> String {
    let flat: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let flat = flat.trim_end();
    if flat.chars().count() <= LINE_CHARS {
        flat.to_string()
    } else {
        let mut out: String = flat.chars().take(LINE_CHARS - 1).collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tori::{PlanEntry, PlanPriority, PlanSnapshot, ToolCallEvent, ToolLocation};

    fn start(id: &str, title: &str, kind: ToolKind) -> ProgressEvent {
        ProgressEvent::ToolCall(ToolCallEvent {
            id: id.into(),
            started: true,
            title: Some(title.into()),
            kind: Some(kind),
            status: Some(ToolStatus::Pending),
            locations: Some(vec![]),
            content: Some(vec![]),
        })
    }

    fn update(id: &str, status: Option<ToolStatus>) -> ToolCallEvent {
        ToolCallEvent {
            id: id.into(),
            started: false,
            title: None,
            kind: None,
            status,
            locations: None,
            content: None,
        }
    }

    fn tool(u: Option<Update>) -> (ToolRow, bool, bool) {
        match u {
            Some(Update::Tool {
                row,
                first,
                status_changed,
            }) => (row, first, status_changed),
            other => panic!("expected a tool update, got {other:?}"),
        }
    }

    #[test]
    fn a_tool_call_is_one_row_that_accumulates_title_file_and_status() {
        let mut t = Tracker::new();
        let (row, first, _) = tool(t.apply(&start("c1", "Edit", ToolKind::Edit)));
        assert!(first);
        assert_eq!(row.status, RowStatus::Pending);
        // A later update names the file and a better title, then runs.
        let mut u = update("c1", Some(ToolStatus::InProgress));
        u.title = Some("Edit config.json".into());
        u.locations = Some(vec![ToolLocation {
            path: "config.json".into(),
            line: Some(3),
        }]);
        let (row, first, changed) = tool(t.apply(&ProgressEvent::ToolCall(u)));
        assert!(!first && changed);
        assert_eq!(row.title, "Edit config.json");
        assert_eq!(row.path.as_deref(), Some("config.json"));
        assert_eq!(row.text(), "Edit config.json");
        // A content-only update keeps the status: not a status change.
        let mut u = update("c1", None);
        u.content = Some(vec![ToolContent::Diff(DiffPreview::new(
            "config.json".into(),
            Some("a\nb\nc\n".into()),
            "a\nB\nc\n".into(),
        ))]);
        let (row, _, changed) = tool(t.apply(&ProgressEvent::ToolCall(u)));
        assert!(!changed);
        let d = row.diff.as_ref().unwrap();
        assert_eq!(d.lines, vec![('-', "b".into()), ('+', "B".into())]);
        assert!(!d.cut);
        assert_eq!(row.text(), "Edit config.json · +3 −3");
        let (row, _, changed) = tool(t.apply(&ProgressEvent::ToolCall(update(
            "c1",
            Some(ToolStatus::Completed),
        ))));
        assert!(changed);
        assert_eq!(row.status, RowStatus::Done);
        assert_eq!(t.rows().count(), 1);
    }

    #[test]
    fn the_diff_preview_is_bounded_and_says_when_it_is_cut() {
        let old: String = (0..50).map(|i| format!("old {i}\n")).collect();
        let new: String = (0..50)
            .map(|i| format!("new {i} {}\n", "x".repeat(400)))
            .collect();
        let v = DiffView::new(&DiffPreview::new("f.rs".into(), Some(old), new), false);
        assert_eq!(v.lines.len(), DIFF_PREVIEW_LINES);
        assert!(v.lines.iter().all(|(_, l)| l.chars().count() <= LINE_CHARS));
        assert!(v.cut);
        assert_eq!(v.counts(), "+50 −50 · preview cut");
        let created = DiffView::new(
            &DiffPreview::new("n.rs".into(), None, "fn main() {}\n".into()),
            false,
        );
        assert!(created.new_file);
        assert_eq!(created.counts(), "new file +1");
        assert_eq!(created.lines, vec![('+', "fn main() {}".into())]);
        // Tori cut the texts: the preview says so even when the lines fit.
        let mut d = DiffPreview::new("t.rs".into(), Some("a\n".into()), "b\n".into());
        d.truncated = true;
        assert!(DiffView::new(&d, false).cut);
    }

    #[test]
    fn rows_are_bounded_and_finished_ones_go_first() {
        let mut t = Tracker::new();
        t.apply(&start("live", "cargo test", ToolKind::Execute));
        for i in 0..(TOOL_ROWS * 3) {
            let id = format!("c{i}");
            t.apply(&start(&id, "read", ToolKind::Read));
            t.apply(&ProgressEvent::ToolCall(update(
                &id,
                Some(ToolStatus::Completed),
            )));
        }
        assert!(t.rows().count() <= TOOL_ROWS);
        assert!(
            t.rows().any(|r| r.id == "live"),
            "the unfinished row outlives finished ones"
        );
    }

    #[test]
    fn finishing_the_turn_cancels_unfinished_rows_and_forgets_them() {
        let mut t = Tracker::new();
        t.apply(&start("a", "cargo build", ToolKind::Execute));
        t.apply(&start("b", "read", ToolKind::Read));
        t.apply(&ProgressEvent::ToolCall(update(
            "b",
            Some(ToolStatus::Completed),
        )));
        let cancelled = t.finish_turn();
        assert_eq!(cancelled.len(), 1);
        assert_eq!(cancelled[0].id, "a");
        assert_eq!(cancelled[0].status, RowStatus::Cancelled);
        assert!(cancelled[0].text().ends_with("· cancelled"));
        assert_eq!(t.rows().count(), 0);
    }

    #[test]
    fn the_plan_keeps_open_entries_and_drops_finished_ones_first() {
        let mut entries: Vec<PlanEntry> = (0..20)
            .map(|i| PlanEntry {
                content: format!("done {i}"),
                priority: PlanPriority::Low,
                status: PlanStatus::Completed,
            })
            .collect();
        entries.push(PlanEntry {
            content: "write".into(),
            priority: PlanPriority::High,
            status: PlanStatus::InProgress,
        });
        let mut t = Tracker::new();
        let Some(Update::Plan(p)) = t.apply(&ProgressEvent::Plan(PlanSnapshot {
            entries,
            truncated: false,
        })) else {
            panic!("plan update")
        };
        assert_eq!(p.rows.len(), PLAN_ROWS);
        assert!(p
            .rows
            .iter()
            .any(|(s, c)| *s == PlanStatus::InProgress && c == "write"));
        assert_eq!(p.hidden, 21 - PLAN_ROWS);
        assert_eq!(p.summary(), "plan 20/21 done · now: write");
    }

    #[test]
    fn title_mode_and_commands_report_only_changes() {
        let mut t = Tracker::new();
        let title = |v: Option<&str>| {
            ProgressEvent::SessionInfo(tori::SessionInfo {
                title: Some(v.map(String::from)),
                updated_at: None,
            })
        };
        assert_eq!(
            t.apply(&title(Some("Fix the parser"))),
            Some(Update::Title(Some("Fix the parser".into())))
        );
        assert_eq!(t.apply(&title(Some("Fix the parser"))), None);
        assert_eq!(t.title(), Some("Fix the parser"));
        assert_eq!(t.apply(&title(None)), Some(Update::Title(None)));
        let untouched = ProgressEvent::SessionInfo(tori::SessionInfo {
            title: None,
            updated_at: Some(Some("2026-12-04T00:00:00Z".into())),
        });
        assert_eq!(t.apply(&untouched), None);
        let cmds = |n: usize| {
            ProgressEvent::AvailableCommands(tori::CommandList {
                commands: (0..n)
                    .map(|i| tori::CommandInfo {
                        name: format!("c{i}"),
                        description: String::new(),
                        hint: None,
                    })
                    .collect(),
                truncated: false,
            })
        };
        assert_eq!(t.apply(&cmds(3)), Some(Update::Commands(3)));
        assert_eq!(t.apply(&cmds(3)), None);
        let mode = ProgressEvent::Mode {
            id: "code".into(),
            name: None,
        };
        assert_eq!(t.apply(&mode), Some(Update::Mode("code".into())));
        assert_eq!(t.apply(&mode), None);
        assert!(t.apply(&ProgressEvent::AgentText("x".into())).is_none());
    }

    #[test]
    fn shown_lines_are_one_line_and_bounded() {
        let s = clip(&format!("a\nb\x1b[31m{}", "z".repeat(1000)));
        assert!(!s.contains('\n') && !s.contains('\x1b'));
        assert_eq!(s.chars().count(), LINE_CHARS);
    }
}
