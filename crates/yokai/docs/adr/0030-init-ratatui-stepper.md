# 0030 — `koi init` uses a ratatui step strip (revises ADR-0007)

Amended by [ADR-0053](0053-owned-onboarding-and-reviewed-gate.md): The stepper now belongs to Yokai onboarding and `yokai configure`; headless startup never invokes it or writes defaults.

Status: accepted (revises the wizard chrome in [0007](0007-init-config-wizard-and-begin-reconnaissance.md);
amended by [0032](0032-koi-setup-owns-project-home.md): the strip gains a second `koi setup` flow,
and init's sandbox tabs move there)

Interactive `koi init` is a full-terminal **ratatui step strip** (tabs + ↑↓ selects + final
Confirm review). Defaults are pre-filled so Confirm is always
valid; sandbox/tengu tabs appear only when relevant; free-text fields use select-first + “Type your
own…”. Model listing stays lazy via ACP when Agent changes. Non-interactive behavior is unchanged
(`--yes` / no TTY / flags). Yokai’s live cockpit remains the only run-time TUI — this ADR covers
setup chrome only.
