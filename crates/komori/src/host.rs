//! Host verify and publish after a turn: ff-push, remote OID, then thread reply.

use crate::checkout::{current_branch, dirty_paths, origin_remote, Halted, Remote};
use crate::inbox::ThreadState;
use crate::persist::ThreadRecord;
use anyhow::{anyhow, Context, Result};
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const HEAD_QUERY: &str = "query($owner:String!,$name:String!,$number:Int!){repository(owner:$owner,name:$name){pullRequest(number:$number){headRefOid}}}";
const REPLY_MUTATION: &str = "mutation($pullRequestReviewThreadId:ID!,$body:String!){addPullRequestReviewThreadReply(input:{pullRequestReviewThreadId:$pullRequestReviewThreadId,body:$body}){comment{id}}}";

/// Invoked as `{program} api [--hostname <host>] graphql --input -`. Tests inject a script.
#[derive(Debug, Clone)]
pub struct Gh {
    pub program: PathBuf,
}

/// Branch, PR, thread, and `gh` program for a publish.
#[derive(Debug, Clone, Copy)]
pub struct PublishSpec<'a> {
    pub branch: &'a str,
    pub remote: &'a Remote,
    pub pr: u32,
    pub thread_id: &'a str,
    pub gh: &'a Gh,
}

/// Result of [`verify`]: ready to publish, or parked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verify {
    Ready { produced_commit: String },
    Park { reason: String },
}

/// Successful publish: remote OID contained our commit and a reply was posted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Published {
    pub reply_id: String,
    pub remote_oid: String,
}

/// [`verify_then_publish`] when we did not halt. Halted is an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Proceed {
    Replied {
        produced_commit: String,
        reply_id: String,
    },
    Parked {
        reason: String,
    },
}

fn halted(reason: impl Into<String>) -> anyhow::Error {
    anyhow!(Halted {
        reason: reason.into(),
    })
}

fn git_output(cwd: &Path, args: &[&str]) -> Result<Output> {
    Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .with_context(|| format!("running git {}", args.join(" ")))
}

fn git_stdout(cwd: &Path, args: &[&str]) -> Result<String> {
    let out = git_output(cwd, args)?;
    if !out.status.success() {
        return Err(halted(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn head(work: &Path) -> Result<String> {
    git_stdout(work, &["rev-parse", "HEAD"])
}

fn is_ancestor(work: &Path, maybe_ancestor: &str, oid: &str) -> Result<bool> {
    let out = git_output(work, &["merge-base", "--is-ancestor", maybe_ancestor, oid])?;
    match out.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => Err(halted(format!(
            "git merge-base --is-ancestor failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))),
    }
}

fn push_command_args(branch: &str) -> Vec<String> {
    vec![
        "push".to_string(),
        "origin".to_string(),
        format!("HEAD:refs/heads/{branch}"),
    ]
}

/// `gh api` argv. `--hostname` is an `api` flag, not a root `gh` flag.
pub(crate) fn gh_api_args(host: &str) -> Vec<String> {
    let mut args = vec!["api".to_string()];
    if host != "github.com" {
        args.push("--hostname".to_string());
        args.push(host.to_string());
    }
    args.push("graphql".to_string());
    args.push("--input".to_string());
    args.push("-".to_string());
    args
}

/// Clean tree, HEAD moved vs `baseline_oid`, optional check argv. Order is fixed.
pub fn verify(work: &Path, baseline_oid: &str, check: Option<&[String]>) -> Result<Verify> {
    if !dirty_paths(work)?.is_empty() {
        return Err(halted("dirty tree we did not make"));
    }
    if current_branch(work)?.is_none() {
        return Err(halted("detached HEAD"));
    }

    let produced = head(work)?;
    if produced == baseline_oid {
        return Ok(Verify::Park {
            reason: "no commit".into(),
        });
    }
    if !is_ancestor(work, baseline_oid, &produced)? {
        return Err(halted("baseline is not an ancestor of HEAD"));
    }

    if let Some(argv) = check {
        if let Some((program, args)) = argv.split_first() {
            let out = Command::new(program)
                .args(args)
                .current_dir(work)
                .output()
                .map_err(|e| halted(format!("check failed to start: {e}")))?;
            if !out.status.success() {
                return Ok(Verify::Park {
                    reason: "red check".into(),
                });
            }
        }
    }

    Ok(Verify::Ready {
        produced_commit: produced,
    })
}

fn ff_push(work: &Path, branch: &str) -> Result<()> {
    origin_remote(work)?;
    let args = push_command_args(branch);
    let out = Command::new("git")
        .args(&args)
        .current_dir(work)
        .output()
        .with_context(|| format!("running git {}", args.join(" ")))?;
    if !out.status.success() {
        return Err(halted(format!(
            "push failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(())
}

pub(crate) fn gh_graphql(gh: &Gh, host: &str, query: &str, variables: Value) -> Result<Value> {
    let payload = serde_json::to_string(&json!({
        "query": query,
        "variables": variables,
    }))
    .map_err(|e| halted(format!("gh JSON: {e}")))?;

    let mut cmd = Command::new(&gh.program);
    cmd.args(gh_api_args(host))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|e| halted(format!("gh failed: {e}")))?;
    let write_result = if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(payload.as_bytes())
            .map_err(|e| halted(format!("gh failed: {e}")))
    } else {
        Err(halted("gh stdin"))
    };
    let out = child
        .wait_with_output()
        .map_err(|e| halted(format!("gh failed: {e}")))?;
    write_result?;
    if !out.status.success() {
        return Err(halted(format!(
            "gh failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str(&stdout).map_err(|e| halted(format!("gh JSON: {e}")))
}

fn pull_request_head_oid(spec: &PublishSpec<'_>) -> Result<String> {
    let value = gh_graphql(
        spec.gh,
        &spec.remote.host,
        HEAD_QUERY,
        json!({
            "owner": spec.remote.owner,
            "name": spec.remote.repo,
            "number": spec.pr,
        }),
    )?;
    let oid = value
        .pointer("/data/repository/pullRequest/headRefOid")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| halted("missing pull request head OID"))?;
    Ok(oid.to_string())
}

fn post_reply(spec: &PublishSpec<'_>, body: &str) -> Result<String> {
    let value = gh_graphql(
        spec.gh,
        &spec.remote.host,
        REPLY_MUTATION,
        json!({
            "pullRequestReviewThreadId": spec.thread_id,
            "body": body,
        }),
    )?;
    let id = value
        .pointer("/data/addPullRequestReviewThreadReply/comment/id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| halted("missing reply id"))?;
    Ok(id.to_string())
}

/// ff-push, confirm remote OID contains `produced_commit`, then post the reply body.
pub fn publish(
    work: &Path,
    produced_commit: &str,
    body: &str,
    spec: &PublishSpec<'_>,
) -> Result<Published> {
    if body.trim().is_empty() {
        return Err(halted("empty reply body"));
    }
    ff_push(work, spec.branch)?;
    let remote_oid = pull_request_head_oid(spec)?;
    if !is_ancestor(work, produced_commit, &remote_oid)? {
        return Err(halted("remote OID does not contain produced commit"));
    }
    let reply_id = post_reply(spec, body)?;
    Ok(Published {
        reply_id,
        remote_oid,
    })
}

/// Run [`verify`] then [`publish`] and write Replied / Parked / Halted onto `record`.
/// Does not increment `attempt`.
pub fn verify_then_publish(
    work: &Path,
    record: &mut ThreadRecord,
    check: Option<&[String]>,
    body: &str,
    spec: &PublishSpec<'_>,
) -> Result<Proceed> {
    let Some(baseline) = record.baseline_oid.clone() else {
        record.state = ThreadState::Halted;
        return Err(halted("missing baseline_oid"));
    };

    match verify(work, &baseline, check) {
        Ok(Verify::Park { reason }) => {
            record.state = ThreadState::Parked;
            Ok(Proceed::Parked { reason })
        }
        Ok(Verify::Ready { produced_commit }) => {
            match publish(work, &produced_commit, body, spec) {
                Ok(published) => {
                    record.state = ThreadState::Replied;
                    record.produced_commit = Some(produced_commit.clone());
                    record.reply_id = Some(published.reply_id.clone());
                    Ok(Proceed::Replied {
                        produced_commit,
                        reply_id: published.reply_id,
                    })
                }
                Err(err) => {
                    record.state = ThreadState::Halted;
                    Err(err)
                }
            }
        }
        Err(err) => {
            record.state = ThreadState::Halted;
            Err(err)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checkout::Remote;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::process::Command;

    const BRANCH: &str = "feat/pr";
    const PR: u32 = 51;
    const THREAD: &str = "PRRT_t1";
    const BODY: &str = "replied from the host";
    const REPLY_ID: &str = "PRRC_reply1";
    const ATTEMPT: u32 = 3;

    fn git(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .args([
                "-c",
                "user.email=t@example.com",
                "-c",
                "user.name=t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn git_init(dir: &Path) {
        let init_branch = format!("init.defaultBranch={BRANCH}");
        let out = Command::new("git")
            .args(["-c", &init_branch, "init"])
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git init: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn sha(dir: &Path) -> String {
        head(dir).unwrap()
    }

    fn chmod_exec(path: &Path) {
        let mut perms = fs::metadata(path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms).unwrap();
    }

    fn write_gh_mock(dir: &Path, log: &Path, head_json: &Path, reply_json: &Path) -> PathBuf {
        let path = dir.join("mock-gh");
        let script = format!(
            r#"#!/bin/sh
log='{log}'
head_json='{head}'
reply_json='{reply}'
if [ "$1" = "--hostname" ]; then
  echo 'gh: unknown flag --hostname (pass after api)' >&2
  exit 1
fi
input=$(cat)
printf '%s\n' "$*" >> "$log"
printf '%s\n' "$input" >> "$log"
case "$input $* " in
  *addPullRequestReviewThreadReply*)
    cat "$reply_json"
    ;;
  *headRefOid*)
    cat "$head_json"
    ;;
  *)
    echo '{{"errors":[{{"message":"unexpected gh mock query"}}]}}' >&2
    exit 1
    ;;
esac
"#,
            log = log.display(),
            head = head_json.display(),
            reply = reply_json.display(),
        );
        fs::write(&path, script).unwrap();
        chmod_exec(&path);
        path
    }

    struct Fixture {
        work: tempfile::TempDir,
        origin: tempfile::TempDir,
        gh_home: tempfile::TempDir,
        remote: Remote,
        baseline: String,
    }

    impl Fixture {
        fn new() -> Self {
            let work = tempfile::tempdir().unwrap();
            git_init(work.path());
            git(work.path(), &["commit", "--allow-empty", "-m", "init"]);

            let origin = tempfile::tempdir().unwrap();
            let init_branch = format!("init.defaultBranch={BRANCH}");
            let bare = Command::new("git")
                .args(["-c", &init_branch, "init", "--bare"])
                .current_dir(origin.path())
                .output()
                .unwrap();
            assert!(
                bare.status.success(),
                "git init --bare: {}",
                String::from_utf8_lossy(&bare.stderr)
            );

            let origin_url = origin.path().to_str().unwrap();
            git(work.path(), &["remote", "add", "origin", origin_url]);
            let refspec = format!("HEAD:refs/heads/{BRANCH}");
            git(work.path(), &["push", "origin", &refspec]);

            let gh_home = tempfile::tempdir().unwrap();
            let log = gh_home.path().join("gh.log");
            let head_json = gh_home.path().join("head.json");
            let reply_json = gh_home.path().join("reply.json");
            fs::write(&log, "").unwrap();
            fs::write(&head_json, "{}").unwrap();
            fs::write(
                &reply_json,
                format!(
                    r#"{{"data":{{"addPullRequestReviewThreadReply":{{"comment":{{"id":"{REPLY_ID}"}}}}}}}}"#
                ),
            )
            .unwrap();
            write_gh_mock(gh_home.path(), &log, &head_json, &reply_json);

            Self {
                baseline: sha(work.path()),
                work,
                origin,
                gh_home,
                remote: Remote {
                    host: "github.com".into(),
                    owner: "getkoi".into(),
                    repo: "koi".into(),
                },
            }
        }

        fn gh(&self) -> Gh {
            Gh {
                program: self.gh_home.path().join("mock-gh"),
            }
        }

        fn spec<'a>(&'a self, gh: &'a Gh) -> PublishSpec<'a> {
            PublishSpec {
                branch: BRANCH,
                remote: &self.remote,
                pr: PR,
                thread_id: THREAD,
                gh,
            }
        }

        fn set_head_oid(&self, oid: &str) {
            let json = format!(
                r#"{{"data":{{"repository":{{"pullRequest":{{"headRefOid":"{oid}"}}}}}}}}"#
            );
            fs::write(self.gh_home.path().join("head.json"), json).unwrap();
        }

        fn gh_log(&self) -> String {
            fs::read_to_string(self.gh_home.path().join("gh.log")).unwrap()
        }

        fn origin_sha(&self) -> String {
            let out = Command::new("git")
                .args(["rev-parse", &format!("refs/heads/{BRANCH}")])
                .current_dir(self.origin.path())
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "origin rev-parse: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        }

        fn record(&self) -> ThreadRecord {
            ThreadRecord {
                state: ThreadState::Working,
                seen_comment_id: "PRRC_a".into(),
                seen_updated_at: "2026-08-01T00:00:00Z".into(),
                baseline_oid: Some(self.baseline.clone()),
                attempt: ATTEMPT,
                produced_commit: None,
                reply_id: None,
            }
        }
    }

    fn assert_halted(err: anyhow::Error) -> Halted {
        match err.downcast::<Halted>() {
            Ok(h) => h,
            Err(other) => panic!("expected Halted, got {other}"),
        }
    }

    fn assert_no_reply_mutation(log: &str) {
        assert!(
            !log.contains("addPullRequestReviewThreadReply"),
            "reply mutation invoked: {log}"
        );
        assert!(!log.contains("resolveReviewThread"), "{log}");
        assert!(!log.contains("resolve"), "{log}");
    }

    fn diverge_origin(origin: &Path) {
        let tmp = tempfile::tempdir().unwrap();
        let clone = tmp.path().join("clone");
        let origin_url = origin.to_str().unwrap();
        let clone_path = clone.to_str().unwrap();
        let out = Command::new("git")
            .args(["clone", "-b", BRANCH, origin_url, clone_path])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git clone: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        git(&clone, &["commit", "--allow-empty", "-m", "diverge"]);
        let refspec = format!("HEAD:refs/heads/{BRANCH}");
        git(&clone, &["push", "origin", &refspec]);
    }

    #[test]
    fn push_args_are_ff_only() {
        let args = push_command_args(BRANCH);
        assert_eq!(args, ["push", "origin", "HEAD:refs/heads/feat/pr"]);
        for a in &args {
            assert_ne!(a.as_str(), "--force");
            assert_ne!(a.as_str(), "-f");
            assert_ne!(a.as_str(), "--force-with-lease");
        }
    }

    #[test]
    fn gh_hostname_is_an_api_flag() {
        assert_eq!(
            gh_api_args("github.com"),
            ["api", "graphql", "--input", "-"]
        );
        assert_eq!(
            gh_api_args("ghe.example.com"),
            [
                "api",
                "--hostname",
                "ghe.example.com",
                "graphql",
                "--input",
                "-"
            ]
        );
    }

    #[test]
    fn source_posts_reply_and_never_force_or_thread_close() {
        let src = include_str!("host.rs");
        let code = src.split("#[cfg(test)]").next().unwrap();
        assert!(code.contains("addPullRequestReviewThreadReply"));
        assert!(code.contains("--input"));
        assert!(code.contains("gh_api_args"));
        assert!(!code.contains("resolveReviewThread"));
        assert!(!code.contains("resolve"));
        assert!(!code.contains("--force"));
        assert!(!code.contains("--force-with-lease"));
        assert!(!code.contains("\"-f\""));
        assert!(!code.contains("\"-F\""));
    }

    #[test]
    fn happy_path_replies_after_ff_push_and_remote_oid() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        let produced = sha(fx.work.path());
        fx.set_head_oid(&produced);

        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        let check = ["true".to_string()];
        let got = verify_then_publish(fx.work.path(), &mut rec, Some(&check), BODY, &spec).unwrap();

        assert_eq!(
            got,
            Proceed::Replied {
                produced_commit: produced.clone(),
                reply_id: REPLY_ID.into(),
            }
        );
        assert_eq!(rec.state, ThreadState::Replied);
        assert_eq!(rec.produced_commit.as_deref(), Some(produced.as_str()));
        assert_eq!(rec.reply_id.as_deref(), Some(REPLY_ID));
        assert_eq!(rec.baseline_oid.as_deref(), Some(fx.baseline.as_str()));
        assert_eq!(rec.attempt, ATTEMPT);
        assert_eq!(rec.seen_comment_id, "PRRC_a");
        assert_eq!(fx.origin_sha(), produced);

        let log = fx.gh_log();
        assert!(log.contains("addPullRequestReviewThreadReply"), "{log}");
        assert!(log.contains("--input"), "{log}");
        assert!(log.contains(BODY), "{log}");
        assert!(!log.contains("resolveReviewThread"), "{log}");
        assert!(!log.contains("--hostname"), "{log}");
        assert!(!log.contains("--force"), "{log}");
        assert!(!log.contains("--force-with-lease"), "{log}");
    }

    #[test]
    fn mention_body_is_posted_as_written() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        let produced = sha(fx.work.path());
        fx.set_head_oid(&produced);

        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        let body = "@octocat please look";
        verify_then_publish(fx.work.path(), &mut rec, None, body, &spec).unwrap();
        assert_eq!(rec.state, ThreadState::Replied);
        let log = fx.gh_log();
        assert!(log.contains("--input"), "{log}");
        assert!(log.contains(body), "{log}");
        assert!(!log.contains(&format!("body={body}")), "{log}");
    }

    #[test]
    fn dirty_tree_is_halted_without_push_or_reply() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        fs::write(fx.work.path().join("dirt.txt"), "x\n").unwrap();

        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        let err = verify_then_publish(fx.work.path(), &mut rec, None, BODY, &spec).unwrap_err();
        let halted = assert_halted(err);
        assert!(
            halted.reason.contains("dirty tree we did not make"),
            "{}",
            halted.reason
        );
        assert_eq!(rec.state, ThreadState::Halted);
        assert_eq!(rec.produced_commit, None);
        assert_eq!(rec.reply_id, None);
        assert_eq!(rec.attempt, ATTEMPT);
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert_no_reply_mutation(&fx.gh_log());
        assert!(!fx.gh_log().contains("headRefOid"));
    }

    #[test]
    fn head_equals_baseline_is_parked_without_push() {
        let fx = Fixture::new();
        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        let got = verify_then_publish(fx.work.path(), &mut rec, None, BODY, &spec).unwrap();
        assert!(matches!(got, Proceed::Parked { .. }));
        assert_eq!(rec.state, ThreadState::Parked);
        assert_eq!(rec.attempt, ATTEMPT);
        assert_eq!(rec.produced_commit, None);
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert_no_reply_mutation(&fx.gh_log());
    }

    #[test]
    fn red_check_is_parked_without_push() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        let check = ["false".to_string()];
        let got = verify_then_publish(fx.work.path(), &mut rec, Some(&check), BODY, &spec).unwrap();
        assert_eq!(
            got,
            Proceed::Parked {
                reason: "red check".into(),
            }
        );
        assert_eq!(rec.state, ThreadState::Parked);
        assert_eq!(rec.attempt, ATTEMPT);
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert_no_reply_mutation(&fx.gh_log());
    }

    #[test]
    fn skipped_check_does_not_run_sensors() {
        let dir = tempfile::tempdir().unwrap();
        git_init(dir.path());
        let sensors = dir.path().join(".koi").join("sensors");
        fs::create_dir_all(&sensors).unwrap();
        let script = sensors.join("10-fail.sh");
        fs::write(&script, "#!/bin/sh\nexit 1\n").unwrap();
        chmod_exec(&script);
        git(dir.path(), &["add", "-A"]);
        git(dir.path(), &["commit", "-m", "init"]);
        let baseline = sha(dir.path());
        git(dir.path(), &["commit", "--allow-empty", "-m", "work"]);
        let got = verify(dir.path(), &baseline, None).unwrap();
        assert!(matches!(got, Verify::Ready { .. }));
    }

    #[test]
    fn detached_is_halted() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        git(fx.work.path(), &["checkout", "--detach"]);
        let err = verify(fx.work.path(), &fx.baseline, None).unwrap_err();
        assert_halted(err);
    }

    #[test]
    fn non_ff_push_is_halted_without_reply() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        diverge_origin(fx.origin.path());
        fx.set_head_oid(&sha(fx.work.path()));

        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        let err = verify_then_publish(fx.work.path(), &mut rec, None, BODY, &spec).unwrap_err();
        assert_halted(err);
        assert_eq!(rec.state, ThreadState::Halted);
        assert_eq!(rec.reply_id, None);
        assert_no_reply_mutation(&fx.gh_log());
        assert!(!fx.gh_log().contains("headRefOid"));
        assert_ne!(fx.origin_sha(), sha(fx.work.path()));
    }

    #[test]
    fn remote_oid_without_produced_is_halted_without_reply() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        let produced = sha(fx.work.path());
        fx.set_head_oid(&fx.baseline);

        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        let err = verify_then_publish(fx.work.path(), &mut rec, None, BODY, &spec).unwrap_err();
        let halted = assert_halted(err);
        assert!(
            halted.reason.contains("remote OID does not contain"),
            "{}",
            halted.reason
        );
        assert_eq!(rec.state, ThreadState::Halted);
        assert_eq!(rec.reply_id, None);
        assert_eq!(fx.origin_sha(), produced);
        let log = fx.gh_log();
        assert!(log.contains("headRefOid"), "{log}");
        assert_no_reply_mutation(&log);
    }

    #[test]
    fn empty_body_is_halted_before_push() {
        let fx = Fixture::new();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        fx.set_head_oid(&sha(fx.work.path()));

        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        let err = verify_then_publish(fx.work.path(), &mut rec, None, "  \n", &spec).unwrap_err();
        let halted = assert_halted(err);
        assert!(
            halted.reason.contains("empty reply body"),
            "{}",
            halted.reason
        );
        assert_eq!(rec.state, ThreadState::Halted);
        assert_eq!(fx.origin_sha(), fx.baseline);
        assert_no_reply_mutation(&fx.gh_log());
        assert!(!fx.gh_log().contains("headRefOid"));
    }

    #[test]
    fn ghe_passes_hostname() {
        let mut fx = Fixture::new();
        fx.remote.host = "ghe.example.com".into();
        git(fx.work.path(), &["commit", "--allow-empty", "-m", "work"]);
        let produced = sha(fx.work.path());
        fx.set_head_oid(&produced);

        let mut rec = fx.record();
        let gh = fx.gh();
        let spec = fx.spec(&gh);
        verify_then_publish(fx.work.path(), &mut rec, None, BODY, &spec).unwrap();
        let log = fx.gh_log();
        assert!(
            log.contains("api --hostname ghe.example.com graphql"),
            "{log}"
        );
        assert!(
            !log.contains("--hostname ghe.example.com api"),
            "hostname must follow api, not precede it: {log}"
        );
        assert_eq!(rec.state, ThreadState::Replied);
    }
}
