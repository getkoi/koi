//! Explicit one-off worktree delete (`sj delete`).

use crate::cache;
use crate::home::Home;
use crate::name::validate_slug;
use crate::prompt;
use crate::status;
use crate::worktree::{self, RemoveOpts};
use anyhow::{bail, Result};

pub fn run(home: &Home, repo: &str, task: &str, yes: bool, force: bool) -> Result<()> {
    validate_slug(task, "task")?;
    let repo = cache::resolve_name(home, repo)?;
    let path = worktree::require(home, &repo, task)?;
    if status::is_dirty(&path) && !force {
        bail!(
            "{} is dirty — pass --force to delete uncommitted work",
            path.display()
        );
    }
    if !yes
        && !prompt::confirm(&format!(
            "Delete worktree {}/{} and local branch {task}? [y/N] ",
            repo, task
        ))?
    {
        eprintln!("Aborted.");
        return Ok(());
    }
    worktree::remove(
        home,
        &repo,
        task,
        RemoveOpts {
            force_worktree: force,
            force_branch: true,
        },
    )?;
    eprintln!("removed {repo}/{task}");
    Ok(())
}
