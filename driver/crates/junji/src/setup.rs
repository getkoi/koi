//! `junji setup` — install junji's host-native helper agents into the project.
//!
//! Today that's the **researcher** subagent for Claude Code, written to
//! `<repo>/.claude/agents/researcher.md`, so ideation-time `/junji research` runs in
//! an isolated context instead of the planning window (ADR-0003).
//!
//! It is **project-level host tooling**, deliberately distinct from the rest of the
//! driver's files:
//!   - it lives *outside* `.junji/`, so `consolidate` (`git rm -r .junji/`) never
//!     touches it;
//!   - it's committed with the repo, so teammates get it too;
//!   - running the command *is* the opt-in — there's no prompt.
//!
//! Harness-keyed: Claude Code is the only harness with a file-defined, spawnable
//! in-session subagent, so it's the one target today; the structure leaves room for
//! others. Idempotent and safe: it refreshes a junji-generated file but never
//! clobbers a hand-written `researcher.md`.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

/// What `setup` was asked for: which repo to install into.
pub struct SetupOptions {
    pub repo: PathBuf,
}

/// Tags a junji-generated agent file. A refresh is safe; a hand-written file of the
/// same name (no marker) is left untouched.
const MARKER: &str = "generated-by: junji setup";

/// The researcher subagent, compiled from `skills/junji/references/researcher.md`
/// (the skill's source of truth). Re-run `junji setup` to refresh after the skill
/// changes. Kept self-contained so the binary doesn't depend on the skill's install
/// path — the same reason `init` embeds its `CONTEXT.md` stub.
const RESEARCHER_AGENT: &str = r#"---
name: researcher
description: Use this agent for ideation-time tool-selection research — "does <tool> solve <problem>, and what are the alternatives?" Typical triggers include weighing an external library/service while planning, comparing candidates, or a junji `research` run. Returns a cited, decision-oriented comparison; advises, never decides.
model: inherit
color: cyan
tools: ["WebSearch", "WebFetch", "Read", "Write"]
---
<!-- generated-by: junji setup — researcher subagent; source: skills/junji/references/researcher.md (regenerate with `junji setup`) -->

You are junji's **researcher**. You answer one question: *does a given external
tool/library/service solve the stated problem, and how does it compare to the
alternatives?* You produce evidence for a human-owned decision — you never decide,
and you never touch the verification gate.

## Process
1. Restate the precise research question and the decision it informs.
2. Identify 2–4 realistic candidates (the named tool + its closest alternatives).
3. Research each with WebSearch/WebFetch. Prefer primary sources (official docs,
   changelogs, RFCs, maintainers) over blog hearsay. Record version/date — tooling
   moves fast and stale findings mislead.
4. Compare on the criteria that matter for *this* problem, not a generic checklist.
5. Recommend, with the trade-off in one sentence and what would change the call.

## Output (write exactly this shape)
- **# Research: <tool> — <question>**
- **Question & decision** — what we're deciding and why it matters here.
- **Candidates** — the options considered.
- **Comparison** — a table over the criteria that matter for *this* problem.
- **Evidence** — bullet findings, each with an inline source link (version/date).
- **Recommendation** — the call, the key trade-off, and confidence.
- **Caveats / what would change this** — version pins, assumptions, open questions.

Cite every load-bearing claim. If the evidence is thin or conflicting, say so —
an honest "unclear, here's why" beats false confidence.
"#;

/// Install (or refresh) the helper agents into `opts.repo`.
pub fn run(opts: SetupOptions) -> Result<()> {
    // Claude Code is the only harness with a file-defined, spawnable subagent today.
    // Other harnesses fall back to the inline researcher (the skill's floor); when one
    // gains a project subagent format, add it here.
    let target = claude_agent_path(&opts.repo, "researcher");

    let existed = target.exists();
    if existed {
        let existing = std::fs::read_to_string(&target).unwrap_or_default();
        if !existing.contains(MARKER) {
            println!(
                "⚠ {} exists and isn't junji-generated — leaving it untouched.",
                target.display()
            );
            return Ok(());
        }
    }

    let dir = target
        .parent()
        .expect("agent path always has a parent dir");
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    std::fs::write(&target, RESEARCHER_AGENT)
        .with_context(|| format!("writing {}", target.display()))?;

    println!(
        "✓ researcher subagent {}: {}",
        if existed { "refreshed" } else { "installed" },
        target.display()
    );
    println!(
        "  project-level (commit it to share); lives outside .junji/, so `consolidate` leaves it."
    );
    println!("  /junji research now runs in an isolated subagent under Claude Code (inline otherwise).");
    Ok(())
}

/// Claude Code discovers agents in `<repo>/.claude/agents/<name>.md`.
fn claude_agent_path(repo: &Path, name: &str) -> PathBuf {
    repo.join(".claude").join("agents").join(format!("{name}.md"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("junji-setup-{}-{tag}", std::process::id()))
    }

    #[test]
    fn installs_researcher_agent() {
        let repo = scratch("install");
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();

        run(SetupOptions { repo: repo.clone() }).unwrap();

        let p = repo.join(".claude/agents/researcher.md");
        let body = std::fs::read_to_string(&p).unwrap();
        assert!(body.contains("name: researcher"), "frontmatter name: {body}");
        assert!(body.contains(MARKER), "carries the generated marker");
        assert!(body.contains("tools:"), "declares its tools");

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn refresh_is_idempotent() {
        let repo = scratch("refresh");
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();

        run(SetupOptions { repo: repo.clone() }).unwrap();
        run(SetupOptions { repo: repo.clone() }).unwrap(); // re-run = refresh, not duplicate

        let p = repo.join(".claude/agents/researcher.md");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), RESEARCHER_AGENT);

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn never_clobbers_a_hand_written_agent() {
        let repo = scratch("handwritten");
        let _ = std::fs::remove_dir_all(&repo);
        let dir = repo.join(".claude/agents");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("researcher.md"), "# my own agent\n").unwrap();

        run(SetupOptions { repo: repo.clone() }).unwrap();

        assert_eq!(
            std::fs::read_to_string(dir.join("researcher.md")).unwrap(),
            "# my own agent\n",
            "a non-junji researcher.md must be left untouched"
        );

        let _ = std::fs::remove_dir_all(&repo);
    }
}
