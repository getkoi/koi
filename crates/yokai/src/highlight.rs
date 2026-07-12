//! Syntax-highlight unified diffs for the Deliverable view (ADR-0019).
//! Runs off the draw path — callers pass the result into `UiState` and paint only.
//!
//! Quiet pretty diffs: strip `diff --git` / `index` / `---`/`+++` noise, keep hunks
//! + code, dual line-number gutters, soft add/del row backgrounds.

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use std::path::Path;
use std::sync::OnceLock;
use syntect::easy::ScopeRangeIterator;
use syntect::parsing::{ParseState, ScopeStack, SyntaxReference, SyntaxSet};

/// Colours taken from the active cockpit theme for gutters + scope mapping.
#[derive(Clone, Copy, Debug)]
pub struct HighlightPalette {
    pub text: Color,
    pub mute: Color,
    pub add: Color,
    pub del: Color,
    pub hunk: Color,
    pub keyword: Color,
    pub string: Color,
    pub comment: Color,
    pub number: Color,
    pub function: Color,
    pub typ: Color,
    /// Soft wash behind added lines.
    pub add_bg: Color,
    /// Soft wash behind deleted lines.
    pub del_bg: Color,
}

fn syntax_set() -> &'static SyntaxSet {
    static SET: OnceLock<SyntaxSet> = OnceLock::new();
    SET.get_or_init(SyntaxSet::load_defaults_newlines)
}

fn syntax_for_path(path: &str) -> &'static SyntaxReference {
    let ss = syntax_set();
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    ss.find_syntax_by_extension(ext)
        .or_else(|| {
            Path::new(path)
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| ss.find_syntax_by_extension(n))
        })
        .unwrap_or_else(|| ss.find_syntax_plain_text())
}

fn color_for_scope(scope: &str, pal: &HighlightPalette) -> Color {
    let s = scope.to_ascii_lowercase();
    if s.contains("comment") {
        pal.comment
    } else if s.contains("string") || s.contains("char") {
        pal.string
    } else if s.contains("keyword") || s.contains("storage") || s.contains("modifier") {
        pal.keyword
    } else if s.contains("constant.numeric") || s.contains("number") {
        pal.number
    } else if s.contains("entity.name.function") || s.contains("support.function") {
        pal.function
    } else if s.contains("entity.name.class")
        || s.contains("entity.name.struct")
        || s.contains("entity.name.type")
        || s.contains("storage.type")
        || s.contains("support.type")
    {
        pal.typ
    } else {
        pal.text
    }
}

/// True for git metadata lines we hide in the quiet patch pane.
fn is_noise_line(raw: &str) -> bool {
    raw.starts_with("diff ")
        || raw.starts_with("index ")
        || raw.starts_with("+++")
        || raw.starts_with("---")
        || raw.starts_with("new file")
        || raw.starts_with("deleted file")
        || raw.starts_with("similarity")
        || raw.starts_with("rename ")
        || raw.starts_with("copy ")
}

/// Parse `@@ -a,b +c,d @@` (counts optional) → (old_start, new_start).
fn parse_hunk_starts(raw: &str) -> Option<(u32, u32)> {
    let rest = raw.strip_prefix("@@")?.trim_start();
    let mut parts = rest.split_whitespace();
    let old = parts.next()?;
    let new = parts.next()?;
    let old_start = parse_side(old.strip_prefix('-')?)?;
    let new_start = parse_side(new.strip_prefix('+')?)?;
    Some((old_start, new_start))
}

fn parse_side(s: &str) -> Option<u32> {
    let num = s.split(',').next()?;
    num.parse().ok()
}

fn digits_for(n: u32) -> usize {
    if n == 0 {
        1
    } else {
        (n as f64).log10().floor() as usize + 1
    }
}

/// Scan the diff once so gutter width fits the largest line number we will show.
fn max_line_number(diff: &str) -> u32 {
    let mut max = 1u32;
    let mut old = 0u32;
    let mut new = 0u32;
    for raw in diff.lines() {
        if is_noise_line(raw) {
            continue;
        }
        if raw.starts_with("@@") {
            if let Some((o, n)) = parse_hunk_starts(raw) {
                old = o;
                new = n;
                max = max.max(o).max(n);
            }
            continue;
        }
        if let Some(rest) = raw.strip_prefix('+') {
            if !raw.starts_with("+++") {
                let _ = rest;
                max = max.max(new);
                new = new.saturating_add(1);
            }
        } else if let Some(rest) = raw.strip_prefix('-') {
            if !raw.starts_with("---") {
                let _ = rest;
                max = max.max(old);
                old = old.saturating_add(1);
            }
        } else if raw.starts_with(' ') {
            max = max.max(old).max(new);
            old = old.saturating_add(1);
            new = new.saturating_add(1);
        }
    }
    max
}

fn fmt_num(n: Option<u32>, width: usize) -> String {
    match n {
        Some(v) => format!("{v:>width$}"),
        None => " ".repeat(width),
    }
}

/// Highlight a (possibly truncated) unified diff for `path` into owned ratatui lines.
/// Never panics — unknown syntax / parse errors fall back to plain themed gutters.
pub fn highlight_diff(path: &str, diff: &str, pal: &HighlightPalette) -> Vec<Line<'static>> {
    if diff.is_empty() {
        return vec![Line::from(Span::styled(
            "(empty patch)".to_string(),
            Style::default().fg(pal.mute),
        ))];
    }
    if diff.starts_with("(binary file:") {
        return vec![Line::from(Span::styled(
            diff.trim_end().to_string(),
            Style::default().fg(pal.mute).add_modifier(Modifier::ITALIC),
        ))];
    }

    let width = digits_for(max_line_number(diff)).max(2);
    let ss = syntax_set();
    let syntax = syntax_for_path(path);
    let mut state = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    let mut out = Vec::new();
    let mut old_ln = 0u32;
    let mut new_ln = 0u32;

    for raw in diff.lines() {
        if is_noise_line(raw) {
            continue;
        }
        if raw.starts_with("@@") {
            if let Some((o, n)) = parse_hunk_starts(raw) {
                old_ln = o;
                new_ln = n;
            }
            out.push(Line::from(Span::styled(
                raw.to_string(),
                Style::default().fg(pal.hunk).add_modifier(Modifier::BOLD),
            )));
            continue;
        }

        let (sign, body, old_n, new_n, row_bg) = if let Some(rest) = raw.strip_prefix('+') {
            let n = new_ln;
            new_ln = new_ln.saturating_add(1);
            ("+", rest, None, Some(n), Some(pal.add_bg))
        } else if let Some(rest) = raw.strip_prefix('-') {
            let n = old_ln;
            old_ln = old_ln.saturating_add(1);
            ("-", rest, Some(n), None, Some(pal.del_bg))
        } else if let Some(rest) = raw.strip_prefix(' ') {
            let o = old_ln;
            let n = new_ln;
            old_ln = old_ln.saturating_add(1);
            new_ln = new_ln.saturating_add(1);
            (" ", rest, Some(o), Some(n), None)
        } else if raw == "\\ No newline at end of file" {
            out.push(Line::from(Span::styled(
                raw.to_string(),
                Style::default().fg(pal.mute).add_modifier(Modifier::ITALIC),
            )));
            continue;
        } else {
            out.push(Line::from(Span::styled(
                raw.to_string(),
                Style::default().fg(pal.mute),
            )));
            continue;
        };

        let sign_style = match sign {
            "+" => Style::default().fg(pal.add).add_modifier(Modifier::BOLD),
            "-" => Style::default().fg(pal.del).add_modifier(Modifier::BOLD),
            _ => Style::default().fg(pal.mute),
        };
        let gutter_style = Style::default().fg(pal.mute);
        let mut spans = vec![
            Span::styled(fmt_num(old_n, width), gutter_style),
            Span::styled(" ", gutter_style),
            Span::styled(fmt_num(new_n, width), gutter_style),
            Span::styled(" │", gutter_style),
            Span::styled(sign.to_string(), sign_style),
        ];

        let code_spans = match highlight_code_line(body, &mut state, &mut stack, ss, pal, row_bg) {
            Ok(s) => s,
            Err(_) => vec![Span::styled(
                body.to_string(),
                Style::default().fg(pal.text).bg_opt(row_bg),
            )],
        };
        spans.extend(code_spans);
        out.push(Line::from(spans));
    }

    if out.is_empty() {
        out.push(Line::from(Span::styled(
            "(empty patch)".to_string(),
            Style::default().fg(pal.mute),
        )));
    }
    out
}

trait BgOpt {
    fn bg_opt(self, bg: Option<Color>) -> Self;
}

impl BgOpt for Style {
    fn bg_opt(self, bg: Option<Color>) -> Self {
        match bg {
            Some(c) => self.bg(c),
            None => self,
        }
    }
}

fn highlight_code_line(
    line: &str,
    state: &mut ParseState,
    stack: &mut ScopeStack,
    ss: &SyntaxSet,
    pal: &HighlightPalette,
    row_bg: Option<Color>,
) -> Result<Vec<Span<'static>>, syntect::Error> {
    let ops = state.parse_line(line, ss)?;
    let mut spans = Vec::new();
    // ScopeRangeIterator needs a trailing newline for correct ranges.
    let with_nl = {
        let mut s = line.to_string();
        if !s.ends_with('\n') {
            s.push('\n');
        }
        s
    };
    for (range, op) in ScopeRangeIterator::new(&ops, &with_nl) {
        stack.apply(op)?;
        if range.is_empty() {
            continue;
        }
        let end = range.end.min(line.len());
        let start = range.start.min(end);
        if start >= end {
            continue;
        }
        let text = line[start..end].to_string();
        if text.is_empty() {
            continue;
        }
        let scope = stack
            .scopes
            .last()
            .map(|s| s.build_string())
            .unwrap_or_default();
        let fg = color_for_scope(&scope, pal);
        spans.push(Span::styled(
            text,
            Style::default().fg(fg).bg_opt(row_bg),
        ));
    }
    if spans.is_empty() && !line.is_empty() {
        spans.push(Span::styled(
            line.to_string(),
            Style::default().fg(pal.text).bg_opt(row_bg),
        ));
    }
    Ok(spans)
}

/// Plain themed diff (no syntect) — fallback for restyle failures. Same quiet layout.
pub fn plain_diff(diff: &str, pal: &HighlightPalette) -> Vec<Line<'static>> {
    if diff.is_empty() {
        return vec![Line::from(Span::styled(
            "(empty patch)".to_string(),
            Style::default().fg(pal.mute),
        ))];
    }
    let width = digits_for(max_line_number(diff)).max(2);
    let mut out = Vec::new();
    let mut old_ln = 0u32;
    let mut new_ln = 0u32;
    for raw in diff.lines() {
        if is_noise_line(raw) {
            continue;
        }
        if raw.starts_with("@@") {
            if let Some((o, n)) = parse_hunk_starts(raw) {
                old_ln = o;
                new_ln = n;
            }
            out.push(Line::from(Span::styled(
                raw.to_string(),
                Style::default().fg(pal.hunk).add_modifier(Modifier::BOLD),
            )));
            continue;
        }
        let (sign, body, old_n, new_n, style) = if let Some(rest) = raw.strip_prefix('+') {
            let n = new_ln;
            new_ln = new_ln.saturating_add(1);
            (
                "+",
                rest,
                None,
                Some(n),
                Style::default().fg(pal.add).bg(pal.add_bg),
            )
        } else if let Some(rest) = raw.strip_prefix('-') {
            let n = old_ln;
            old_ln = old_ln.saturating_add(1);
            (
                "-",
                rest,
                Some(n),
                None,
                Style::default().fg(pal.del).bg(pal.del_bg),
            )
        } else if let Some(rest) = raw.strip_prefix(' ') {
            let o = old_ln;
            let n = new_ln;
            old_ln = old_ln.saturating_add(1);
            new_ln = new_ln.saturating_add(1);
            (" ", rest, Some(o), Some(n), Style::default().fg(pal.text))
        } else {
            out.push(Line::from(Span::styled(
                raw.to_string(),
                Style::default().fg(pal.mute),
            )));
            continue;
        };
        let gutter = Style::default().fg(pal.mute);
        out.push(Line::from(vec![
            Span::styled(fmt_num(old_n, width), gutter),
            Span::styled(" ", gutter),
            Span::styled(fmt_num(new_n, width), gutter),
            Span::styled(" │", gutter),
            Span::styled(sign.to_string(), style),
            Span::styled(body.to_string(), style),
        ]));
    }
    if out.is_empty() {
        out.push(Line::from(Span::styled(
            "(empty patch)".to_string(),
            Style::default().fg(pal.mute),
        )));
    }
    out
}

/// Visible width of a ratatui line (sum of span content lengths).
pub fn line_width(line: &Line<'_>) -> usize {
    line.spans.iter().map(|s| s.content.chars().count()).sum()
}

/// Max visible width across highlighted patch lines.
pub fn max_line_width(lines: &[Line<'_>]) -> usize {
    lines.iter().map(line_width).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pal() -> HighlightPalette {
        HighlightPalette {
            text: Color::White,
            mute: Color::Gray,
            add: Color::Green,
            del: Color::Red,
            hunk: Color::Cyan,
            keyword: Color::Magenta,
            string: Color::Yellow,
            comment: Color::DarkGray,
            number: Color::LightBlue,
            function: Color::LightCyan,
            typ: Color::LightMagenta,
            add_bg: Color::Rgb(20, 40, 20),
            del_bg: Color::Rgb(40, 20, 20),
        }
    }

    #[test]
    fn highlight_rust_diff_strips_noise_and_styles_code() {
        let diff = "\
diff --git a/foo.rs b/foo.rs
index 111..222 100644
--- a/foo.rs
+++ b/foo.rs
@@ -1,3 +1,3 @@
 fn main() {
-    println!(\"hi\");
+    println!(\"hello\");
 }
";
        let lines = highlight_diff("foo.rs", diff, &pal());
        let joined: String = lines
            .iter()
            .flat_map(|l| l.spans.iter().map(|s| s.content.as_ref()))
            .collect();
        assert!(
            !joined.contains("diff --git"),
            "noise headers must be stripped: {joined}"
        );
        assert!(
            !joined.contains("index "),
            "index line must be stripped: {joined}"
        );
        assert!(joined.contains("@@ -1,3 +1,3 @@"));
        // Added line carries a '+' sign span.
        let added = lines
            .iter()
            .find(|l| l.spans.iter().any(|s| s.content == "+"))
            .expect("expected an added line");
        assert!(added.spans.len() > 1);
    }

    #[test]
    fn line_numbers_track_hunk_starts() {
        let diff = "\
@@ -10,2 +10,2 @@
 context
-old
+new
";
        let lines = highlight_diff("foo.txt", diff, &pal());
        let del = lines
            .iter()
            .find(|l| l.spans.iter().any(|s| s.content == "-"))
            .expect("deleted line");
        let texts: Vec<&str> = del.spans.iter().map(|s| s.content.as_ref()).collect();
        // After the context line at 10, the deletion is old line 11.
        assert!(
            texts.iter().any(|t| t.trim() == "11"),
            "expected old line 11 in gutter: {texts:?}"
        );
    }

    #[test]
    fn unknown_extension_falls_back_without_panic() {
        let diff = "+hello world\n-goodbye\n";
        let lines = highlight_diff("weird.nope", diff, &pal());
        assert_eq!(lines.len(), 2);
    }

    #[test]
    fn binary_stub_is_single_muted_line() {
        let lines = highlight_diff("x.bin", "(binary file: x.bin)\n", &pal());
        assert_eq!(lines.len(), 1);
    }

    #[test]
    fn parse_hunk_starts_handles_optional_counts() {
        assert_eq!(parse_hunk_starts("@@ -1,3 +1,4 @@ fn"), Some((1, 1)));
        assert_eq!(parse_hunk_starts("@@ -5 +7 @@"), Some((5, 7)));
    }
}
