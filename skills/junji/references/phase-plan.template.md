# Phase NN — <title>

Status: ⬜ pending | 🟡 in progress | ✅ done (<date>)

> A phase plan is a **contract**, not prose. Write it in step 3 of `next`, before touching code. Fill
> **Outcome** in step 6, on completion. When the driver runs the opt-in `anubis` flow, this plan is the
> **spec** the self-correction loop converges against — its **Explicitly out** list is the scope guard.

## Outcome

_(filled on completion — one paragraph: what shipped, the key findings, and the gate result. When this
phase runs unattended, make this self-contained: the next window may read only this.)_

## Goal & scope

**In scope:** <the specific slice this phase delivers>.

**Explicitly out:** <what this phase deliberately does NOT do — the list that stops scope creep. Push
adjacent ideas here as follow-ups instead of doing them.>

## Port from / change

<Exact source files + line refs to read and mirror. Be specific — this is the research target.>

## Approach

<Key types, the module/AST/string boundary for this slice, the idioms and libraries used, any deps added.>

## Risks & mitigations

- **<risk>** → <mitigation>.

## Tests & parity gate

<Which parts of CONTEXT › Verification bar prove this phase — which tiers, which fixtures/corpus entries.
What "passing" concretely means for this slice.>

## Acceptance checklist

- [ ] <maps 1:1 to a verification-bar command or a concrete deliverable>
- [ ] Full verification bar exits 0 (language gates + correctness oracle + repo gates).
- [ ] Worklog compacted (this phase `✅`; carry-forward updated); committed per standing overrides.
