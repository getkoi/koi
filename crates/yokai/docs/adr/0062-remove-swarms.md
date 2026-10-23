# 0062 — Every Build phase is one coder and one judge

Status: accepted. Supersedes [0045](0045-swarm-inside-build.md),
[0046](0046-swarm-cockpit-roster.md), [0047](0047-per-phase-build-strategy.md), and
[0048](0048-swarm-every-iteration.md). Glossary: **Iteration**, **Phase rail**.

A Build iteration is one coder turn, then sensors, then one judge turn when those
sensors are green. There is no split, no worker fan-out, no merge, no worker cap,
and no plain/swarm choice to assess or tag.

The cockpit rail is `plan → coder → sensors → judge → seal → gate`. Role prompts
still forbid delegating to subagents; that rule is separate from the removed fan-out.

A leftover `swarm:` block or `phases.*.strategy` still loads so existing
`.koi/yokai.yml` files are not rejected. `resolve` ignores both. The next save drops
them. A leftover `[plain]` or `[swarm]` heading tag is ignored, and stripped when
that heading’s status is rewritten. New headings, templates, and assessments do not
write them. Token savings has no swarm override. Historical ADRs stay in the record.
