//! komori — local supervisor that watches unresolved GitHub review threads
//! on one PR and drives one fresh tori turn per unseen thread.

pub mod approval;
pub mod checkout;
pub mod cli;
pub mod debug;
pub mod dispatch;
pub mod host;
pub mod inbox;
pub mod persist;
pub mod tui;
pub mod watch;

pub use approval::{
    decide_from, parse_line, require_tty, Approver, ChannelApprover, Decision, StdinApprover, Stop,
};
pub use checkout::{
    add_worktree, current_branch, dedicated_worktree_dest, default_worktrees_root, dirty_paths,
    origin_remote, parse_origin_url, preflight, resolve, Halted, Prepared, Remote, Resolve,
};
pub use cli::{Cli, ThemeArg};
pub use dispatch::{
    assemble_prompt, default_inherit_path, eligible_for_dispatch, extract_reply, inherit_koi,
    overlay_inherit, require_adapter, turn_request, Eligibility, Inherit, PromptVars,
};
pub use host::{
    publish, publish_batch, verify, verify_then_publish, BatchPublished, Gh, HostSink, Proceed,
    PublishSpec, Published, Verify,
};
pub use inbox::{
    classify, is_quiet, parse_review_threads, ClassifiedThread, CommentVersion, ReviewThread,
    ThreadState,
};
pub use persist::{
    acquire, git_common_dir, load, lock_path, retry_parked, save, watch_path, LockHeld,
    ThreadRecord, WatchFile, WatchLock,
};
pub use tui::run;
pub use watch::{
    fetch_pull_request, format_event, format_header, gh_auth_status, overlay, print_event,
    resolve_check, run_watch, step_once, Control, HeaderStatus, InboxRow, Overlay, PullRequestInfo,
    StepInput, StepOutcome, SupervisorEvent, WatchIo,
};
