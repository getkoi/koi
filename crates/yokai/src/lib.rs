//! yokai — thin supervisor that runs a junji project's phases through a coding
//! agent (over ACP), verifying each on disk.
//!
//! Yokai owns interactive onboarding, durable configuration and diagnostics.
//! Junji prepares the repository files independently of this executable.

pub mod abort;
pub mod acp_log;
pub mod acts;
pub mod agent_launch;
pub use koi_shared::agents as agent_skills;
pub mod assessment;
pub mod backlog;
pub mod board;
pub mod build;
pub mod config;
pub mod deliverable;
pub mod domain;
pub mod gate_review;
pub mod sensors;
pub mod settings;
/// Back-compat alias: the gate module is the sensors runner (ADR-0029).
pub use sensors as gate;
pub mod highlight;
pub mod kitsune;
pub mod ledger;
pub mod linux_artifact;
pub mod mascot;
pub mod preflight;
pub mod progress_line;
pub mod recovery;
pub mod sandbox;
mod session_reuse;
pub mod sessions;
pub mod supervisor;
pub mod tiers;
pub mod tui;
pub mod turn_policy;
pub mod vcs;

pub use config::{
    leftover_tengu_yml, load_project, load_sandbox, parse_memory_bytes, project_config_path,
    project_home_of, resolve, sandbox_config_path, validate_tiers, BuildConfig, Overrides,
    ProjectConfig, RecoveryFileConfig, RoleKind, RoleOverride, RoleTiers, RolesFileConfig,
    RunConfig, SandboxBackend, SandboxConfig, SandboxFileConfig, ThemeHour, TiersConfig,
    TiersFileConfig, APPLE_DEFAULT_CPUS, APPLE_DEFAULT_MEMORY, DEFAULT_PROJECT_HOME,
    DEFAULT_WORKING_FOLDER, SANDBOX_DOCKERFILE_NAME, SETUP_SCRIPT_NAME,
};
pub use domain::{Candidate, LedgerKind, ModelTier, SkipReason};
pub use preflight::{Check, Level};
pub use supervisor::{Outcome, Supervisor, SupervisorEvent};
