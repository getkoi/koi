//! The run file `begin` copies is `skills/junji/templates/CONTEXT.template.md`.
//! Verb blocks tagged `context-file` are the spans an agent may search for in a
//! fresh copy. A list indent around the fence is not part of the span.

use std::path::{Path, PathBuf};

fn skill_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills/junji")
}

fn read_skill(relative: &str) -> String {
    let path = skill_root().join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("reading {}: {e}", path.display()))
}

fn markdown_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries =
        std::fs::read_dir(dir).unwrap_or_else(|e| panic!("reading {}: {e}", dir.display()));
    for entry in entries {
        let path = entry.unwrap_or_else(|e| panic!("dir entry: {e}")).path();
        if path.is_dir() {
            markdown_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "md") {
            out.push(path);
        }
    }
}

/// Spans inside `context-file` fences, with the fence's leading indent removed.
fn context_file_spans(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut spans = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        let marker = line.trim_start();
        if marker == "```context-file" {
            let indent = line.len() - marker.len();
            index += 1;
            let mut body = Vec::new();
            while index < lines.len() && lines[index].trim_start() != "```" {
                let content = lines[index];
                if content.is_empty() {
                    body.push("");
                } else {
                    assert!(
                        content.len() >= indent && content[..indent].chars().all(|c| c == ' '),
                        "context-file line is indented less than its fence: {content:?}"
                    );
                    body.push(&content[indent..]);
                }
                index += 1;
            }
            assert!(index < lines.len(), "unclosed context-file fence");
            spans.push(body.join("\n"));
        }
        index += 1;
    }
    spans
}

#[test]
fn context_file_spans_match_the_copied_template() {
    let template = read_skill("templates/CONTEXT.template.md");
    let mut files = Vec::new();
    markdown_files(&skill_root(), &mut files);
    let mut spans = Vec::new();
    for path in files {
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("reading {}: {e}", path.display()));
        for span in context_file_spans(&text) {
            assert!(
                !span.trim().is_empty(),
                "{} has an empty context-file block",
                path.display()
            );
            assert!(
                template.contains(&span),
                "{} quotes a CONTEXT span that begin does not copy:\n{span}",
                path.display()
            );
            spans.push(span);
        }
    }
    assert!(
        spans.len() >= 11,
        "expected the verb placeholders that begin copies, found {}",
        spans.len()
    );
}

#[test]
fn template_has_the_sections_verbs_fill() {
    let template = read_skill("templates/CONTEXT.template.md");
    for heading in [
        "## What this is",
        "## Language",
        "## Locked decisions",
        "## Design contract",
        "## Skills",
        "## Toolchain",
        "## Verification bar",
        "## File map",
        "## Deliverable spec model",
        "## Standing overrides",
        "## Code style & commits",
    ] {
        assert!(
            template.contains(heading),
            "CONTEXT.template.md is missing {heading}"
        );
    }
}

#[test]
fn grill_language_illustration_is_not_run_file_text() {
    let grill = read_skill("verbs/grill.md");
    let template = read_skill("templates/CONTEXT.template.md");
    assert!(grill.contains("It is not text already in `.koi/run/CONTEXT.md`"));
    let illustration = "**Turn**:\nOne prompt→stop exchange with an agent";
    assert!(grill.contains(illustration));
    assert!(
        !template.contains(illustration),
        "the grill illustration must not be copied into a project's CONTEXT.md"
    );
}
