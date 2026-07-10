# Grilling — junji's grill-with-docs method

Junji's own relentless interview for sharpening a plan **and** building the project's domain model as it
goes. Self-contained — no external skill required. Invoked two ways, same method:

- **Inside `plan`** (step 3) — harden the freshly-reasoned approach before the decisions are locked.
- **As the `grill` verb** — a standalone pass any time the plan feels soft, scope is fuzzy, or terminology
  is drifting.

The "with-docs" half is the point: grilling doesn't just *talk*, it **writes to disk as it goes** — the
glossary into `CONTEXT.md › Language`, the rationale into `PLAN.md › Key decisions`, the binding fact into
`CONTEXT.md › Locked decisions`. Nothing settled is left in the conversation; the filesystem is the durable
memory.

## The interview

- **One question at a time.** Walk down each branch of the design tree, resolving dependencies between
  decisions one by one. Asking several at once is bewildering — ask, wait for the answer, then ask the next.
- **Recommend an answer.** For every question, give your recommended answer and the reason, so the user is
  reacting to a proposal, not staring at a blank.
- **Explore instead of asking.** If a question can be answered by reading the codebase, read it — don't make
  the user look up what you can see.
- **Relentless, then done.** Keep going until you reach a shared understanding and the open questions are
  closed. The output is the set of **locked decisions** plus a sharpened glossary.

## Build the domain model as you go

Grilling is where the project's **ubiquitous language** gets sharp. Treat the codebase as the source of
truth for what words mean.

- **Challenge against the glossary.** When a term clashes with `CONTEXT.md › Language`, call it out:
  "Language defines *cancellation* as X, but you mean Y — which is it?"
- **Sharpen fuzzy language.** When a word is vague or overloaded, propose the precise canonical term:
  "You said *account* — do you mean the Customer or the User? Those are different things."
- **Stress-test with scenarios.** Invent concrete edge cases that force precision about the boundaries
  between concepts. Abstract agreement hides disagreement; a specific scenario exposes it.
- **Cross-reference with the code.** When the user states how something works, check the code agrees. On a
  contradiction, surface it: "Your code cancels whole Orders, but you just said partial cancellation is
  possible — which is right?"

## Crystallize on disk — don't batch

The moment something settles, write it where it belongs. Don't collect a backlog of decisions to record
later; record each as it lands.

- **A term resolves →** `CONTEXT.md › Language`, in the house format — `**Term**:` / definition / `_Avoid_:`
  aliases. Terms are the glossary; choices are locked decisions — keep the two sections apart.
- **A decision settles →** its rationale (and the alternatives rejected) into `PLAN.md › Key decisions`, and
  the terse binding form into `CONTEXT.md › Locked decisions`. PLAN wins for the *why*, CONTEXT for
  execution — edit both together.
- **A goal gets reframed →** the directive into `CONTEXT.md › Standing overrides`, so every later window
  obeys it automatically.
- **The verification bar changes →** edit `.mugen/gate.sh` and `CONTEXT.md › Verification bar` in the same
  breath — they are one bar in two forms and must never drift.

`CONTEXT.md › Language` is a glossary and nothing else — devoid of implementation detail. It is not a spec,
a scratchpad, or a home for decisions; those go to Locked decisions and PLAN.

## ADR-worthy decisions — record richly, not separately

Some decisions deserve more than a one-liner. A decision is **ADR-worthy** when all three hold:

1. **Hard to reverse** — changing your mind later costs real work.
2. **Surprising without context** — a future reader will ask "why on earth did they do it this way?"
3. **The result of a real trade-off** — there were genuine alternatives and you picked one for reasons.

When all three hold, give it a **full `PLAN.md › Key decisions` entry** — the alternatives, the trade-off,
the reason — not just the terse CONTEXT fact. junji keeps **no `docs/adr/` inside `.mugen/`**: PLAN is the
decision record during the project, and `consolidate` renders these as ADRs in the host repo's format at the
end *if* that's its native convention (per `CONTEXT.md › Deliverable spec model`). If any of the three is
missing, skip the ceremony — a Locked-decisions line is enough.

## Worked example (junji's own vocabulary)

Grilling junji's own driver sharpened a term the code and the conversation disagreed on:

> "You keep saying the connector runs a **phase**, but the code calls it `TurnRequest`. A phase can run as
> several agent exchanges — which is the connector's unit?"

That resolved into two glossary entries, written to `CONTEXT.md › Language` on the spot:

```
**Turn**:
One prompt→stop exchange with an agent — the connector's unit of work. A phase runs as one or more turns;
the connector knows turns, not phases.
_Avoid_: phase, request, run

**Phase**:
Junji's unit of work — one coherent, independently-verifiable slice. Runs as one or more turns.
_Avoid_: turn, step, task
```

The *decision* that followed — "rename `Phase→Turn` in the connector crate so junji's vocabulary stops
leaking into the agnostic port" — went to `PLAN.md › Key decisions` with its rationale, and its fact-form to
`CONTEXT.md › Locked decisions`. Term in Language, choice in decisions: same pass, different homes.
