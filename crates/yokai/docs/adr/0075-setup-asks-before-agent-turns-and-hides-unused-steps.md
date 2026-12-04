# 0075 — Setup asks before an agent turn and shows only the steps a project needs

Status: accepted. Narrows [ADR-0054](0054-skill-backed-preparation.md) (proposals are still backed
by the helper's policies, but no longer start on their own) and the phase-assessment requirement
of framework ADR-0012 (still a tier and a reason, but only when the choice exists).

## Context

The setup wizard always had five steps. Opening it with no sensor scripts started an agent turn to
propose them, and reaching the phase step started another to propose tiers. Neither was asked for.
A project with one model for every tier still had to approve a tier and a reason for each phase,
though every tier led to the same model. On the host, the Environment step had nothing to decide.

## Decision

- **No agent turn starts unasked.** Checks and Phases offer *Propose with the agent*; nothing is
  proposed until it is chosen. Checks also explains how to write the scripts by hand and reload.
- **Phase choices are required only when tiers differ.** `assessment::required` is false when all
  four tier lists are equal. Then setup, `doctor`, the supervisor and headless startup ask for no
  tier or reason, and phases run on the default tier.
- **Hidden steps.** Environment appears only with a sandbox; Phases only when phase choices are
  required. Steps are numbered by what is shown, so the common case is three steps.
- **A default without an agent.** In Phases, *Use defaults* fills Medium and a stock reason where
  they are missing and keeps choices already made. An incomplete draft cannot be approved; it
  offers Use defaults, Propose with the agent, and Details.

## Why

- An agent turn costs money and time, and the developer may already have the scripts in mind.
- A choice between identical options is not a choice; requiring it only taught people to click
  through approval.
- Fewer steps make the remaining ones read as decisions.

## Consequences

- A project that later gives the tiers different models must complete the Phases step before the
  next run; headless startup stops with the usual message until then.
- Saved phase choices are kept when tiers become uniform; they are simply not required.
