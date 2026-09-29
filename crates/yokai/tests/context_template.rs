//! The run file `begin` copies is `skills/junji/templates/CONTEXT.template.md`.
//! A `context-file` fence shows a span of that file. List indent around the fence
//! is not part of the span and is not a valid oldString.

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

struct QuotedSpan {
    dedented: String,
    raw: String,
    indent: usize,
}

/// Spans inside `context-file` fences. `dedented` drops the fence's list indent.
/// `raw` keeps it, which is what a paste of the fence body would search for.
fn context_file_spans(text: &str) -> Vec<QuotedSpan> {
    let lines: Vec<&str> = text.lines().collect();
    let mut spans = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        let marker = line.trim_start();
        if marker == "```context-file" {
            let indent = line.len() - marker.len();
            index += 1;
            let mut dedented = Vec::new();
            let mut raw = Vec::new();
            while index < lines.len() && lines[index].trim_start() != "```" {
                let content = lines[index];
                raw.push(content);
                if content.is_empty() {
                    dedented.push("");
                } else {
                    assert!(
                        content.len() >= indent && content[..indent].chars().all(|c| c == ' '),
                        "context-file line is indented less than its fence: {content:?}"
                    );
                    dedented.push(&content[indent..]);
                }
                index += 1;
            }
            assert!(index < lines.len(), "unclosed context-file fence");
            spans.push(QuotedSpan {
                dedented: dedented.join("\n"),
                raw: raw.join("\n"),
                indent,
            });
        }
        index += 1;
    }
    spans
}

fn slice_between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let from = text
        .find(start)
        .unwrap_or_else(|| panic!("missing {start}"));
    let rest = &text[from..];
    let to = rest
        .find(end)
        .unwrap_or_else(|| panic!("missing end after {start}"));
    rest[..to].trim_end()
}

fn quoted_in(relative: &str) -> Vec<String> {
    context_file_spans(&read_skill(relative))
        .into_iter()
        .map(|span| span.dedented)
        .collect()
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
                !span.dedented.trim().is_empty(),
                "{} has an empty context-file block",
                path.display()
            );
            assert!(
                template.contains(&span.dedented),
                "{} quotes a CONTEXT span that begin does not copy:\n{}",
                path.display(),
                span.dedented
            );
            if span.indent > 0 {
                assert!(
                    !template.contains(&span.raw),
                    "{} list indent is not an oldString; the raw fence body must miss:\n{}",
                    path.display(),
                    span.raw
                );
            }
            spans.push(span);
        }
    }
    assert!(
        spans.iter().any(|span| span.indent > 0),
        "expected a list-indented context-file fence"
    );
    assert!(
        spans.len() >= 11,
        "expected the verb placeholders that begin copies, found {}",
        spans.len()
    );
}

#[test]
fn begin_plan_and_grill_quote_the_remaining_template_spans() {
    let template = read_skill("templates/CONTEXT.template.md");
    let file_map = slice_between(
        &template,
        "- **Port / change from:**",
        "\n\n## Deliverable spec model",
    );
    let short_language = slice_between(
        &template,
        "**<Canonical term>**:\n<Definition.>",
        "\n\n## Locked decisions",
    );
    let deliverable = slice_between(&template, "- **Format:**", "\n\n## Standing overrides");
    let code_style = slice_between(&template, "<Point to the repo's style guide", "\n");
    let locked = slice_between(
        &template,
        "- **<Area, e.g. Architecture>:**",
        "\n\n## Design contract",
    );
    let skills_must = slice_between(
        &template,
        "- `<path>` (`<name>`) — <when as the docs state",
        "\n",
    );
    let skills_by_role = slice_between(&template, "- **design:**", "\n\n## Toolchain");
    let bar = slice_between(&template, "- **Language gates:**", "\n\nWire the project's");
    let overrides = slice_between(&template, "- **Branch:**", "\n\n## Code style");
    let begin = quoted_in("verbs/begin.md");
    let plan = quoted_in("verbs/plan.md");
    let grill = quoted_in("verbs/grill.md");
    for (verb, spans, required) in [
        (
            "begin",
            &begin,
            [file_map, short_language, deliverable].as_slice(),
        ),
        (
            "plan",
            &plan,
            [file_map, deliverable, code_style].as_slice(),
        ),
        (
            "grill",
            &grill,
            [
                short_language,
                locked,
                skills_must,
                skills_by_role,
                bar,
                overrides,
            ]
            .as_slice(),
        ),
    ] {
        for span in required {
            assert!(
                spans.iter().any(|got| got == span),
                "{verb} does not quote this template span:\n{span}"
            );
        }
    }
}

#[test]
fn grill_does_not_name_a_term_marker_missing_from_the_template() {
    let grill = read_skill("verbs/grill.md");
    let template = read_skill("templates/CONTEXT.template.md");
    assert!(!template.contains("**Term**:"));
    assert!(!grill.contains("**Term**:"));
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
