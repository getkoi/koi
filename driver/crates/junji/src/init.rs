//! `junji init` — scaffold a bare working folder so the `begin` skill has
//! somewhere to land.
//!
//! This is the *thinnest possible* scaffold: it creates the working folder
//! (default `.junji/`) and drops a placeholder `CONTEXT.md` whose body just
//! points the reader back at the junji skill (`/junji begin`). It writes
//! nothing else — no `WORKLOG.md`, no `phases/`, no gate. The skill's `begin`
//! verb replaces this stub with the real skeleton.
//!
//! The presence of `CONTEXT.md` *without* a `WORKLOG.md` is exactly the
//! "init stub" state the skill's dispatch recognizes as "run `begin`".
//!
//! Safety — init never destroys existing work. It only ever creates, or
//! refreshes *its own* stub:
//!   * a `WORKLOG.md` ⇒ a real, in-flight project → refuse;
//!   * a `CONTEXT.md` that isn't our stub ⇒ hand-written / `begin`-filled → refuse;
//!   * otherwise (nothing, or our own stub) → (re)write the stub. Idempotent.

use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

/// The placeholder written to `.junji/CONTEXT.md`. Its only jobs are to exist
/// (marking the folder initialized) and to point a reader at `/junji begin`.
/// `begin` overwrites it with the real CONTEXT skeleton.
pub const CONTEXT_STUB: &str = r#"# junji — not scaffolded yet

This folder was created by `junji init`. The real junji files have **not** been
written yet — this `CONTEXT.md` is a placeholder.

## Next step

Open this repo in Claude Code and run:

    /junji begin

`begin` replaces this stub with the real `CONTEXT.md` skeleton and lays down
`HOW-WE-WORK.md`, `WORKLOG.md`, and `phases/`. After that the pipeline is:

- `/junji plan` — turn your RFC/ADR/PRD/idea into `PLAN.md` (reason + grill), and
  pin the verification bar.
- `/junji refine` — break the plan into an ordered phase list.
- `/junji next` — run one phase end to end (repeat until done).
- `/junji consolidate` — collapse everything into one repo-native spec.

Full pipeline: `begin → plan → refine → next ↺ → consolidate`.
"#;

/// Create a bare working folder with a `CONTEXT.md` stub. Idempotent over an
/// empty folder or our own stub; refuses to touch a real project (`WORKLOG.md`)
/// or a non-stub `CONTEXT.md`.
pub async fn run(working_folder: &Path) -> Result<()> {
    let worklog = working_folder.join("WORKLOG.md");
    if worklog.is_file() {
        bail!(
            "{} already holds a junji project ({} exists) — init won't overwrite it.\n  \
             Continue with `/junji next`, or see `WORKLOG.md › Next action` for the next verb.",
            working_folder.display(),
            worklog.display()
        );
    }

    let context = working_folder.join("CONTEXT.md");
    let reinit = match std::fs::read_to_string(&context) {
        Ok(existing) if existing == CONTEXT_STUB => true, // our own stub — fine to refresh
        Ok(_) => bail!(
            "{} already exists and isn't an init stub — refusing to overwrite it.\n  \
             It looks hand-written or already scaffolded; remove it or run `/junji begin`.",
            context.display()
        ),
        Err(_) => false, // absent (or unreadable) — treat as a fresh init
    };

    std::fs::create_dir_all(working_folder)
        .with_context(|| format!("creating {}", working_folder.display()))?;
    std::fs::write(&context, CONTEXT_STUB)
        .with_context(|| format!("writing {}", context.display()))?;

    if reinit {
        println!(
            "✓ re-initialized {} (stub refreshed)",
            working_folder.display()
        );
    } else {
        println!("✓ initialized {}", working_folder.display());
    }
    println!("  next: open this repo in Claude Code and run  /junji begin");

    // `.junji/` is meant to be git-committed durable memory — flag a non-repo softly.
    if !is_git_repo(working_folder).await {
        println!("  note: not inside a git repo — `.junji/` is committed durable memory; `git init` first");
    }
    Ok(())
}

/// Best-effort "is the target inside a git work tree?" — a non-fatal hint only.
/// Checks the working folder's parent (the repo root), falling back to the cwd.
async fn is_git_repo(working_folder: &Path) -> bool {
    let dir = working_folder
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    tokio::process::Command::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .current_dir(&dir)
        .output()
        .await
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A unique temp dir per test (tests share one process, so names must differ).
    fn scratch(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("junji-init-{}-{tag}", std::process::id()))
    }

    #[tokio::test]
    async fn creates_stub_in_empty_dir() {
        let wf = scratch("empty");
        let _ = std::fs::remove_dir_all(&wf);

        run(&wf).await.unwrap();

        let context = std::fs::read_to_string(wf.join("CONTEXT.md")).unwrap();
        assert_eq!(context, CONTEXT_STUB);
        assert!(context.contains("/junji begin"));
        // init writes the stub and nothing else — no WORKLOG yet.
        assert!(!wf.join("WORKLOG.md").exists());

        let _ = std::fs::remove_dir_all(&wf);
    }

    #[tokio::test]
    async fn refuses_when_worklog_present() {
        let wf = scratch("worklog");
        let _ = std::fs::remove_dir_all(&wf);
        std::fs::create_dir_all(&wf).unwrap();
        std::fs::write(wf.join("WORKLOG.md"), "# real project\n").unwrap();
        std::fs::write(wf.join("CONTEXT.md"), "ORIGINAL").unwrap();

        assert!(run(&wf).await.is_err());
        // A real project's CONTEXT.md must be left untouched.
        assert_eq!(
            std::fs::read_to_string(wf.join("CONTEXT.md")).unwrap(),
            "ORIGINAL"
        );

        let _ = std::fs::remove_dir_all(&wf);
    }

    #[tokio::test]
    async fn refuses_to_clobber_a_non_stub_context() {
        let wf = scratch("nonstub");
        let _ = std::fs::remove_dir_all(&wf);
        std::fs::create_dir_all(&wf).unwrap();
        std::fs::write(wf.join("CONTEXT.md"), "# hand-written glossary\n").unwrap();

        assert!(run(&wf).await.is_err());
        assert_eq!(
            std::fs::read_to_string(wf.join("CONTEXT.md")).unwrap(),
            "# hand-written glossary\n"
        );

        let _ = std::fs::remove_dir_all(&wf);
    }

    #[tokio::test]
    async fn is_idempotent_over_its_own_stub() {
        let wf = scratch("idem");
        let _ = std::fs::remove_dir_all(&wf);

        run(&wf).await.unwrap();
        // Re-running over our own stub is safe and keeps the stub intact.
        run(&wf).await.unwrap();
        assert_eq!(
            std::fs::read_to_string(wf.join("CONTEXT.md")).unwrap(),
            CONTEXT_STUB
        );

        let _ = std::fs::remove_dir_all(&wf);
    }
}
