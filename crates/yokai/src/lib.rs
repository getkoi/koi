//! yokai — thin supervisor that runs a junji project's phases through a coding
//! agent (over ACP), verifying each on disk.
//!
//! The `yokai` binary is a fail-fast runner (no setup). Project setup lives in the
//! separate `mugen` CLI (`mugen init`, `mugen doctor`).

pub mod config;
pub mod deliverable;
pub mod domain;
pub mod gate;
pub mod highlight;
pub mod kitsune;
pub mod ledger;
pub mod mascot;
pub mod oni_flow;
pub mod preflight;
pub mod recovery;
pub mod sandbox;
pub mod sessions;
pub mod supervisor;
pub mod tengu_flow;
pub mod tui;
pub mod vcs;
pub mod worklog;

pub use config::{
    load_project, load_sandbox, load_tengu, parse_memory_bytes, project_config_path,
    project_home_of, resolve, sandbox_config_path, tengu_config_path, Flow, Overrides,
    PermissionChoice, ProjectConfig, RecoveryConfig, RunConfig, SandboxBackend, SandboxConfig,
    SandboxFileConfig, TenguConfig, ThemeHour, APPLE_DEFAULT_CPUS, APPLE_DEFAULT_MEMORY,
    DEFAULT_PROJECT_HOME, DEFAULT_WORKING_FOLDER, SANDBOX_DOCKERFILE_NAME, SETUP_SCRIPT_NAME,
};
pub use preflight::{Check, Level};
pub use supervisor::{Outcome, Supervisor, SupervisorEvent};
