//! Security sensors on the yokai side of Tori (see the `tori-security` skill in
//! `.agents/skills/tori-security/` at the repo root).

use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("reading {rel}: {e}"))
}

/// The autonomy notice stays where ADR-0066 put it: setup's preparation review,
/// the wizard review, `yokai doctor` and both READMEs. Moving it is fine; this
/// list moves with it in the same change.
#[test]
fn autonomy_notice_stays_where_adr_0066_put_it() {
    for rel in [
        "crates/yokai/src/wizard.rs",
        "crates/yokai/src/preparation/view.rs",
        "crates/yokai/src/onboarding.rs",
    ] {
        assert!(
            read(rel).contains("AUTONOMY_NOTICE"),
            "{rel} no longer shows config::AUTONOMY_NOTICE (ADR-0066). Keep the \
             \"agent acts without asking\" notice there or update this sensor and the \
             tori-security checklist in the same change."
        );
    }
    let notice = read("crates/yokai/src/config.rs");
    assert!(
        notice.contains(
            "pub const AUTONOMY_NOTICE: &str = \"Be aware: the agent acts without asking"
        ),
        "config::AUTONOMY_NOTICE changed its opening; keep it a plain warning (ADR-0066)"
    );
    assert!(read("README.md").contains("**Be aware:** the agent acts without asking"));
    assert!(read("README.pt-BR.md").contains("**Atenção:** o agente age sem pedir confirmação"));
}

/// ADR-0072: the ACP traffic log is a launch flag only. No settings file, wizard
/// or preparation step may carry it, so a committed `yokai.yml` (or a saved
/// setup) can never switch it on and leave it forgotten. The `--acp-log` flag
/// itself has no environment variable (`main.rs`
/// `acp_log_is_off_unless_the_flag_is_given`).
#[test]
fn the_acp_log_is_never_a_persisted_setting() {
    let mut files = vec![
        "crates/yokai/src/config.rs".to_string(),
        "crates/yokai/src/settings.rs".to_string(),
        "crates/yokai/src/wizard.rs".to_string(),
        "crates/yokai/src/init.rs".to_string(),
        "crates/yokai/src/setup.rs".to_string(),
    ];
    let prep = root().join("crates/yokai/src/preparation");
    for entry in std::fs::read_dir(&prep).unwrap().flatten() {
        let p = entry.path();
        if p.extension().is_some_and(|e| e == "rs") {
            files.push(format!(
                "crates/yokai/src/preparation/{}",
                p.file_name().unwrap().to_string_lossy()
            ));
        }
    }
    for rel in &files {
        // A `TurnRequest` literal spelling the default (`acp_log: None`) is fine.
        let text = read(rel).replace("acp_log: None", "");
        for needle in ["acp_log", "acp-log", "AcpLog"] {
            assert!(
                !text.contains(needle),
                "{rel} mentions `{needle}`: the ACP log is opt-in per launch (--acp-log), never \
                 a saved setting (ADR-0072). See the tori-security skill."
            );
        }
    }
}
