//! Guarded stops: approve before dispatch and before publish.

use crate::checkout::Halted;
use anyhow::{anyhow, Result};
use std::io::{self, BufRead, IsTerminal, Write};
use std::sync::Mutex;

fn halted(reason: impl Into<String>) -> anyhow::Error {
    anyhow!(Halted {
        reason: reason.into(),
    })
}

/// One human stop on the Watch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    /// Before `attempt` bump, before `run_turn`.
    Dispatch { id: String, path: Option<String> },
    /// After verify Ready, before host push + reply.
    Publish {
        id: String,
        produced_commit: String,
        body: String,
    },
}

/// Answer at a [`Stop`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Continue: dispatch the turn, or publish (push + reply).
    Approve,
    /// Persist `parked`. Do not dispatch / do not publish.
    Deny,
}

/// Injected in tests; production is [`StdinApprover`].
pub trait Approver: Send + Sync {
    fn decide(&self, stop: &Stop) -> Result<Decision>;
}

/// `y` / `yes` (trim, ASCII case-insensitive) → Approve. Everything else, including
/// `n` / `no` and empty, is Deny (fail closed toward not dispatching / not publishing).
pub fn parse_line(line: &str) -> Decision {
    let t = line.trim();
    if t.eq_ignore_ascii_case("y") || t.eq_ignore_ascii_case("yes") {
        Decision::Approve
    } else {
        Decision::Deny
    }
}

/// No TTY at a stop is Halted — not Approve, not Deny.
pub fn require_tty(is_terminal: bool) -> Result<()> {
    if is_terminal {
        Ok(())
    } else {
        Err(halted("no TTY for guarded approval"))
    }
}

/// Production approver: TTY check, DESIGN-obedient prompt, one `read_line`.
pub struct StdinApprover;

/// Cockpit approver: `decide` blocks on [`std::sync::mpsc`] like [`StdinApprover`]
/// blocks on `read_line`. The UI task sends [`Decision`] on `y`/`n`.
pub struct ChannelApprover {
    rx: Mutex<std::sync::mpsc::Receiver<Decision>>,
}

impl ChannelApprover {
    /// UI holds the sender; Watch blocks on the receiver at a [`Stop`].
    pub fn pair() -> (Self, std::sync::mpsc::Sender<Decision>) {
        let (tx, rx) = std::sync::mpsc::channel();
        (Self { rx: Mutex::new(rx) }, tx)
    }
}

impl Approver for ChannelApprover {
    fn decide(&self, _stop: &Stop) -> Result<Decision> {
        self.rx
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .recv()
            .map_err(|_| halted("cannot read guarded approval"))
    }
}

impl Approver for StdinApprover {
    fn decide(&self, stop: &Stop) -> Result<Decision> {
        let stdin = io::stdin();
        decide_from(stop, stdin.is_terminal(), stdin.lock(), io::stdout())
    }
}

fn write_prompt(stop: &Stop, mut w: impl Write) -> io::Result<()> {
    match stop {
        Stop::Dispatch { id, path } => {
            writeln!(w, "guarded  dispatch  {id}")?;
            if let Some(path) = path {
                writeln!(w, "{path}")?;
            }
        }
        Stop::Publish { id, body, .. } => {
            writeln!(w, "guarded  publish  {id}")?;
            writeln!(w, "{body}")?;
        }
    }
    write!(w, "y / n ")?;
    Ok(())
}

/// TTY check + prompt + one line. Used by [`StdinApprover`] and tests (no real terminal).
pub fn decide_from(
    stop: &Stop,
    is_terminal: bool,
    mut reader: impl BufRead,
    mut writer: impl Write,
) -> Result<Decision> {
    require_tty(is_terminal)?;
    write_prompt(stop, &mut writer)
        .map_err(|e| halted(format!("cannot write guarded prompt: {e}")))?;
    writer
        .flush()
        .map_err(|e| halted(format!("cannot write guarded prompt: {e}")))?;
    let mut line = String::new();
    match reader.read_line(&mut line) {
        Ok(0) => Err(halted("cannot read guarded approval")),
        Ok(_) => Ok(parse_line(&line)),
        Err(e) => Err(halted(format!("cannot read guarded approval: {e}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn dispatch_stop() -> Stop {
        Stop::Dispatch {
            id: "PRRT_1".into(),
            path: Some("src/lib.rs".into()),
        }
    }

    #[test]
    fn parse_line_yes_tokens_are_approve() {
        assert_eq!(parse_line("y"), Decision::Approve);
        assert_eq!(parse_line(" yes\n"), Decision::Approve);
        assert_eq!(parse_line("Y"), Decision::Approve);
        assert_eq!(parse_line("YES"), Decision::Approve);
    }

    #[test]
    fn parse_line_no_empty_and_other_are_deny() {
        assert_eq!(parse_line("n"), Decision::Deny);
        assert_eq!(parse_line("no"), Decision::Deny);
        assert_eq!(parse_line("N"), Decision::Deny);
        assert_eq!(parse_line(""), Decision::Deny);
        assert_eq!(parse_line("   \n"), Decision::Deny);
        assert_eq!(parse_line("maybe"), Decision::Deny);
        assert_eq!(parse_line("yeah"), Decision::Deny);
    }

    #[test]
    fn require_tty_false_is_halted() {
        let err = require_tty(false).unwrap_err();
        let h = err.downcast::<Halted>().unwrap();
        assert!(h.reason.contains("no TTY"), "{}", h.reason);
    }

    #[test]
    fn require_tty_true_is_ok() {
        require_tty(true).unwrap();
    }

    #[test]
    fn decide_from_non_terminal_is_halted_not_approve_or_deny() {
        let err = decide_from(&dispatch_stop(), false, Cursor::new("y\n"), Vec::new()).unwrap_err();
        let h = err.downcast::<Halted>().unwrap();
        assert!(h.reason.contains("no TTY"), "{}", h.reason);
    }

    #[test]
    fn decide_from_eof_is_halted() {
        let err = decide_from(&dispatch_stop(), true, Cursor::new(""), Vec::new()).unwrap_err();
        let h = err.downcast::<Halted>().unwrap();
        assert!(h.reason.contains("cannot read"), "{}", h.reason);
    }

    #[test]
    fn decide_from_explicit_n_is_deny_not_halted() {
        let got = decide_from(&dispatch_stop(), true, Cursor::new("n\n"), Vec::new()).unwrap();
        assert_eq!(got, Decision::Deny);
    }

    #[test]
    fn decide_from_y_is_approve_and_prints_design_line() {
        let mut out = Vec::new();
        let got = decide_from(&dispatch_stop(), true, Cursor::new("y\n"), &mut out).unwrap();
        assert_eq!(got, Decision::Approve);
        let printed = String::from_utf8(out).unwrap();
        assert!(printed.contains("guarded  dispatch  PRRT_1"), "{printed}");
        assert!(!printed.contains("done"), "{printed}");
        assert!(!printed.contains("yoru"), "{printed}");
        assert!(!printed.contains("merge-ready"), "{printed}");
    }

    #[test]
    fn decide_from_publish_prints_body() {
        let stop = Stop::Publish {
            id: "PRRT_1".into(),
            produced_commit: "abc".into(),
            body: "draft reply".into(),
        };
        let mut out = Vec::new();
        let got = decide_from(&stop, true, Cursor::new("yes\n"), &mut out).unwrap();
        assert_eq!(got, Decision::Approve);
        let printed = String::from_utf8(out).unwrap();
        assert!(printed.contains("guarded  publish  PRRT_1"), "{printed}");
        assert!(printed.contains("draft reply"), "{printed}");
        assert!(!printed.contains("yoru"), "{printed}");
    }

    #[test]
    fn channel_approver_uses_parse_line_tokens() {
        let (approver, tx) = ChannelApprover::pair();
        tx.send(parse_line("y")).unwrap();
        assert_eq!(
            approver
                .decide(&Stop::Dispatch {
                    id: "PRRT_1".into(),
                    path: None,
                })
                .unwrap(),
            Decision::Approve
        );
        tx.send(parse_line("n")).unwrap();
        assert_eq!(
            approver
                .decide(&Stop::Publish {
                    id: "PRRT_1".into(),
                    produced_commit: "abc".into(),
                    body: "draft".into(),
                })
                .unwrap(),
            Decision::Deny
        );
    }
}
