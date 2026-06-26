//! Guides — feedforward context injected into the coder's prompt *before* it acts,
//! to raise first-pass correctness (CONTEXT.md › Guide). The counterpart to the
//! feedback thread: a guide steers before, feedback corrects after.
//!
//! A `File` guide is injected *by reference* — the coder is told to read the path,
//! not handed its contents; an `Inline` guide is literal text. `render` builds the
//! prompt section, which the loop prepends ahead of the spec.

use std::fmt::Write as _;
use std::path::PathBuf;

/// Caller-supplied, static for the run.
#[derive(Debug, Clone)]
pub enum Guide {
    /// Inject by reference — the coder is told to read this path first.
    File(PathBuf),
    /// A short inline imperative.
    Inline(String),
}

/// Render the guides as a prompt section, or an empty string if there are none.
/// File guides are listed by path (read-by-reference); inline guides are literal.
pub(crate) fn render(guides: &[Guide]) -> String {
    if guides.is_empty() {
        return String::new();
    }

    let files: Vec<&PathBuf> = guides
        .iter()
        .filter_map(|g| match g {
            Guide::File(p) => Some(p),
            Guide::Inline(_) => None,
        })
        .collect();
    let inlines: Vec<&String> = guides
        .iter()
        .filter_map(|g| match g {
            Guide::Inline(t) => Some(t),
            Guide::File(_) => None,
        })
        .collect();

    let mut s = String::from("## Guides — read and follow these before you start\n");
    if !files.is_empty() {
        s.push_str("\nRead these files first and follow their conventions:\n");
        for p in files {
            let _ = writeln!(s, "- {}", p.display());
        }
    }
    if !inlines.is_empty() {
        s.push_str("\nAlso follow these conventions:\n");
        for t in inlines {
            let _ = writeln!(s, "- {t}");
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_guides_render_nothing() {
        assert!(render(&[]).is_empty());
    }

    #[test]
    fn renders_files_by_reference_and_inline_literally() {
        let guides = vec![
            Guide::File(PathBuf::from("/abs/CONVENTIONS.md")),
            Guide::Inline("all public fns need doc comments".into()),
        ];
        let s = render(&guides);
        assert!(s.contains("Guides"));
        assert!(s.contains("/abs/CONVENTIONS.md"));
        assert!(s.contains("all public fns need doc comments"));
    }
}
