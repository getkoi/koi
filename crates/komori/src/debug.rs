//! Opt-in stderr traces for live runs. Off unless `KOMORI_DEBUG` is set.

use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);

/// Call once at process start. `KOMORI_DEBUG=1` (or `true`) turns traces on.
pub fn init() {
    let on = match std::env::var("KOMORI_DEBUG") {
        Ok(v) => matches!(v.as_str(), "1" | "true" | "TRUE" | "yes"),
        Err(_) => false,
    };
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// One line on stderr. No-op when debug is off.
pub fn log(msg: impl std::fmt::Display) {
    if enabled() {
        eprintln!("komori debug  {msg}");
    }
}
