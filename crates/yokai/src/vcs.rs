//! Git checks and read-only deliverable inspection. The supervisor proves a phase
//! committed by comparing HEAD before and after — it never trusts the agent's claim.
//! The Deliverable view (ADR-0019) reuses these helpers for lazy manifest/patch loads.

use anyhow::{Context, Result};
use std::path::Path;
use tokio::process::Command;

/// Soft cap on files listed in a deliverable manifest (ADR-0019).
pub const MAX_FILES: usize = 200;
/// Soft cap on lines kept from a single-file patch.
pub const MAX_PATCH_LINES: usize = 2000;
/// Soft cap on raw patch bytes before truncation.
pub const MAX_PATCH_BYTES: usize = 256 * 1024;

/// One commit inside a proving `head_before..head_after` range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitInfo {
    pub sha: String,
    pub subject: String,
}

/// One path changed in a deliverable (or a selected commit within it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub path: String,
    /// Single-letter status from `git diff --name-status` (`A`/`M`/`D`/…).
    pub status: String,
    pub additions: Option<u32>,
    pub deletions: Option<u32>,
}

/// Full SHA of the current `HEAD`, or `None` if the repo has no commits yet (an
/// unborn `HEAD` — the normal state of a freshly-initialized project repo, e.g.
/// right after `/junji begin` before the first phase commits). Errors only
/// when `repo` isn't a git work tree at all.
pub async fn head(repo: &Path) -> Result<Option<String>> {
    let out = Command::new("git")
        .args(["rev-parse", "--verify", "--quiet", "HEAD"])
        .current_dir(repo)
        .output()
        .await
        .context("running git rev-parse")?;

    if out.status.success() {
        return Ok(Some(
            String::from_utf8_lossy(&out.stdout).trim().to_string(),
        ));
    }

    // Non-zero exit means either an unborn HEAD (no commits yet) or that this
    // isn't a git work tree. Distinguish them: a missing repo is a real error,
    // an empty one is just `None` (a first commit will register as progress).
    let inside = Command::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .current_dir(repo)
        .output()
        .await
        .context("running git rev-parse --is-inside-work-tree")?;

    if inside.status.success() && String::from_utf8_lossy(&inside.stdout).trim() == "true" {
        Ok(None)
    } else {
        anyhow::bail!(
            "not a git work tree at {} (init one and commit, or point --repo at your repo): {}",
            repo.display(),
            String::from_utf8_lossy(&inside.stderr).trim()
        );
    }
}

/// Paths under `repo` with uncommitted changes — modified, staged, or
/// untracked-but-not-ignored — from `git status --porcelain`, relative to the repo
/// root. Empty ⇒ the working tree is clean. Returns empty (not an error) if git
/// can't report, so a non-repo never blocks here; `head` already guards that case.
pub async fn dirty_paths(repo: &Path) -> Result<Vec<String>> {
    let out = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(repo)
        .output()
        .await
        .context("running git status --porcelain")?;
    if !out.status.success() {
        return Ok(Vec::new());
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    // Porcelain v1: two status chars + a space + the path.
    Ok(stdout
        .lines()
        .filter_map(|line| {
            let path = line.get(3..)?.trim();
            (!path.is_empty()).then(|| path.to_string())
        })
        .collect())
}

/// Commits in `before..after` (oldest first). When `before` is `None` (unborn HEAD
/// at phase start), lists the ancestry of `after` (first commit(s) of the repo).
pub async fn commits_in_range(
    repo: &Path,
    before: Option<&str>,
    after: &str,
) -> Result<Vec<CommitInfo>> {
    let range = match before {
        Some(b) if b != after => format!("{b}..{after}"),
        Some(_) => after.to_string(),
        None => after.to_string(),
    };
    let out = Command::new("git")
        .args(["log", "--reverse", "--format=%H\t%s", &range])
        .current_dir(repo)
        .output()
        .await
        .context("running git log")?;
    if !out.status.success() {
        anyhow::bail!(
            "git log failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    Ok(stdout
        .lines()
        .filter_map(|line| {
            let (sha, subject) = line.split_once('\t')?;
            if sha.is_empty() {
                return None;
            }
            Some(CommitInfo {
                sha: sha.to_string(),
                subject: subject.to_string(),
            })
        })
        .collect())
}

/// Files changed between `from` and `to`. Soft-truncated at [`MAX_FILES`].
pub async fn changed_files(
    repo: &Path,
    from: Option<&str>,
    to: &str,
) -> Result<(Vec<FileChange>, bool)> {
    match from {
        Some(f) if f != to => {
            let out = Command::new("git")
                .args(["diff", "--name-status", "-z", f, to])
                .current_dir(repo)
                .output()
                .await
                .context("running git diff --name-status")?;
            if !out.status.success() {
                anyhow::bail!(
                    "git diff failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                );
            }
            let (mut files, truncated) = parse_name_status_z(&out.stdout);
            enrich_numstat(repo, Some(f), to, &mut files).await;
            Ok((files, truncated))
        }
        _ => changed_files_show(repo, to).await,
    }
}

async fn changed_files_show(repo: &Path, sha: &str) -> Result<(Vec<FileChange>, bool)> {
    let out = Command::new("git")
        .args(["show", "--name-status", "--format=", "-z", sha])
        .current_dir(repo)
        .output()
        .await
        .context("running git show --name-status")?;
    if !out.status.success() {
        anyhow::bail!(
            "git show failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let (mut files, truncated) = parse_name_status_z(&out.stdout);
    enrich_numstat_show(repo, sha, &mut files).await;
    Ok((files, truncated))
}

fn parse_name_status_z(stdout: &[u8]) -> (Vec<FileChange>, bool) {
    let raw = String::from_utf8_lossy(stdout);
    let parts: Vec<&str> = raw.split('\0').filter(|s| !s.is_empty()).collect();
    let mut files = Vec::new();
    let mut i = 0;
    while i < parts.len() {
        let status = parts[i];
        if status.starts_with('R') || status.starts_with('C') {
            if i + 2 >= parts.len() {
                break;
            }
            files.push(FileChange {
                path: parts[i + 2].to_string(),
                status: status.chars().next().unwrap_or('R').to_string(),
                additions: None,
                deletions: None,
            });
            i += 3;
        } else {
            if i + 1 >= parts.len() {
                break;
            }
            files.push(FileChange {
                path: parts[i + 1].to_string(),
                status: status.chars().next().unwrap_or('M').to_string(),
                additions: None,
                deletions: None,
            });
            i += 2;
        }
        if files.len() >= MAX_FILES {
            return (files, i < parts.len());
        }
    }
    (files, false)
}

async fn enrich_numstat(repo: &Path, from: Option<&str>, to: &str, files: &mut [FileChange]) {
    let Some(f) = from else {
        return;
    };
    let out = Command::new("git")
        .args(["diff", "--numstat", f, to])
        .current_dir(repo)
        .output()
        .await;
    let Ok(out) = out else {
        return;
    };
    if !out.status.success() {
        return;
    }
    apply_numstat(&String::from_utf8_lossy(&out.stdout), files);
}

async fn enrich_numstat_show(repo: &Path, sha: &str, files: &mut [FileChange]) {
    let out = Command::new("git")
        .args(["show", "--numstat", "--format=", sha])
        .current_dir(repo)
        .output()
        .await;
    let Ok(out) = out else {
        return;
    };
    if !out.status.success() {
        return;
    }
    apply_numstat(&String::from_utf8_lossy(&out.stdout), files);
}

fn apply_numstat(stdout: &str, files: &mut [FileChange]) {
    for line in stdout.lines() {
        let mut parts = line.split('\t');
        let (Some(add), Some(del), Some(path)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let additions = add.parse::<u32>().ok();
        let deletions = del.parse::<u32>().ok();
        if let Some(f) = files.iter_mut().find(|f| f.path == path) {
            f.additions = additions;
            f.deletions = deletions;
        }
    }
}

/// Unified diff for `path` between `from` and `to`, soft-truncated.
/// Returns `(text, truncated, binary)`.
pub async fn file_patch(
    repo: &Path,
    from: Option<&str>,
    to: &str,
    path: &str,
) -> Result<(String, bool, bool)> {
    let out = match from {
        Some(f) if f != to => Command::new("git")
            .args(["diff", "--unified=3", f, to, "--", path])
            .current_dir(repo)
            .output()
            .await
            .context("running git diff for patch")?,
        _ => Command::new("git")
            .args(["show", "--format=", "--unified=3", to, "--", path])
            .current_dir(repo)
            .output()
            .await
            .context("running git show for patch")?,
    };
    if !out.status.success() {
        anyhow::bail!(
            "git patch failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    if raw.contains("Binary files ") || raw.contains("GIT binary patch") {
        return Ok((format!("(binary file: {path})\n"), false, true));
    }
    Ok(truncate_patch(&raw))
}

/// Which tree to fingerprint for Build-gate reuse (ADR-0035).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductTreeSource {
    /// HEAD + dirty/untracked worktree — what Build sensors ran against.
    Worktree,
    /// Committed tree at `HEAD` only — post-Seal product snapshot.
    Head,
}

/// Fingerprint of the **product** tree: everything under `repo` except the volatile
/// working folder (`exclude_rel`, typically `.koi/run`). Equal fingerprints mean
/// Seal did not change product content relative to the Build-sensed tree.
///
/// Uses a temporary index (`GIT_INDEX_FILE`) so the real index stays untouched.
/// Returns `None` when HEAD is unborn and `source` is [`ProductTreeSource::Head`],
/// or when git cannot write a tree.
pub async fn product_tree_fingerprint(
    repo: &Path,
    exclude_rel: &str,
    source: ProductTreeSource,
) -> Result<Option<String>> {
    let head_sha = head(repo).await?;
    if matches!(source, ProductTreeSource::Head) && head_sha.is_none() {
        return Ok(None);
    }

    let tmp = {
        let git_dir = repo.join(".git");
        if git_dir.is_dir() {
            tempfile::NamedTempFile::new_in(&git_dir)
                .context("creating temporary git index under .git")?
        } else {
            tempfile::NamedTempFile::new().context("creating temporary git index")?
        }
    };
    let index_path = tmp.path().to_path_buf();
    // NamedTempFile deletes on drop; keep the path string for GIT_INDEX_FILE.
    let index_env = index_path.to_string_lossy().to_string();

    let exclude = exclude_rel.trim_end_matches('/');

    match source {
        ProductTreeSource::Head => {
            let sha = head_sha.expect("checked above");
            run_git_indexed(repo, &index_env, &["read-tree", &sha]).await?;
        }
        ProductTreeSource::Worktree => {
            if let Some(sha) = head_sha.as_deref() {
                run_git_indexed(repo, &index_env, &["read-tree", sha]).await?;
            } else {
                run_git_indexed(repo, &index_env, &["read-tree", "--empty"]).await?;
            }
            // Stage the full worktree, then drop the working folder from the index.
            run_git_indexed(repo, &index_env, &["add", "-A"]).await?;
        }
    }

    // Execution metadata and publication bookkeeping are not product changes.
    let project_home = exclude.strip_suffix("/run").unwrap_or(exclude);
    let _ = run_git_indexed(
        repo,
        &index_env,
        &[
            "rm",
            "-r",
            "--cached",
            "-q",
            "--ignore-unmatch",
            exclude,
            &format!("{project_home}/board.json"),
            &format!("{project_home}/.board.lock"),
            &format!("{project_home}/visibility"),
        ],
    )
    .await;

    let out = Command::new("git")
        .args(["write-tree"])
        .current_dir(repo)
        .env("GIT_INDEX_FILE", &index_env)
        .output()
        .await
        .context("running git write-tree for product fingerprint")?;
    if !out.status.success() {
        return Ok(None);
    }
    let oid = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if oid.is_empty() {
        Ok(None)
    } else {
        Ok(Some(oid))
    }
}

async fn run_git_indexed(repo: &Path, index_env: &str, args: &[&str]) -> Result<()> {
    let out = Command::new("git")
        .args(args)
        .current_dir(repo)
        .env("GIT_INDEX_FILE", index_env)
        .output()
        .await
        .with_context(|| format!("running git {}", args.join(" ")))?;
    if !out.status.success() {
        anyhow::bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}

/// Soft-truncate a patch string to [`MAX_PATCH_BYTES`] / [`MAX_PATCH_LINES`].
pub fn truncate_patch(raw: &str) -> (String, bool, bool) {
    let mut truncated = false;
    let mut s = if raw.len() > MAX_PATCH_BYTES {
        truncated = true;
        let mut cut = raw[..MAX_PATCH_BYTES].to_string();
        if let Some(i) = cut.rfind('\n') {
            cut.truncate(i + 1);
        }
        cut
    } else {
        raw.to_string()
    };
    if s.lines().count() > MAX_PATCH_LINES {
        s = s
            .lines()
            .take(MAX_PATCH_LINES)
            .collect::<Vec<_>>()
            .join("\n");
        s.push('\n');
        truncated = true;
    }
    if truncated {
        s.push_str("… (truncated)\n");
    }
    (s, truncated, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    async fn git(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .await
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn ident<'a>() -> [&'a str; 4] {
        ["-c", "user.email=t@example.com", "-c", "user.name=t"]
    }

    #[tokio::test]
    async fn head_is_none_until_first_commit() {
        let dir = tempdir().unwrap();
        let dir = dir.path();

        git(dir, &["init", "-q"]).await;
        assert_eq!(head(dir).await.unwrap(), None, "unborn HEAD should be None");

        git(
            dir,
            &[
                &ident()[..],
                &["commit", "--allow-empty", "-q", "-m", "init"],
            ]
            .concat(),
        )
        .await;
        assert!(
            head(dir).await.unwrap().is_some_and(|s| s.len() >= 7),
            "after a commit HEAD should resolve to a sha"
        );
    }

    #[tokio::test]
    async fn dirty_paths_sees_untracked_then_clean_after_commit() {
        let dir = tempdir().unwrap();
        let dir = dir.path();

        git(dir, &["init", "-q"]).await;
        git(
            dir,
            &[
                &ident()[..],
                &["commit", "--allow-empty", "-q", "-m", "init"],
            ]
            .concat(),
        )
        .await;
        assert!(dirty_paths(dir).await.unwrap().is_empty());

        std::fs::write(dir.join("greeting.txt"), "hello, world\n").unwrap();
        let dirty = dirty_paths(dir).await.unwrap();
        assert!(dirty.iter().any(|p| p == "greeting.txt"), "got {dirty:?}");

        git(dir, &["add", "-A"]).await;
        git(
            dir,
            &[&ident()[..], &["commit", "-q", "-m", "add"]].concat(),
        )
        .await;
        assert!(dirty_paths(dir).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn commits_in_range_lists_proving_commits() {
        let dir = tempdir().unwrap();
        let dir = dir.path();
        git(dir, &["init", "-q"]).await;
        git(
            dir,
            &[&ident()[..], &["commit", "--allow-empty", "-q", "-m", "a"]].concat(),
        )
        .await;
        let before = head(dir).await.unwrap().unwrap();
        git(
            dir,
            &[&ident()[..], &["commit", "--allow-empty", "-q", "-m", "b"]].concat(),
        )
        .await;
        git(
            dir,
            &[&ident()[..], &["commit", "--allow-empty", "-q", "-m", "c"]].concat(),
        )
        .await;
        let after = head(dir).await.unwrap().unwrap();

        let commits = commits_in_range(dir, Some(&before), &after).await.unwrap();
        assert_eq!(commits.len(), 2);
        assert_eq!(commits[0].subject, "b");
        assert_eq!(commits[1].subject, "c");
    }

    #[tokio::test]
    async fn commits_in_range_from_unborn() {
        let dir = tempdir().unwrap();
        let dir = dir.path();
        git(dir, &["init", "-q"]).await;
        git(
            dir,
            &[
                &ident()[..],
                &["commit", "--allow-empty", "-q", "-m", "first"],
            ]
            .concat(),
        )
        .await;
        let after = head(dir).await.unwrap().unwrap();
        let commits = commits_in_range(dir, None, &after).await.unwrap();
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].subject, "first");
    }

    #[tokio::test]
    async fn changed_files_and_patch_for_commit() {
        let dir = tempdir().unwrap();
        let dir = dir.path();
        git(dir, &["init", "-q"]).await;
        git(
            dir,
            &[
                &ident()[..],
                &["commit", "--allow-empty", "-q", "-m", "init"],
            ]
            .concat(),
        )
        .await;
        let before = head(dir).await.unwrap().unwrap();
        std::fs::write(dir.join("hello.rs"), "fn main() {}\n").unwrap();
        git(dir, &["add", "-A"]).await;
        git(
            dir,
            &[&ident()[..], &["commit", "-q", "-m", "add hello"]].concat(),
        )
        .await;
        let after = head(dir).await.unwrap().unwrap();

        let (files, truncated) = changed_files(dir, Some(&before), &after).await.unwrap();
        assert!(!truncated);
        assert!(files.iter().any(|f| f.path == "hello.rs"));

        let (patch, _, binary) = file_patch(dir, Some(&before), &after, "hello.rs")
            .await
            .unwrap();
        assert!(!binary);
        assert!(patch.contains("fn main"), "patch={patch}");
    }

    #[tokio::test]
    async fn product_fingerprint_ignores_working_folder_only_edits() {
        let dir = tempdir().unwrap();
        let dir = dir.path();
        git(dir, &["init", "-q"]).await;
        git(
            dir,
            &[
                &ident()[..],
                &["commit", "--allow-empty", "-q", "-m", "init"],
            ]
            .concat(),
        )
        .await;
        std::fs::create_dir_all(dir.join(".koi/run")).unwrap();
        std::fs::write(dir.join("src.rs"), "fn a() {}\n").unwrap();
        std::fs::write(dir.join(".koi/run/BACKLOG.md"), "### [todo] P0\n").unwrap();

        let before = product_tree_fingerprint(dir, ".koi/run", ProductTreeSource::Worktree)
            .await
            .unwrap()
            .expect("worktree fingerprint");

        // Seal-like: commit product + backlog.
        git(dir, &["add", "-A"]).await;
        git(
            dir,
            &[&ident()[..], &["commit", "-q", "-m", "seal"]].concat(),
        )
        .await;
        let after_seal = product_tree_fingerprint(dir, ".koi/run", ProductTreeSource::Head)
            .await
            .unwrap()
            .expect("head fingerprint");
        assert_eq!(
            before, after_seal,
            "product tree unchanged by committing it"
        );

        // Only working-folder edit after that.
        std::fs::write(dir.join(".koi/run/BACKLOG.md"), "### [done] P0\n").unwrap();
        git(dir, &["add", "-A"]).await;
        git(
            dir,
            &[&ident()[..], &["commit", "-q", "-m", "backlog"]].concat(),
        )
        .await;
        let after_wf = product_tree_fingerprint(dir, ".koi/run", ProductTreeSource::Head)
            .await
            .unwrap()
            .expect("head fingerprint");
        assert_eq!(
            before, after_wf,
            "backlog-only commit must not change product fp"
        );

        // Product edit breaks equality.
        std::fs::write(dir.join("src.rs"), "fn b() {}\n").unwrap();
        git(dir, &["add", "-A"]).await;
        git(
            dir,
            &[&ident()[..], &["commit", "-q", "-m", "product"]].concat(),
        )
        .await;
        let after_prod = product_tree_fingerprint(dir, ".koi/run", ProductTreeSource::Head)
            .await
            .unwrap()
            .expect("head fingerprint");
        assert_ne!(before, after_prod);
    }

    #[test]
    fn truncate_patch_respects_line_cap() {
        let raw = (0..MAX_PATCH_LINES + 50)
            .map(|i| format!("+line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let (out, truncated, binary) = truncate_patch(&raw);
        assert!(!binary);
        assert!(truncated);
        assert!(out.contains("truncated"));
        assert!(out.lines().count() <= MAX_PATCH_LINES + 2);
    }
}
