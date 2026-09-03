//! Git-backed tests for add / new / list / clean / delete / koi-needed / switch JSON.

use anyhow::Result;
use shinju::cache;
use shinju::clean;
use shinju::delete;
use shinju::git::{git, git_dir_ok};
use shinju::home::Home;
use shinju::koi::{self, KoiNeeded};
use shinju::list;
use shinju::status::StatusChip;
use shinju::worktree;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, UNIX_EPOCH};
use tempfile::TempDir;

struct Fixture {
    _tmp: TempDir,
    home: Home,
    source: PathBuf,
}

impl Fixture {
    fn new() -> Result<Self> {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/sj-it");
        fs::create_dir_all(&base)?;
        let tmp = TempDir::new_in(&base)?;
        let home = Home::new(tmp.path().join("shinju"));
        home.ensure()?;
        let source = tmp.path().join("origin");
        fs::create_dir_all(&source)?;
        git_init(&source)?;
        write_commit(&source, "README", "hi", "init", None)?;
        Ok(Self {
            _tmp: tmp,
            home,
            source,
        })
    }

    fn add_demo(&self) -> Result<()> {
        cache::add(&self.home, &self.source.to_string_lossy(), Some("demo"))?;
        Ok(())
    }
}

fn git_init(dir: &Path) -> Result<()> {
    git(["init", "-b", "main"], Some(dir))?;
    git(["config", "user.email", "test@example.com"], Some(dir))?;
    git(["config", "user.name", "test"], Some(dir))?;
    git(["config", "commit.gpgsign", "false"], Some(dir))?;
    git(
        ["config", "receive.denyCurrentBranch", "updateInstead"],
        Some(dir),
    )?;
    Ok(())
}

fn write_commit(
    dir: &Path,
    file: &str,
    contents: &str,
    message: &str,
    date: Option<&str>,
) -> Result<()> {
    fs::write(dir.join(file), contents)?;
    git(["add", file], Some(dir))?;
    let mut cmd = Command::new("git");
    cmd.args(["commit", "-m", message])
        .current_dir(dir)
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com");
    if let Some(d) = date {
        cmd.env("GIT_AUTHOR_DATE", d).env("GIT_COMMITTER_DATE", d);
    }
    let out = cmd.output()?;
    anyhow::ensure!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(())
}

fn worktree_commit(
    wt: &Path,
    file: &str,
    contents: &str,
    message: &str,
    date: Option<&str>,
) -> Result<()> {
    write_commit(wt, file, contents, message, date)
}

fn push_task(wt: &Path, task: &str) -> Result<()> {
    git(["push", "-u", "origin", task], Some(wt))?;
    Ok(())
}

fn merge_on_source(source: &Path, task: &str) -> Result<()> {
    git(
        ["merge", "--no-ff", "-m", &format!("merge {task}"), task],
        Some(source),
    )?;
    Ok(())
}

fn local_branch_exists(cache: &Path, branch: &str) -> bool {
    let r = format!("refs/heads/{branch}");
    git_dir_ok(cache, ["show-ref", "--verify", "--quiet", &r])
}

#[test]
fn add_should_create_bare_cache_from_local_path() {
    let fx = Fixture::new().unwrap();
    fx.add_demo().unwrap();
    let dest = fx.home.cache_dir("demo");
    assert!(dest.is_dir());
    assert!(dest.join("HEAD").exists() || dest.join("refs").exists());
}

#[test]
fn add_should_fail_when_cache_name_already_exists() {
    let fx = Fixture::new().unwrap();
    fx.add_demo().unwrap();
    let err = cache::add(&fx.home, &fx.source.to_string_lossy(), Some("demo")).unwrap_err();
    assert!(err.to_string().contains("already exists"));
}

#[test]
fn create_should_add_worktree_under_trees_repo_task() {
    let fx = Fixture::new().unwrap();
    fx.add_demo().unwrap();
    let dest = worktree::create(&fx.home, "demo", "fix-sensors").unwrap();
    assert_eq!(dest, fx.home.worktree_dir("demo", "fix-sensors"));
    assert!(dest.join("README").exists());
}

#[test]
fn create_should_fail_when_worktree_path_exists() {
    let fx = Fixture::new().unwrap();
    fx.add_demo().unwrap();
    worktree::create(&fx.home, "demo", "fix-sensors").unwrap();
    let err = worktree::create(&fx.home, "demo", "fix-sensors").unwrap_err();
    assert!(err.to_string().contains("already exists"));
}

#[test]
fn add_and_new_should_accept_owner_repo_like_gh() {
    let fx = Fixture::new().unwrap();
    cache::add(&fx.home, &fx.source.to_string_lossy(), Some("getkoi/koi")).unwrap();
    assert!(fx.home.cache_dir("getkoi/koi").is_dir());
    let dest = worktree::create(&fx.home, "getkoi/koi", "prd").unwrap();
    assert_eq!(dest, fx.home.worktree_dir("getkoi/koi", "prd"));
    let dest2 = worktree::create(&fx.home, "koi", "via-basename").unwrap();
    assert_eq!(dest2, fx.home.worktree_dir("getkoi/koi", "via-basename"));
}

#[test]
fn list_json_should_include_cache_and_worktree_fields() {
    let fx = Fixture::new().unwrap();
    fx.add_demo().unwrap();
    worktree::create(&fx.home, "demo", "fix-sensors").unwrap();
    let inv = list::collect(&fx.home, false).unwrap();
    let json = serde_json::to_value(&inv).unwrap();
    assert_eq!(json["caches"][0]["name"], "demo");
    assert_eq!(json["caches"][0]["worktrees"][0]["task"], "fix-sensors");
    assert!(json["caches"][0]["size_bytes"].as_u64().is_some());
    assert!(json["caches"][0]["worktrees"][0]["status"].is_string());
}

#[test]
fn switch_order_should_put_newer_mtime_first() {
    let fx = Fixture::new().unwrap();
    fx.add_demo().unwrap();
    let a = worktree::create(&fx.home, "demo", "older-task").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    let b = worktree::create(&fx.home, "demo", "newer-task").unwrap();
    // Bump mtime on b so order is stable even if create is same-second.
    let t = filetime_now();
    set_mtime(&b, t);
    set_mtime(&a, t.saturating_sub(5));
    let inv = list::collect(&fx.home, false).unwrap();
    let ordered: Vec<&str> = inv
        .worktrees_by_mtime()
        .into_iter()
        .map(|w| w.task.as_str())
        .collect();
    assert_eq!(ordered.first().copied(), Some("newer-task"));
}

fn filetime_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn set_mtime(path: &Path, secs: u64) {
    let f = File::open(path).unwrap();
    f.set_modified(UNIX_EPOCH + Duration::from_secs(secs))
        .unwrap();
}

#[test]
fn clean_should_skip_unmerged_worktree() {
    let fx = Fixture::new().unwrap();
    fx.add_demo().unwrap();
    let wt = worktree::create(&fx.home, "demo", "feature").unwrap();
    worktree_commit(&wt, "a.txt", "x", "wip", Some("2020-01-01T00:00:00")).unwrap();
    let inv = list::collect(&fx.home, true).unwrap();
    let victims = clean::eligible(&inv).unwrap();
    assert!(victims.iter().all(|c| c.task != "feature"));
}

#[test]
fn clean_should_skip_unpushed_worktree() {
    let fx = Fixture::new().unwrap();
    fx.add_demo().unwrap();
    let wt = worktree::create(&fx.home, "demo", "feature").unwrap();
    worktree_commit(&wt, "a.txt", "x", "wip", Some("2020-01-01T00:00:00")).unwrap();
    // Unique commit lives only in the worktree.
    let inv = list::collect(&fx.home, true).unwrap();
    let chip = inv.caches[0]
        .worktrees
        .iter()
        .find(|w| w.task == "feature")
        .unwrap();
    assert_eq!(chip.status, StatusChip::Unpushed);
    let victims = clean::eligible(&inv).unwrap();
    assert!(victims.is_empty());
}

#[test]
fn clean_should_skip_dirty_worktree() {
    let fx = Fixture::new().unwrap();
    fx.add_demo().unwrap();
    let wt = worktree::create(&fx.home, "demo", "feature").unwrap();
    fs::write(wt.join("dirt.txt"), "nope").unwrap();
    let inv = list::collect(&fx.home, true).unwrap();
    let chip = inv.caches[0]
        .worktrees
        .iter()
        .find(|w| w.task == "feature")
        .unwrap();
    assert_eq!(chip.status, StatusChip::Dirty);
    let victims = clean::eligible(&inv).unwrap();
    assert!(victims.is_empty());
}

#[test]
fn clean_should_skip_merged_worktree_newer_than_fourteen_days() {
    let fx = Fixture::new().unwrap();
    fx.add_demo().unwrap();
    let wt = worktree::create(&fx.home, "demo", "feature").unwrap();
    worktree_commit(&wt, "a.txt", "x", "wip", None).unwrap();
    push_task(&wt, "feature").unwrap();
    merge_on_source(&fx.source, "feature").unwrap();
    let inv = list::collect(&fx.home, true).unwrap();
    let chip = inv.caches[0]
        .worktrees
        .iter()
        .find(|w| w.task == "feature")
        .unwrap();
    assert_eq!(chip.status, StatusChip::Merged);
    let victims = clean::eligible(&inv).unwrap();
    assert!(victims.is_empty());
}

#[test]
fn clean_should_select_merged_pushed_clean_stale_worktree() {
    let fx = Fixture::new().unwrap();
    fx.add_demo().unwrap();
    let wt = worktree::create(&fx.home, "demo", "feature").unwrap();
    worktree_commit(&wt, "a.txt", "x", "wip", Some("2020-01-01T00:00:00")).unwrap();
    push_task(&wt, "feature").unwrap();
    merge_on_source(&fx.source, "feature").unwrap();
    let inv = list::collect(&fx.home, true).unwrap();
    let victims = clean::eligible(&inv).unwrap();
    assert_eq!(victims.len(), 1);
    assert_eq!(victims[0].task, "feature");
}

#[test]
fn delete_should_remove_worktree_and_local_branch() {
    let fx = Fixture::new().unwrap();
    fx.add_demo().unwrap();
    let wt = worktree::create(&fx.home, "demo", "feature").unwrap();
    assert!(wt.is_dir());
    assert!(local_branch_exists(&fx.home.cache_dir("demo"), "feature"));
    delete::run(&fx.home, "demo", "feature", true, false).unwrap();
    assert!(!wt.exists());
    assert!(!local_branch_exists(&fx.home.cache_dir("demo"), "feature"));
    assert!(fx.home.cache_dir("demo").is_dir());
}

#[test]
fn delete_should_remove_unmerged_worktree() {
    let fx = Fixture::new().unwrap();
    fx.add_demo().unwrap();
    let wt = worktree::create(&fx.home, "demo", "feature").unwrap();
    worktree_commit(&wt, "a.txt", "x", "wip", None).unwrap();
    delete::run(&fx.home, "demo", "feature", true, false).unwrap();
    assert!(!wt.exists());
    assert!(!local_branch_exists(&fx.home.cache_dir("demo"), "feature"));
}

#[test]
fn delete_should_fail_when_worktree_is_dirty_without_force() {
    let fx = Fixture::new().unwrap();
    fx.add_demo().unwrap();
    let wt = worktree::create(&fx.home, "demo", "feature").unwrap();
    fs::write(wt.join("dirt.txt"), "nope").unwrap();
    let err = delete::run(&fx.home, "demo", "feature", true, false).unwrap_err();
    assert!(err.to_string().contains("dirty"));
    assert!(wt.is_dir());
    assert!(local_branch_exists(&fx.home.cache_dir("demo"), "feature"));
}

#[test]
fn delete_should_remove_dirty_worktree_with_force() {
    let fx = Fixture::new().unwrap();
    fx.add_demo().unwrap();
    let wt = worktree::create(&fx.home, "demo", "feature").unwrap();
    fs::write(wt.join("dirt.txt"), "nope").unwrap();
    delete::run(&fx.home, "demo", "feature", true, true).unwrap();
    assert!(!wt.exists());
    assert!(!local_branch_exists(&fx.home.cache_dir("demo"), "feature"));
}

#[test]
fn hook_stdout_should_define_sj_and_shinju() {
    let out = Command::new(env!("CARGO_BIN_EXE_sj"))
        .arg("hook")
        .output()
        .unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("sj()"));
    assert!(s.contains("shinju()"));
    assert!(s.contains("cd --"));
    assert!(s.contains("SHINJU_HOOK=1"));
    assert!(s.contains("[ -t 1 ]"));
}

#[test]
fn koi_needed_should_be_none_when_run_folder_exists() {
    let fx = Fixture::new().unwrap();
    fx.add_demo().unwrap();
    let wt = worktree::create(&fx.home, "demo", "with-koi").unwrap();
    fs::create_dir_all(wt.join(".koi").join("run")).unwrap();
    assert_eq!(koi::needed(&wt), KoiNeeded::None);
    assert_eq!(
        koi::attach(&fx.home, "demo", "with-koi").unwrap(),
        KoiNeeded::None
    );
}

#[test]
fn koi_needed_should_be_setup_when_koi_missing() {
    let fx = Fixture::new().unwrap();
    fx.add_demo().unwrap();
    let wt = worktree::create(&fx.home, "demo", "bare").unwrap();
    assert_eq!(koi::needed(&wt), KoiNeeded::SetupThenInit);
}
