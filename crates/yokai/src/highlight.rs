//! Syntax-highlight unified diffs for the Deliverable view (ADR-0019).
//! Runs off the draw path — callers pass the result into `UiState` and paint only.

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

    let ss = syntax_set();
    let syntax = syntax_for_path(path);
    let mut state = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    let mut out = Vec::new();

    for raw in diff.lines() {
        // Diff metadata / headers — no language highlight.
        if raw.starts_with("diff ")
            || raw.starts_with("index ")
            || raw.starts_with("+++")
            || raw.starts_with("---")
            || raw.starts_with("new file")
            || raw.starts_with("deleted file")
            || raw.starts_with("similarity")
            || raw.starts_with("rename ")
            || raw.starts_with("copy ")
        {
            out.push(Line::from(Span::styled(
                raw.to_string(),
                Style::default().fg(pal.mute),
            )));
            continue;
        }
        if raw.starts_with("@@") {
            out.push(Line::from(Span::styled(
                raw.to_string(),
                Style::default().fg(pal.hunk).add_modifier(Modifier::BOLD),
            )));
            continue;
        }

        let (gutter, body, gutter_style) = if let Some(rest) = raw.strip_prefix('+') {
            (
                "+",
                rest,
                Style::default().fg(pal.add).add_modifier(Modifier::BOLD),
            )
        } else if let Some(rest) = raw.strip_prefix('-') {
            (
                "-",
                rest,
                Style::default().fg(pal.del).add_modifier(Modifier::BOLD),
            )
        } else if let Some(rest) = raw.strip_prefix(' ') {
            (" ", rest, Style::default().fg(pal.mute))
        } else if raw == "\\ No newline at end of file" {
            out.push(Line::from(Span::styled(
                raw.to_string(),
                Style::default().fg(pal.mute).add_modifier(Modifier::ITALIC),
            )));
            continue;
        } else {
            // Unknown line — paint mute and skip parse so state stays coherent.
            out.push(Line::from(Span::styled(
                raw.to_string(),
                Style::default().fg(pal.mute),
            )));
            continue;
        };

        let mut spans = vec![Span::styled(gutter.to_string(), gutter_style)];
        match highlight_code_line(body, &mut state, &mut stack, ss, pal) {
            Ok(code_spans) => spans.extend(code_spans),
            Err(_) => spans.push(Span::styled(
                body.to_string(),
                Style::default().fg(pal.text),
            )),
        }
        out.push(Line::from(spans));
    }
    out
}

fn highlight_code_line(
    line: &str,
    state: &mut ParseState,
    stack: &mut ScopeStack,
    ss: &SyntaxSet,
    pal: &HighlightPalette,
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
        spans.push(Span::styled(text, Style::default().fg(fg)));
    }
    if spans.is_empty() && !line.is_empty() {
        spans.push(Span::styled(
            line.to_string(),
            Style::default().fg(pal.text),
        ));
    }
    Ok(spans)
}

/// Plain themed diff (no syntect) — fallback for restyle failures.
pub fn plain_diff(diff: &str, pal: &HighlightPalette) -> Vec<Line<'static>> {
    diff.lines()
        .map(|raw| {
            let style = if raw.starts_with('+') && !raw.starts_with("+++") {
                Style::default().fg(pal.add)
            } else if raw.starts_with('-') && !raw.starts_with("---") {
                Style::default().fg(pal.del)
            } else if raw.starts_with("@@") {
                Style::default().fg(pal.hunk)
            } else {
                Style::default().fg(pal.mute)
            };
            Line::from(Span::styled(raw.to_string(), style))
        })
        .collect()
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
        }
    }

    #[test]
    fn highlight_rust_diff_produces_styled_lines() {
        let diff = "\
diff --git a/foo.rs b/foo.rs
--- a/foo.rs
+++ b/foo.rs
@@ -1,3 +1,3 @@
 fn main() {
-    println!(\"hi\");
+    println!(\"hello\");
 }
";
        let lines = highlight_diff("foo.rs", diff, &pal());
        assert!(lines.len() >= 5);
        // Added line should start with '+'
        let added = lines
            .iter()
            .find(|l| l.spans.first().is_some_and(|s| s.content == "+"))
            .expect("expected an added line");
        assert!(added.spans.len() > 1);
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
}
