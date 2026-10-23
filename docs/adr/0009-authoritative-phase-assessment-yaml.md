# Phase assessment YAML is authoritative

Status: accepted. Supersedes the assessment-fingerprint requirement in framework ADR-0008.
Amended by [0012](0012-assessment-tier-and-reason-only.md): the mapping is tier and reason only.

A human can approve tier, strategy and reason through the Yokai helper skill. Requiring a separate
executable-issued fingerprint then asks for the same approval again and incorrectly treats valid
skill-written assessments as incomplete preparation. Direct CLI review still repeats that work.

The saved `phases.<ID>` mapping in `.koi/run/yokai.yml` is authoritative. Human-approved skill edits
and interactive CLI assessment produce the same tier/strategy/reason mapping. Neither path writes
assessment fingerprints. Yokai checks completeness, valid values and phase IDs, but does not require
or verify a second approval receipt. Legacy `reviewed_sha256` fields remain readable and are ignored;
explicit assessment saves omit them. Headless startup never rewrites the file to remove old fields.

New phases need complete choices. Scope changes should prompt reconsideration through the helper
or explicit `yokai assess`, but no automatic scope-hash check blocks startup or resumption. The
tradeoff is deliberate: the human and assessment workflow own currency, as they own YAML choices.
The driver still checks for changed inputs while an explicit assessment proposal is being reviewed.

This decision changes phase assessment only. Executable sensor review, compact `gate_review`
metadata, smoke checks, human-gated phase authorization and standing directives retain their contracts.
