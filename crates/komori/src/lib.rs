//! komori — local supervisor that watches unresolved GitHub review threads
//! on one PR and drives one fresh tori turn per unseen thread.

pub mod inbox;
pub mod persist;

pub use inbox::{
    classify, is_quiet, parse_review_threads, ClassifiedThread, CommentVersion, ReviewThread,
    ThreadState,
};
pub use persist::{
    acquire, git_common_dir, load, lock_path, save, watch_path, LockHeld, ThreadRecord, WatchFile,
    WatchLock,
};
