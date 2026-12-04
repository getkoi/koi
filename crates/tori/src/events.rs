//! Agent-neutral payloads for the richer [`ProgressEvent`](crate::ProgressEvent)
//! variants (ADR-0069): tool-call lifecycle, tool content (diffs, text,
//! locations), the agent's plan, session info, slash commands, mode and config
//! changes, and non-text content blocks.
//!
//! These types are Tori's, not the ACP SDK's: the connector maps the stable-v1
//! `session/update` shapes into them, so consumers never see protocol types.
//!
//! **Bounded and redacted.** Every string here can come from the agent and may
//! carry customer code or a credential. [`ProgressEmitter`](crate::ProgressEmitter)
//! calls `sanitized()` on every payload before it reaches a consumer: text is
//! redacted with [`crate::redact`] *first* and only then cut to the caps below,
//! so a cut never leaves half a token unmasked. Cut fields carry a `truncated`
//! flag (multi-line text) or end in `…` (one-line fields). Nothing here is ever
//! written to disk by Tori.

use crate::redact;

/// Most bytes of a one-line field (title, path, name, uri, plan entry, …).
pub const SHORT_FIELD_BYTES: usize = 1024;
/// Most bytes kept of a tool call's text content block.
pub const TOOL_TEXT_BYTES: usize = 4 * 1024;
/// Most lines kept of a tool call's text content block.
pub const TOOL_TEXT_LINES: usize = 80;
/// Most bytes kept of each side (old / new) of a diff.
pub const DIFF_SIDE_BYTES: usize = 8 * 1024;
/// Most lines kept of each side (old / new) of a diff.
pub const DIFF_SIDE_LINES: usize = 200;
/// Most bytes kept of an embedded text resource.
pub const RESOURCE_TEXT_BYTES: usize = 2 * 1024;
/// Most lines kept of an embedded text resource.
pub const RESOURCE_TEXT_LINES: usize = 40;
/// Most content items carried per tool-call event; the rest is counted in
/// [`ToolContent::Omitted`].
pub const TOOL_CONTENT_ITEMS: usize = 16;
/// Most text bytes carried across all content items of one tool-call event; items
/// past the budget are counted in [`ToolContent::Omitted`].
pub const TOOL_CONTENT_BYTES: usize = 32 * 1024;
/// Most locations carried per tool-call event.
pub const TOOL_LOCATIONS: usize = 32;
/// Most plan entries carried per plan snapshot.
pub const PLAN_ENTRIES: usize = 64;
/// Most bytes kept of a session title.
pub const SESSION_TITLE_BYTES: usize = 512;
/// Most slash commands carried per command list.
pub const COMMANDS: usize = 64;
/// Most config values carried per config change.
pub const CONFIG_VALUES: usize = 32;
/// Text longer than this is cut (at a whitespace) *before* redaction, so a huge
/// diff does not cost a full redaction pass; the kept part is far below it.
const PRE_REDACT_BYTES: usize = 64 * 1024;

/// What kind of tool the agent is running (ACP `ToolKind`, neutral).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKind {
    Read,
    Edit,
    Delete,
    Move,
    Search,
    Execute,
    Think,
    Fetch,
    SwitchMode,
    Other,
}

impl ToolKind {
    /// Snake-case name (the ACP wire name).
    pub fn as_str(&self) -> &'static str {
        match self {
            ToolKind::Read => "read",
            ToolKind::Edit => "edit",
            ToolKind::Delete => "delete",
            ToolKind::Move => "move",
            ToolKind::Search => "search",
            ToolKind::Execute => "execute",
            ToolKind::Think => "think",
            ToolKind::Fetch => "fetch",
            ToolKind::SwitchMode => "switch_mode",
            ToolKind::Other => "other",
        }
    }
}

/// Where a tool call is in its life (ACP `ToolCallStatus`, neutral).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolStatus {
    /// Not started yet: input still streaming or awaiting approval.
    Pending,
    InProgress,
    Completed,
    Failed,
}

impl ToolStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            ToolStatus::Pending => "pending",
            ToolStatus::InProgress => "in_progress",
            ToolStatus::Completed => "completed",
            ToolStatus::Failed => "failed",
        }
    }

    /// `Completed` or `Failed`: the call will not change status again.
    pub fn is_terminal(&self) -> bool {
        matches!(self, ToolStatus::Completed | ToolStatus::Failed)
    }
}

/// One step of a tool call's life. Track a call by [`Self::id`]: the first event
/// for an id usually has `started == true` (the agent's `tool_call`), later ones
/// `started == false` (its `tool_call_update`s).
///
/// Field semantics follow ACP: on a start every field is the full state
/// (`title`, `kind`, `status` are `Some`; `locations` / `content` are `Some`,
/// possibly empty). On an update `None` means **unchanged**; `Some(v)` replaces
/// the previous value — for `content` and `locations` the **whole** list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCallEvent {
    /// The agent's tool-call id, unique within the session.
    pub id: String,
    /// `true` for the agent's `tool_call` (start, or a full re-announcement).
    pub started: bool,
    pub title: Option<String>,
    pub kind: Option<ToolKind>,
    pub status: Option<ToolStatus>,
    pub locations: Option<Vec<ToolLocation>>,
    pub content: Option<Vec<ToolContent>>,
}

impl ToolCallEvent {
    /// The first diff in this event's content, if any.
    pub fn first_diff(&self) -> Option<&DiffPreview> {
        self.content.iter().flatten().find_map(|c| match c {
            ToolContent::Diff(d) => Some(d),
            _ => None,
        })
    }

    /// Fold a later event for the same id into this one (latest field wins;
    /// a `Some` list replaces the whole list). Used to coalesce under backpressure.
    pub fn merge(&mut self, later: ToolCallEvent) {
        self.started |= later.started;
        if later.title.is_some() {
            self.title = later.title;
        }
        if later.kind.is_some() {
            self.kind = later.kind;
        }
        if later.status.is_some() {
            self.status = later.status;
        }
        if later.locations.is_some() {
            self.locations = later.locations;
        }
        if later.content.is_some() {
            self.content = later.content;
        }
    }

    /// Redact every string and apply the caps (idempotent).
    pub fn sanitized(self) -> Self {
        ToolCallEvent {
            id: short(&self.id, 256),
            started: self.started,
            title: self.title.map(|t| short(&t, SHORT_FIELD_BYTES)),
            kind: self.kind,
            status: self.status,
            locations: self.locations.map(|locs| {
                locs.into_iter()
                    .take(TOOL_LOCATIONS)
                    .map(|l| ToolLocation {
                        path: short(&l.path, SHORT_FIELD_BYTES),
                        line: l.line,
                    })
                    .collect()
            }),
            content: self.content.map(sanitize_content),
        }
    }
}

/// Apply the item and byte budgets to a content list, redacting each item.
fn sanitize_content(items: Vec<ToolContent>) -> Vec<ToolContent> {
    let mut out = Vec::new();
    let mut budget = TOOL_CONTENT_BYTES;
    let mut omitted = 0usize;
    for item in items {
        if let ToolContent::Omitted { count } = item {
            omitted += count;
            continue;
        }
        if out.len() >= TOOL_CONTENT_ITEMS {
            omitted += 1;
            continue;
        }
        let item = item.sanitized();
        let bytes = item.text_bytes();
        if bytes > budget {
            omitted += 1;
            continue;
        }
        budget -= bytes;
        out.push(item);
    }
    if omitted > 0 {
        out.push(ToolContent::Omitted { count: omitted });
    }
    out
}

/// A file a tool call touches (ACP `ToolCallLocation`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolLocation {
    pub path: String,
    pub line: Option<u32>,
}

/// One item of a tool call's content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolContent {
    /// Text the tool produced (e.g. command output), bounded.
    Text { text: String, truncated: bool },
    /// A file modification.
    Diff(DiffPreview),
    /// A non-text block (image, audio, resource, link): metadata only.
    Block(NonTextBlock),
    /// Items left out: past [`TOOL_CONTENT_ITEMS`] or [`TOOL_CONTENT_BYTES`].
    Omitted { count: usize },
}

impl ToolContent {
    fn sanitized(self) -> Self {
        match self {
            ToolContent::Text { text, truncated } => {
                let (text, cut) = clip(&text, TOOL_TEXT_BYTES, TOOL_TEXT_LINES);
                ToolContent::Text {
                    text,
                    truncated: truncated || cut,
                }
            }
            ToolContent::Diff(d) => ToolContent::Diff(d.sanitized()),
            ToolContent::Block(b) => ToolContent::Block(b.sanitized()),
            omitted @ ToolContent::Omitted { .. } => omitted,
        }
    }

    fn text_bytes(&self) -> usize {
        match self {
            ToolContent::Text { text, .. } => text.len(),
            ToolContent::Diff(d) => {
                d.path.len() + d.new_text.len() + d.old_text.as_ref().map_or(0, String::len)
            }
            ToolContent::Block(b) => b.text.as_ref().map_or(0, String::len),
            ToolContent::Omitted { .. } => 0,
        }
    }
}

/// A bounded view of a file diff. `old_lines` / `new_lines` count the agent's
/// *full* texts, so a consumer can show `+N −M` even when the texts were cut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffPreview {
    pub path: String,
    /// `None` for a new file.
    pub old_text: Option<String>,
    pub new_text: String,
    pub old_lines: usize,
    pub new_lines: usize,
    /// Either side was cut to [`DIFF_SIDE_BYTES`] / [`DIFF_SIDE_LINES`].
    pub truncated: bool,
}

impl DiffPreview {
    /// Build from the agent's full texts (counts lines before any cut).
    pub fn new(path: String, old_text: Option<String>, new_text: String) -> Self {
        DiffPreview {
            old_lines: old_text.as_deref().map_or(0, |t| t.lines().count()),
            new_lines: new_text.lines().count(),
            path,
            old_text,
            new_text,
            truncated: false,
        }
    }

    fn sanitized(self) -> Self {
        let (new_text, cut_new) = clip(&self.new_text, DIFF_SIDE_BYTES, DIFF_SIDE_LINES);
        let mut cut_old = false;
        let old_text = self.old_text.map(|t| {
            let (t, cut) = clip(&t, DIFF_SIDE_BYTES, DIFF_SIDE_LINES);
            cut_old = cut;
            t
        });
        DiffPreview {
            path: short(&self.path, SHORT_FIELD_BYTES),
            old_text,
            new_text,
            old_lines: self.old_lines,
            new_lines: self.new_lines,
            truncated: self.truncated || cut_new || cut_old,
        }
    }
}

/// Which kind of non-text content block arrived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Image,
    Audio,
    /// An embedded resource (text or binary contents).
    Resource,
    /// A link to a resource the agent can read.
    ResourceLink,
}

impl BlockKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            BlockKind::Image => "image",
            BlockKind::Audio => "audio",
            BlockKind::Resource => "resource",
            BlockKind::ResourceLink => "resource_link",
        }
    }
}

/// A non-text content block, as metadata. Binary data (image/audio bytes, blob
/// resources) is **never** carried; an embedded *text* resource keeps a bounded,
/// redacted excerpt in `text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonTextBlock {
    pub kind: BlockKind,
    pub mime_type: Option<String>,
    pub uri: Option<String>,
    pub name: Option<String>,
    pub text: Option<String>,
    /// `text` was cut to [`RESOURCE_TEXT_BYTES`] / [`RESOURCE_TEXT_LINES`].
    pub truncated: bool,
}

impl NonTextBlock {
    pub fn sanitized(self) -> Self {
        let mut cut = false;
        let text = self.text.map(|t| {
            let (t, c) = clip(&t, RESOURCE_TEXT_BYTES, RESOURCE_TEXT_LINES);
            cut = c;
            t
        });
        NonTextBlock {
            kind: self.kind,
            mime_type: self.mime_type.map(|m| short(&m, 128)),
            uri: self.uri.map(|u| short(&u, SHORT_FIELD_BYTES)),
            name: self.name.map(|n| short(&n, 256)),
            text,
            truncated: self.truncated || cut,
        }
    }
}

/// The agent's plan, complete: each snapshot replaces the previous one (ACP).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanSnapshot {
    pub entries: Vec<PlanEntry>,
    /// More than [`PLAN_ENTRIES`] entries arrived; the rest were dropped.
    pub truncated: bool,
}

impl PlanSnapshot {
    /// `(completed, total)` entries.
    pub fn progress(&self) -> (usize, usize) {
        let done = self
            .entries
            .iter()
            .filter(|e| e.status == PlanStatus::Completed)
            .count();
        (done, self.entries.len())
    }

    pub fn sanitized(self) -> Self {
        let truncated = self.truncated || self.entries.len() > PLAN_ENTRIES;
        PlanSnapshot {
            entries: self
                .entries
                .into_iter()
                .take(PLAN_ENTRIES)
                .map(|e| PlanEntry {
                    content: short(&e.content, SHORT_FIELD_BYTES),
                    ..e
                })
                .collect(),
            truncated,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanEntry {
    pub content: String,
    pub priority: PlanPriority,
    pub status: PlanStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanPriority {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanStatus {
    Pending,
    InProgress,
    Completed,
}

/// Session metadata changed (ACP `session_info_update`). Each field: `None` =
/// unchanged, `Some(None)` = cleared, `Some(Some(v))` = set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionInfo {
    pub title: Option<Option<String>>,
    /// ISO 8601 timestamp, as the agent sent it.
    pub updated_at: Option<Option<String>>,
}

impl SessionInfo {
    /// Fold a later update in (latest field wins).
    pub fn merge(&mut self, later: SessionInfo) {
        if later.title.is_some() {
            self.title = later.title;
        }
        if later.updated_at.is_some() {
            self.updated_at = later.updated_at;
        }
    }

    pub fn sanitized(self) -> Self {
        SessionInfo {
            title: self
                .title
                .map(|t| t.map(|t| short(&t, SESSION_TITLE_BYTES))),
            updated_at: self.updated_at.map(|t| t.map(|t| short(&t, 64))),
        }
    }
}

/// The slash commands the agent offers now (ACP `available_commands_update`);
/// each list replaces the previous one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandList {
    pub commands: Vec<CommandInfo>,
    /// More than [`COMMANDS`] commands arrived; the rest were dropped.
    pub truncated: bool,
}

impl CommandList {
    pub fn sanitized(self) -> Self {
        let truncated = self.truncated || self.commands.len() > COMMANDS;
        CommandList {
            commands: self
                .commands
                .into_iter()
                .take(COMMANDS)
                .map(|c| CommandInfo {
                    name: short(&c.name, 128),
                    description: short(&c.description, SHORT_FIELD_BYTES),
                    hint: c.hint.map(|h| short(&h, 256)),
                })
                .collect(),
            truncated,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandInfo {
    /// Command name without the leading `/`.
    pub name: String,
    pub description: String,
    /// Hint for the free-text input the command takes, if any.
    pub hint: Option<String>,
}

/// One session config option whose current value changed (not the model: that
/// stays [`ProgressEvent::Model`](crate::ProgressEvent::Model)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigValue {
    pub id: String,
    pub name: String,
    /// `ThoughtLevel`, `Mode`, `ModelConfig` or the agent's own category.
    pub category: Option<String>,
    /// Select value id, or `true` / `false`.
    pub value: String,
}

impl ConfigValue {
    pub fn sanitized(self) -> Self {
        ConfigValue {
            id: short(&self.id, 256),
            name: short(&self.name, 256),
            category: self.category.map(|c| short(&c, 128)),
            value: short(&self.value, 256),
        }
    }
}

/// Cap `values` at [`CONFIG_VALUES`] and sanitize each.
pub fn sanitize_config(values: Vec<ConfigValue>) -> Vec<ConfigValue> {
    values
        .into_iter()
        .take(CONFIG_VALUES)
        .map(ConfigValue::sanitized)
        .collect()
}

/// Redact, then bound multi-line text to `max_bytes` and `max_lines`. Returns the
/// kept text and whether anything was cut. Redaction runs before the cut so a
/// token is masked whole; text longer than [`PRE_REDACT_BYTES`] is first cut at a
/// whitespace (tokens hold none), far past anything kept.
pub fn clip(text: &str, max_bytes: usize, max_lines: usize) -> (String, bool) {
    let mut cut = false;
    let mut raw = text;
    if raw.len() > PRE_REDACT_BYTES {
        let head = &raw[..floor_boundary(raw, PRE_REDACT_BYTES)];
        let at = redact::stream_cut(head, crate::STREAM_HOLD_CAP);
        raw = &head[..at];
        cut = true;
    }
    let mut out = redact::redact(raw);
    if max_lines > 0 {
        if let Some((i, _)) = out.match_indices('\n').nth(max_lines - 1) {
            if i + 1 < out.len() {
                out.truncate(i + 1);
                cut = true;
            }
        }
    }
    if out.len() > max_bytes {
        out.truncate(floor_boundary(&out, max_bytes));
        cut = true;
    }
    (out, cut)
}

/// Redact and bound a one-line field: line breaks and tabs become spaces, and a
/// cut ends in `…` (the whole stays within `max_bytes`).
pub fn short(text: &str, max_bytes: usize) -> String {
    let (text, cut) = clip(text, max_bytes.max(4), 0);
    let mut one: String = text
        .chars()
        .map(|c| {
            if matches!(c, '\n' | '\r' | '\t') {
                ' '
            } else {
                c
            }
        })
        .collect();
    if cut || one.len() > max_bytes {
        one.truncate(floor_boundary(
            &one,
            max_bytes.saturating_sub('…'.len_utf8()),
        ));
        one.push('…');
    }
    one
}

/// Largest char boundary `<= at`.
fn floor_boundary(s: &str, at: usize) -> usize {
    let mut end = at.min(s.len());
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_redacts_before_cutting_so_a_token_never_leaks_half() {
        let token = "ghp_0123456789abcdefghijABCDEFGHIJ";
        // The cap lands in the middle of the token.
        let text = format!("abc {token} tail");
        let (out, cut) = clip(&text, 12, 10);
        assert!(cut);
        assert!(!out.contains("ghp_0123"), "{out}");
        assert!(out.len() <= 12, "{out}");
    }

    #[test]
    fn clip_bounds_lines_and_bytes_and_flags_the_cut() {
        let text = (0..500).map(|i| format!("line {i}\n")).collect::<String>();
        let (out, cut) = clip(&text, DIFF_SIDE_BYTES, DIFF_SIDE_LINES);
        assert!(cut);
        assert_eq!(out.lines().count(), DIFF_SIDE_LINES);
        let (same, cut) = clip("a\nb\n", 100, 10);
        assert!(!cut);
        assert_eq!(same, "a\nb\n");
    }

    #[test]
    fn clip_cuts_huge_text_before_redacting() {
        let text = "word ".repeat(1_000_000);
        let (out, cut) = clip(&text, 100, 0);
        assert!(cut);
        assert!(out.len() <= 100);
    }

    #[test]
    fn short_is_one_line_bounded_and_idempotent() {
        let s = short("a\nb\tc", 100);
        assert_eq!(s, "a b c");
        let long = "x".repeat(5000);
        let s = short(&long, 64);
        assert!(s.len() <= 64 && s.ends_with('…'), "{s}");
        assert_eq!(short(&s, 64), s);
    }

    #[test]
    fn diff_counts_full_lines_and_flags_a_cut_side() {
        let new = "n\n".repeat(1000);
        let d = DiffPreview::new("f.rs".into(), Some("o\n".into()), new).sanitized();
        assert_eq!(d.new_lines, 1000);
        assert_eq!(d.old_lines, 1);
        assert!(d.truncated);
        assert_eq!(d.new_text.lines().count(), DIFF_SIDE_LINES);
        assert_eq!(d.old_text.as_deref(), Some("o\n"));
    }

    #[test]
    fn content_budget_counts_what_it_leaves_out() {
        let big = || ToolContent::Text {
            text: "y".repeat(TOOL_TEXT_BYTES),
            truncated: false,
        };
        let items: Vec<_> = (0..40).map(|_| big()).collect();
        let out = sanitize_content(items);
        let kept = out
            .iter()
            .filter(|c| matches!(c, ToolContent::Text { .. }))
            .count();
        assert_eq!(kept, TOOL_CONTENT_BYTES / TOOL_TEXT_BYTES);
        assert!(
            matches!(out.last(), Some(ToolContent::Omitted { count }) if *count == 40 - kept),
            "{out:?}"
        );
        // Idempotent: sanitizing again keeps the same shape.
        assert_eq!(sanitize_content(out.clone()), out);
    }

    #[test]
    fn merge_keeps_the_latest_fields_and_a_terminal_status() {
        let mut first = ToolCallEvent {
            id: "t".into(),
            started: true,
            title: Some("Run".into()),
            kind: Some(ToolKind::Execute),
            status: Some(ToolStatus::Pending),
            locations: Some(vec![]),
            content: Some(vec![]),
        };
        first.merge(ToolCallEvent {
            id: "t".into(),
            started: false,
            title: None,
            kind: None,
            status: Some(ToolStatus::Completed),
            locations: None,
            content: Some(vec![ToolContent::Text {
                text: "ok".into(),
                truncated: false,
            }]),
        });
        assert!(first.started);
        assert_eq!(first.title.as_deref(), Some("Run"));
        assert_eq!(first.status, Some(ToolStatus::Completed));
        assert_eq!(first.content.as_ref().map(Vec::len), Some(1));
    }
}
