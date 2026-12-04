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
