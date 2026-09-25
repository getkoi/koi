# Accept phase choices approved through the helper skill

Status: accepted. Amends ADR-0054; implements framework ADR-0009.

Startup previously rejected complete skill-written phase choices without driver-issued fingerprints.
Even a direct CLI approval path duplicated the human's approval through the skill. The driver now
validates tier, strategy and nonempty reason for each unfinished BACKLOG phase without hashing scope
or requiring review metadata. It rejects orphaned IDs and incomplete mappings; it never fills missing
choices with defaults. The next-phase guard enforces the same completeness contract.

Existing `reviewed_sha256` fields deserialize for compatibility but do not influence execution or
appear in new assessment saves. Explicit CLI assessment still displays proposals for approval and
checks that scope/settings did not change during that review. Skill-approved YAML is immediately
usable by interactive or headless startup without another agent turn or approval prompt.

Scope changes no longer automatically invalidate mappings. The helper and user reconsider choices
when needed. Sensor gate fingerprints and the separate human-gated phase contract are unchanged.

The TUI applies the same resolved phase overrides as the supervisor whenever it refreshes the
backlog. Phase labels, active-tier attribution and swarm stations use those choices, rather than
raw heading defaults. This does not rewrite method headings or hot-reload launch settings.

Interactive preparation now uses the single TUI surface in [ADR-0056](0056-tui-preparation-wizard.md).
