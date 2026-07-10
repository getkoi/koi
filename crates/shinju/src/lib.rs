//! Shinju — create a git worktree from `main` and return its absolute path.
//!
//! The binary prints that path on stdout so a shell wrapper can `cd` into it.
//! Diagnostics go to stderr. Uses `gh` to clone and `git` for fetch/worktree.

mod git;

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{bail, Context, Result};
use clap::Parser;

/// CLI entry used by both `shinju` and `sj` binaries.
pub fn cli_main() -> ExitCode {
    match try_cli() {
        Ok(path) => {
            println!("{}", path.display());
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("✗ {err:#}");
            ExitCode::FAILURE
        }
    }
}

#[derive(Parser, Debug)]
#[command(
    name = "shinju",
    version,
    about = "Fetch main, create a new branch worktree, print its path"
)]
struct Cli {
    /// Branch name, or GitHub repo when a second arg is given.
    arg1: String,
    /// Branch name when cloning a repo.
    arg2: Option<String>,
}

fn try_cli() -> Result<PathBuf> {
    let cli = Cli::parse();
    let args: Vec<String> = match cli.arg2 {
        Some(branch) => vec![cli.arg1, branch],
        None => vec![cli.arg1],
    };
    let mode = parse_mode(&args)?;
    let cwd = env::current_dir()?;
    run(mode, &cwd)
}

/// How the CLI was invoked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// `shinju <branch>` — worktree for the repo containing cwd.
    InRepo { branch: String },
    /// `shinju <repo> <branch>` — ensure bare store, then worktree.
    Clone { repo: String, branch: String },
}

/// Parse positional args into a mode. Arg count decides; no guessing.
pub fn parse_mode(args: &[String]) -> Result<Mode> {
    match args {
        [branch] => Ok(Mode::InRepo {
            branch: branch.clone(),
        }),
        [repo, branch] => Ok(Mode::Clone {
            repo: repo.clone(),
            branch: branch.clone(),
        }),
        [] => bail!("usage: shinju <branch> | shinju <repo> <branch>"),
        _ => bail!("usage: shinju <branch> | shinju <repo> <branch>"),
    }
}

/// Sanitize a branch name into a single path segment.
///
/// Replaces path separators and other unsafe characters with `-`.
pub fn sanitize_branch(branch: &str) -> String {
    let mut out = String::with_capacity(branch.len());
    for ch in branch.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == '.' {
            out.push(ch);
        } else {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "branch".to_string()
    } else {
        trimmed
    }
}

/// Folder name for a GitHub repo ref (`owner/name` → `name`, else the whole string).
pub fn repo_dir_name(repo: &str) -> &str {
    repo.rsplit('/').next().unwrap_or(repo)
}

/// Whether `common_dir` looks like a bare store (`.bare` or `name.git`, not `.git`).
pub fn is_bare_common_dir(common_dir: &Path) -> bool {
    common_dir
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| name == ".bare" || (name.ends_with(".git") && name != ".git"))
}

/// Resolve where the new worktree directory should live (in-repo rules).
///
/// - Bare (`.bare` / `*.git`): `<bare-parent>/<sanitized-branch>`
/// - Normal clone: `<repo-parent>/<repo-dirname>-<sanitized-branch>`
pub fn worktree_path_in_repo(repo_root: &Path, common_dir: &Path, branch: &str) -> Result<PathBuf> {
    let slug = sanitize_branch(branch);
    if is_bare_common_dir(common_dir) {
        let parent = common_dir
            .parent()
            .with_context(|| format!("bare store has no parent: {}", common_dir.display()))?;
        Ok(parent.join(slug))
    } else {
        let parent = repo_root
            .parent()
            .with_context(|| format!("repo root has no parent: {}", repo_root.display()))?;
        let dirname = repo_root
            .file_name()
            .and_then(|n| n.to_str())
            .context("repo root has no directory name")?;
        Ok(parent.join(format!("{dirname}-{slug}")))
    }
}

/// Resolve worktree path for clone mode: `<parent>/<sanitized-branch>`.
pub fn worktree_path_clone(parent: &Path, branch: &str) -> PathBuf {
    parent.join(sanitize_branch(branch))
}

fn ensure_path_free(path: &Path) -> Result<()> {
    if path.exists() {
        bail!("worktree path already exists: {}", path.display());
    }
    Ok(())
}

fn absolute(path: &Path) -> Result<PathBuf> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        let cwd = std::env::current_dir().context("get current directory")?;
        Ok(cwd.join(path))
    }
}

/// Run shinju for `cwd` and return the absolute worktree path.
pub fn run(mode: Mode, cwd: &Path) -> Result<PathBuf> {
    git::require_tools()?;

    match mode {
        Mode::InRepo { branch } => run_in_repo(&branch, cwd),
        Mode::Clone { repo, branch } => run_clone(&repo, &branch, cwd),
    }
}

fn run_in_repo(branch: &str, cwd: &Path) -> Result<PathBuf> {
    let repo_root = PathBuf::from(
        git::rev_parse(cwd, "--show-toplevel")
            .context("not in a git repo; use `shinju <repo> <branch>`")?,
    );
    let common_raw = git::rev_parse(&repo_root, "--git-common-dir")?;
    let common_dir = {
        let p = PathBuf::from(&common_raw);
        if p.is_absolute() {
            p
        } else {
            repo_root.join(p)
        }
    };
    let common_dir = absolute(&common_dir)?;

    let path = worktree_path_in_repo(&repo_root, &common_dir, branch)?;
    let path = absolute(&path)?;
    ensure_path_free(&path)?;

    eprintln!("▸ fetch origin main …");
    git::fetch_origin_main(&common_dir)?;

    eprintln!("▸ worktree add -b {branch} → {}", path.display());
    git::worktree_add(&common_dir, branch, &path)?;

    Ok(path)
}

fn run_clone(repo: &str, branch: &str, cwd: &Path) -> Result<PathBuf> {
    let name = repo_dir_name(repo);
    let parent = cwd.join(name);
    let bare = parent.join(".bare");
    let path = worktree_path_clone(&parent, branch);
    let path = absolute(&path)?;
    ensure_path_free(&path)?;

    if !bare.exists() {
        eprintln!("▸ gh repo clone {repo} → {}", bare.display());
        git::gh_clone_bare(repo, &bare)?;
        // Bare clones need an explicit fetch refspec to see remote branches.
        git::config_set(
            &bare,
            "remote.origin.fetch",
            "+refs/heads/*:refs/remotes/origin/*",
        )?;
        eprintln!("▸ fetch origin …");
        git::fetch_origin(&bare)?;
    } else {
        eprintln!("▸ reuse {} — fetch origin main …", bare.display());
        git::fetch_origin_main(&bare)?;
    }

    eprintln!("▸ worktree add -b {branch} → {}", path.display());
    git::worktree_add(&bare, branch, &path)?;

    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn parse_mode_should_return_in_repo_when_one_arg() {
        let mode = parse_mode(&["feat/foo".into()]).unwrap();
        assert_eq!(
            mode,
            Mode::InRepo {
                branch: "feat/foo".into()
            }
        );
    }

    #[test]
    fn parse_mode_should_return_clone_when_two_args() {
        let mode = parse_mode(&["cli/cli".into(), "feat/foo".into()]).unwrap();
        assert_eq!(
            mode,
            Mode::Clone {
                repo: "cli/cli".into(),
                branch: "feat/foo".into()
            }
        );
    }

    #[test]
    fn parse_mode_should_err_when_zero_args() {
        assert!(parse_mode(&[]).is_err());
    }

    #[test]
    fn parse_mode_should_err_when_three_args() {
        assert!(parse_mode(&["a".into(), "b".into(), "c".into()]).is_err());
    }

    #[test]
    fn sanitize_branch_should_replace_slash_with_dash() {
        assert_eq!(sanitize_branch("feat/foo"), "feat-foo");
    }

    #[test]
    fn sanitize_branch_should_replace_spaces_and_colons() {
        assert_eq!(sanitize_branch("feat: bar"), "feat--bar");
    }

    #[test]
    fn sanitize_branch_should_fallback_when_empty_after_trim() {
        assert_eq!(sanitize_branch("///"), "branch");
    }

    #[test]
    fn repo_dir_name_should_take_last_segment() {
        assert_eq!(repo_dir_name("owner/name"), "name");
        assert_eq!(repo_dir_name("name"), "name");
    }

    #[test]
    fn is_bare_common_dir_should_detect_bare_and_dot_git_suffix() {
        assert!(is_bare_common_dir(Path::new("/tmp/cli/.bare")));
        assert!(is_bare_common_dir(Path::new("/tmp/cli.git")));
        assert!(!is_bare_common_dir(Path::new("/tmp/cli/.git")));
    }

    #[test]
    fn worktree_path_in_repo_should_use_bare_parent() {
        let path = worktree_path_in_repo(
            Path::new("/code/cli/main"),
            Path::new("/code/cli/.bare"),
            "feat/foo",
        )
        .unwrap();
        assert_eq!(path, PathBuf::from("/code/cli/feat-foo"));
    }

    #[test]
    fn worktree_path_in_repo_should_prefix_normal_clone() {
        let path = worktree_path_in_repo(
            Path::new("/code/mugen"),
            Path::new("/code/mugen/.git"),
            "feat/foo",
        )
        .unwrap();
        assert_eq!(path, PathBuf::from("/code/mugen-feat-foo"));
    }

    #[test]
    fn worktree_path_clone_should_join_parent_and_slug() {
        assert_eq!(
            worktree_path_clone(Path::new("/code/cli"), "feat/foo"),
            PathBuf::from("/code/cli/feat-foo")
        );
    }
}
