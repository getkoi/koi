//! Cancellable preparation jobs. No child inherits the wizard's terminal.
use anyhow::{bail, Context, Result};
use std::{path::Path, process::Stdio, time::Duration};
use tokio::{io::AsyncReadExt, sync::mpsc::UnboundedSender};
use tori::{AgentConnector, PermissionMode, ProgressEvent, TurnRequest};
use yokai::{config::RunConfig, ModelTier};

pub(super) type Logs = UnboundedSender<String>;

struct Process {
    child: tokio::process::Child,
    group: Option<u32>,
}
impl Drop for Process {
    fn drop(&mut self) {
        // All local descendants share this job's group, including shell pipelines.
        #[cfg(unix)]
        if let Some(pid) = self.group {
            // Freeze the shell before terminating its group: otherwise cancellation can
            // race a fork and leave the newly-created descendant outside kill's snapshot.
            // SAFETY: these POSIX calls use our child's PID; waitid observes without reaping.
            unsafe {
                if libc::kill(-(pid as i32), libc::SIGSTOP) == 0 {
                    let mut status = std::mem::zeroed::<libc::siginfo_t>();
                    libc::waitid(
                        libc::P_PID,
                        pid,
                        &mut status,
                        libc::WSTOPPED | libc::WEXITED | libc::WNOWAIT,
                    );
                    libc::kill(-(pid as i32), libc::SIGKILL);
                    libc::waitid(libc::P_PID, pid, &mut status, libc::WEXITED | libc::WNOWAIT);
                    // A fork already in the kernel can become visible after the first group
                    // signal. Once the leader has exited it cannot create more children.
                    libc::kill(-(pid as i32), libc::SIGKILL);
                }
            }
        }
        let _ = self.child.start_kill();
    }
}

pub(super) async fn command(
    program: &Path,
    args: &[String],
    repo: &Path,
    timeout: Option<Duration>,
    logs: &Logs,
) -> Result<(Option<i32>, String)> {
    let mut cmd = tokio::process::Command::new(program);
    cmd.args(args)
        .current_dir(repo)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(unix)]
    cmd.process_group(0);
    let child = cmd
        .spawn()
        .with_context(|| format!("starting {}", program.display()))?;
    let mut child = Process {
        group: child.id(),
        child,
    };
    let mut stdout = child.child.stdout.take().context("missing stdout")?;
    let mut stderr = child.child.stderr.take().context("missing stderr")?;
    let work = async {
        let mut out = [0; 4096];
        let mut err = [0; 4096];
        let (mut out_open, mut err_open) = (true, true);
        let mut tail = String::new();
        while out_open || err_open {
            let bytes = tokio::select! {
                n = stdout.read(&mut out), if out_open => { let n = n?; out_open = n > 0; out[..n].to_vec() },
                n = stderr.read(&mut err), if err_open => { let n = n?; err_open = n > 0; err[..n].to_vec() },
            };
            let chunk = String::from_utf8_lossy(&bytes);
            let _ = logs.send(chunk.to_string());
            tail.push_str(&chunk);
            if tail.len() > 128 * 1024 {
                let mut boundary = tail.len() - 128 * 1024;
                while !tail.is_char_boundary(boundary) {
                    boundary += 1;
                }
                tail.drain(..boundary);
            }
        }
        Ok::<_, anyhow::Error>((child.child.wait().await?.code(), tail))
    };
    match timeout {
        Some(limit) => tokio::time::timeout(limit, work)
            .await
            .context("job timed out; process group stopped")?,
        None => work.await,
    }
}

pub(super) async fn propose<T: serde::de::DeserializeOwned>(
    cfg: &RunConfig,
    connector: &dyn AgentConnector,
    prompt: String,
    logs: &Logs,
) -> Result<T> {
    let candidate = cfg
        .preferred_candidate(yokai::config::RoleKind::Plan, ModelTier::Medium)
        .context("no configured preparation candidate")?;
    let mut options = cfg.session_options.clone();
    if let Some(speed) = &candidate.speed {
        options.insert("fast".into(), speed.clone());
    }
    let (tx, mut rx) = tori::progress_channel();
    let turn = connector.run_turn(
        TurnRequest {
            continuation_prompt: None,
            repo: cfg.repo.clone(),
            agent: candidate.agent.clone(),
            model: candidate.model.clone(),
            effort: candidate.effort.clone(),
            session_options: options,
            timeout: cfg.agent_timeout,
            prompt,
            permission: PermissionMode::ApproveReads,
            live_session_path: None,
            resume_session_id: None,
        },
        tx,
    );
    tokio::pin!(turn);
    let mut output = String::new();
    let mut open = true;
    let result = loop {
        tokio::select! {
            result = &mut turn => break result?,
            event = rx.recv(), if open => match event {
                Some(event) => collect(event, &mut output, logs),
                None => open = false,
            }
        }
    };
    while let Ok(event) = rx.try_recv() {
        collect(event, &mut output, logs);
    }
    if result.is_error {
        bail!(
            "agent proposal failed: {}",
            result.error.unwrap_or_default()
        );
    }
    let text = output.trim();
    let json = text
        .strip_prefix("```json")
        .or_else(|| text.strip_prefix("```"))
        .map(|s| s.trim().strip_suffix("```").unwrap_or(s).trim())
        .unwrap_or(text);
    serde_json::from_str(json)
        .context("agent returned an invalid proposal; request revision or retry")
}

fn collect(event: ProgressEvent, output: &mut String, logs: &Logs) {
    match event {
        ProgressEvent::AgentText(chunk) => {
            output.push_str(&chunk);
            let _ = logs.send(chunk);
        }
        ProgressEvent::TurnRestarted => output.clear(),
        ProgressEvent::ToolCall { name, detail } => {
            let _ = logs.send(format!("Reading: {name} {detail}\n"));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn cancellation_kills_shell_descendants_before_they_can_write() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().to_owned();
        let marker = repo.join("unexpected");
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let task = tokio::spawn(async move {
            command(
                Path::new("bash"),
                &[
                    "-c".into(),
                    "echo started; (sleep 1; touch unexpected) & wait".into(),
                ],
                &repo,
                None,
                &tx,
            )
            .await
        });
        tokio::time::timeout(Duration::from_secs(5), rx.recv())
            .await
            .unwrap()
            .unwrap();
        task.abort();
        let _ = task.await;
        tokio::time::sleep(Duration::from_millis(1200)).await;
        assert!(!marker.exists());
    }
    #[tokio::test]
    async fn stdout_and_stderr_stream_before_job_completion() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().to_owned();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let task = tokio::spawn(async move {
            command(
                Path::new("bash"),
                &["-c".into(), "echo out; echo err >&2; sleep 1".into()],
                &repo,
                None,
                &tx,
            )
            .await
        });
        let chunk = rx.recv().await.unwrap();
        assert!(!chunk.is_empty());
        assert!(!task.is_finished());
        let (code, text) = task.await.unwrap().unwrap();
        assert_eq!(code, Some(0));
        assert!(text.contains("out") && text.contains("err"));
    }
}
