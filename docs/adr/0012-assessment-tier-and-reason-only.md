# A reviewed phase mapping is tier and reason only

Status: accepted. Amends framework ADR-0007, ADR-0008, ADR-0009, and ADR-0010.

A reviewed phase mapping stores `tier` and `reason`. It does not store an execution
strategy. Every Build phase is one coder and one judge, so there is no plain/swarm
choice to propose, review, or preserve.

Helper proposals and the preparation wizard return `{tier, reason}` for each
unfinished phase. A leftover `phases.*.strategy` value still loads and is ignored.
The next save of that file drops it. A leftover `[plain]` or `[swarm]` heading tag
is ignored and stripped when that heading’s status is rewritten. New headings and
assessments do not write either tag.

Completeness is still a tier plus a nonempty reason for every unfinished phase.
Authoritative YAML, the absence of assessment fingerprints, and the separation
between assessment and gated-phase approval are unchanged.
