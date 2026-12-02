use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use icu_properties::{CodePointMapData, props::NumericType};

fn read(path: &Path) -> Result<String> {
    Ok(fs::read_to_string(path)
        .with_context(|| format!("reading {}", path.display()))?
        .replace("\r\n", "\n")
        .replace('\r', "\n"))
}

fn strip_tag<'a>(line: &'a str, tags: &[&str]) -> Option<&'a str> {
    tags.iter()
        .find_map(|tag| line.strip_prefix(tag))
        .map(str::trim_start)
}

fn is_phase_heading(line: &str) -> bool {
    let Some(mut rest) = line.trim_start().strip_prefix("###").map(str::trim_start) else {
        return false;
    };
    for tags in [
        &["[gated]"][..],
        &["[plain]", "[swarm]"],
        &["[low]", "[medium]", "[high]", "[ultra]"],
    ] {
        rest = strip_tag(rest, tags).unwrap_or(rest);
    }
    strip_tag(
        rest,
        &["[todo]", "[planning]", "[building]", "[sealing]", "[done]"],
    )
    .and_then(|rest| rest.strip_prefix('P'))
    .and_then(|id| id.chars().next())
    .is_some_and(|ch| {
        matches!(
            CodePointMapData::<NumericType>::new().get(ch),
            NumericType::Decimal | NumericType::Digit
        )
    })
}

fn check_backlog(skill: &Path) -> Result<()> {
    for (sample, expected) in [
        ("### [todo] P0 - Port the CLI entrypoint", true),
        (
            "### [gated] [swarm] [high] [todo] P2 - Rewrite adapters",
            true,
        ),
        ("### [swarm] [todo] P1 - migrate handlers", true),
        ("### [weird] [todo] P0 - nope", false),
        ("## Verification bar", false),
        ("### Notes", false),
    ] {
        ensure!(
            is_phase_heading(sample) == expected,
            "phase parser mismatch for {sample:?}"
        );
    }
    let template = read(&skill.join("templates/BACKLOG.template.md"))?;
    let hits: Vec<_> = template
        .lines()
        .filter(|line| is_phase_heading(line))
        .collect();
    ensure!(
        hits.is_empty(),
        "BACKLOG.template.md must not contain ### headings yokai would parse as phases:\n{}",
        hits.join("\n")
    );
    Ok(())
}

fn markdown_files(dir: &Path, paths: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            markdown_files(&path, paths)?;
        } else if path.extension().is_some_and(|ext| ext == "md") && path.is_file() {
            paths.push(path);
        }
    }
    Ok(())
}

fn check_quotes(skill: &Path, template: &str) -> Result<BTreeMap<PathBuf, Vec<String>>> {
    let mut files = Vec::new();
    markdown_files(skill, &mut files)?;
    files.sort();
    let mut quotes = BTreeMap::new();
    let mut count = 0;
    let mut has_indented = false;
    for path in files {
        let text = read(&path)?;
        let origin = path.display();
        let mut lines = text.lines();
        let mut spans = Vec::new();
        while let Some(line) = lines.next() {
            if line.trim_start() != "```context-file" {
                continue;
            }
            let indentation = line.chars().count() - "```context-file".len();
            let prefix = " ".repeat(indentation);
            let mut raw = Vec::new();
            let mut body = Vec::new();
            loop {
                let line = lines
                    .next()
                    .with_context(|| format!("{origin}: unclosed context-file fence"))?;
                if line.trim_start() == "```" {
                    break;
                }
                raw.push(line);
                body.push(if line.is_empty() {
                    ""
                } else {
                    line.strip_prefix(&prefix).with_context(|| {
                        format!(
                            "{origin}: context-file line is indented less than its fence: {line:?}"
                        )
                    })?
                });
            }
            let span = body.join("\n");
            ensure!(
                !span.trim().is_empty(),
                "{origin} has an empty context-file block"
            );
            ensure!(
                template.contains(&span),
                "{origin} quotes a CONTEXT span that begin does not copy:\n{span}"
            );
            if indentation > 0 {
                has_indented = true;
                let raw = raw.join("\n");
                ensure!(
                    !template.contains(&raw),
                    "{origin} list indent is not an oldString; the raw fence body must miss:\n{raw}"
                );
            }
            count += 1;
            spans.push(span);
        }
        quotes.insert(path.strip_prefix(skill)?.to_owned(), spans);
    }
    ensure!(has_indented, "expected a list-indented context-file fence");
    ensure!(
        count >= 11,
        "expected the verb placeholders that begin copies, found {count}"
    );
    Ok(quotes)
}

fn check_verb_spans(template: &str, quotes: &BTreeMap<PathBuf, Vec<String>>) -> Result<()> {
    for (start, end, verbs) in [
        (
            "- **Port / change from:**",
            "\n\n## Deliverable spec model",
            &["begin", "plan"][..],
        ),
        (
            "**<Canonical term>**:\n<Definition.>",
            "\n\n## Locked decisions",
            &["begin", "grill"],
        ),
        (
            "- **Format:**",
            "\n\n## Standing overrides",
            &["begin", "plan"],
        ),
        ("<Point to the repo's style guide", "\n", &["plan"]),
        (
            "- **<Area, e.g. Architecture>:**",
            "\n\n## Design contract",
            &["grill"],
        ),
        (
            "- `<path>` (`<name>`) — <when as the docs state",
            "\n",
            &["grill"],
        ),
        ("- **design:**", "\n\n## Toolchain", &["grill"]),
        (
            "- **Language gates:**",
            "\n\nWire the project's",
            &["grill"],
        ),
        ("- **Branch:**", "\n\n## Code style", &["grill"]),
    ] {
        let at = template
            .find(start)
            .with_context(|| format!("missing {start:?}"))?;
        let (span, _) = template[at..]
            .split_once(end)
            .with_context(|| format!("missing end after {start:?}"))?;
        for verb in verbs {
            let path = PathBuf::from(format!("verbs/{verb}.md"));
            let spans = quotes
                .get(&path)
                .with_context(|| format!("missing {}", path.display()))?;
            ensure!(
                spans.iter().any(|s| s == span.trim_end()),
                "{verb} does not quote this template span:\n{span}"
            );
        }
    }
    Ok(())
}

fn check_sections(template: &str, grill: &str) -> Result<()> {
    ensure!(
        !template.contains("**Term**:") && !grill.contains("**Term**:"),
        "grill names a term marker missing from the template contract"
    );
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
        ensure!(
            template.contains(heading),
            "CONTEXT.template.md is missing {heading}"
        );
    }
    let illustration = "**Turn**:\nOne prompt→stop exchange with an agent";
    ensure!(
        grill.contains("It is not text already in `.koi/run/CONTEXT.md`"),
        "grill illustration note is missing"
    );
    ensure!(
        grill.contains(illustration),
        "grill illustration is missing"
    );
    ensure!(
        !template.contains(illustration),
        "the grill illustration must not be copied into a project's CONTEXT.md"
    );
    Ok(())
}

pub fn run(root: Option<PathBuf>) -> Result<()> {
    let skill = match root {
        Some(root) => root.join("skills/junji"),
        None => {
            let cwd = std::env::current_dir()?;
            cwd.ancestors()
                .map(|dir| dir.join("skills/junji"))
                .find(|dir| dir.join("SKILL.md").is_file())
                .context(
                    "Cannot find skills/junji/SKILL.md. Pass --root to select a Junji checkout",
                )?
        }
    };
    if !skill.join("SKILL.md").is_file() {
        bail!("missing {}", skill.join("SKILL.md").display());
    }
    let board: serde_json::Value =
        serde_json::from_str(&read(&skill.join("templates/BOARD.template.json"))?)?;
    ensure!(
        board == serde_json::json!({"nextAction":"/junji plan","tasks":[]}),
        "New board must start at /junji plan with empty tasks"
    );
    let legacy = read(&skill.join("templates/BACKLOG.template.md"))?;
    let notes = read(&skill.join("templates/NOTES.template.md"))?;
    let section = legacy
        .split_once("## Carry-forward decisions")
        .and_then(|(_, tail)| tail.split_once("\n## Tasks"))
        .context("Missing carry-forward section in backlog template")?
        .0;
    ensure!(
        notes.trim_end() == format!("## Carry-forward decisions{}", section.trim_end()),
        "Notes template must preserve the legacy carry-forward text"
    );
    check_backlog(&skill)?;
    let template = read(&skill.join("templates/CONTEXT.template.md"))?;
    let quotes = check_quotes(&skill, &template)?;
    check_verb_spans(&template, &quotes)?;
    check_sections(&template, &read(&skill.join("verbs/grill.md"))?)
}
