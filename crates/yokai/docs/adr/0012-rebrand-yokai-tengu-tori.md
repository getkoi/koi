# Rebrand: yokai, tengu, tori

The method stays **junji** (product later named **mugen**, ADR-0013) (skill, `.junji/` working folder, brand). The Rust runtime
components were renamed so method and driver are no longer the same word: the driver CLI is
**yokai**, the self-correction harness is **tengu** (formerly anubis), and the shared ACP port crate
is **tori** (formerly acp-connector). Glossary role words (Driver, Connector, Flow, etc.) stay English;
tori is the crate codename for the Connector port.

Hard cut on user-facing wire format: `flow: tengu`, `.junji/tengu.yml`, `--tengu-max-iters`, CLI theme
env `YOKAI_THEME`. No dual-read of the old anubis names. Historical ADRs keep their original wording
as archaeology; this record is the authority for current names.
