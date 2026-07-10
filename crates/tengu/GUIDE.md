# tengu — an illustrated guide

> **tengu drives a coding agent to fix its own work — looping implement → check → correct until the tree
> passes every gate, then handing back a verdict. It judges; it never decides "done."**

It is the **self-correction harness**: junji-agnostic, callable on any repo, and deliberately *thin* — all
engineering intelligence lives in the agent and the judge, never in tengu. For the precise vocabulary, see
[CONTEXT.md](CONTEXT.md); for the why, see
[ADR-0006](../yokai/docs/adr/0006-anubis-self-correction-harness.md) and
[ADR-0014](../yokai/docs/adr/0014-oni-and-tengu-implementation-harnesses.md).
Prefer the interactive walkthrough on the site at `/tengu` (`site/` — `npm run dev` from that folder).

---

## 1. The one idea

A single agent turn writes code and walks away — nobody tells it what it got wrong. tengu closes that gap:
it runs the agent in a **loop**, senses the result, writes the failures back to disk, and lets a fresh agent
turn try again — until everything is green.

```
   you give tengu:                    tengu gives back:
   ┌──────────────────────┐            ┌─────────────────────────┐
   │ spec     (the task)   │            │ verdict                  │
   │ sensors  (the checks) │  ───────►  │  · converged | not       │
   │ guides   (read first) │   loop     │  · iterations used       │
   │ budget   (the bound)  │            │  · per-sensor states     │
   └──────────────────────┘            │  · judge findings        │
                                        └─────────────────────────┘
        tengu edits nothing itself · commits nothing · marks nothing
```

> "done" is never tengu's word. It returns a verdict; the **caller** owns the consequence.

---

## 2. The loop

One **iteration** = a fresh agent turn (implement or correct) followed by a **sensing** pass. Each turn
rehydrates from the working tree + `FEEDBACK.md` + the spec — no memory carries over except what's on disk.

```
            ┌───────────────────────────────────────────────┐
            │                                               │
            ▼                                               │
   ┌─ implement ──┐   coder turn · fresh agent · can edit freely
   │  edit tree   │   prompt = guides + spec + FEEDBACK.md
   └──────┬───────┘                                          │
          ▼                                                  │
   ┌─ sense ───────────────────────────────────┐            │
   │  computational sensors  (commands, exit 0?) │            │
   │  + the judge            (read-only review)  │            │
   └──────┬──────────────────────────────────────┘           │
          │                                                   │
     converged? ── no ──►  append failures + findings ────────┘
          │                 to FEEDBACK.md, then correct
          │ yes
          ▼
   ┌─ verdict ─┐   converged · iterations · sensor states · judge findings
   └───────────┘
```

The loop carries **no knowledge of what the code should be** — it only orchestrates implement, sense, and
record. That lives one level down, in the agent and the judge.

---

## 3. Sensors: the two ways tengu "sees"

After every iteration, tengu senses the produced code. There are exactly two kinds:

```
                            sensors
              ┌───────────────┴────────────────┐
       computational                      inferential
   a command; exit 0 ⇒ pass          the judge: a read-only review turn
   fmt · lint · build · tests        emits findings as JSON, against the spec
   · the correctness oracle
              │                                 │
   can be AUTHORITATIVE  ───► a gate       always ADVISORY (for junji)
   (must be green to converge)             blocking finding ⟶ veto
                                           nit               ⟶ informational
                                           can NEVER grant "done"
```

Every sensor is declared **authoritative** or **advisory** — that role is *all* that decides what its signal
can do:

```
   ┌──────────────────────────────────────────────────────────────┐
   │  converged  ⇔  every AUTHORITATIVE computational sensor green  │
   │                AND no unresolved BLOCKING judge finding        │
   └──────────────────────────────────────────────────────────────┘
```

Advisory computational sensors and judge *nits* are recorded to the feedback thread but decide nothing.

---

## 4. The conservative-only judge

The judge is the clever part. It's a non-deterministic LLM review — yet it can never compromise the hard,
deterministic notion of "done." How? It is allowed to be **more** conservative, never **less**:

```
   human code review            tengu judge
   ─────────────────            ────────────
   request changes  ⟶ blocks    blocking finding ⟶ vetoes convergence
   approve          ⟶ never                          (drives another pass,
                      bypasses CI                      or a halt at budget)
                                 (no finding)     ⟶ never greens a red gate
```

So the computational gate stays the *only* thing that can say "yes." The judge can say "not yet, here's why"
— extending the loop or, unresolved at budget, forcing a halt — but it can never pass work the gate rejects.
That is what keeps junji's load-bearing invariant intact: **done is commands that exit 0, never a judgment
call.**

> The judge runs read-only, emits findings as JSON, and writes nothing. tengu is the **sole writer** of
> `FEEDBACK.md` — it parses the findings and persists them. An unparseable judge is surfaced but does not
> veto; the gate stays the authority.

---

## 5. Guides and feedback — steering before and after

A coder turn is shaped from two directions in time:

```
        feedforward                  one coder turn                 feedback
        ───────────►   [  guides  │  spec  │  FEEDBACK.md  ]   ◄───────────
        injected BEFORE it acts                       accumulated AFTER it acts
        "read and follow these"                       "here's what failed last time"
```

- **Guides** are caller-supplied and static — a file **reference** ("read `CONTEXT.md` first") or a short
  **inline** imperative ("all public fns need doc comments"). They raise *first-pass* correctness, before a
  sensor ever complains.
- **`FEEDBACK.md`** is the dynamic, append-only thread of failures and findings. It's the durable channel
  that carries correction context across fresh, memoryless agent turns — the loop's analogue of a worklog's
  carry-forward.

---

## 6. A run, concretely

> 🧪 Converge the `test-junji` calculator: a doc-comment spec, with `scripts/golden.sh` as the gate.

```
   $ tengu run --repo . --spec task.md --sensor 'bash scripts/golden.sh' --judge --max-iters 3

   iteration 1
     · coder turn       → edits the tree (no commit)
     · golden.sh        → exit 0   ✓ gate green
     · judge (read-only)→ inspects the diff via `git diff`, emits  []   ✓ no findings
   → converged in 1 iteration · FEEDBACK.md never gained an entry
```

If `golden.sh` had failed, tengu would append an `## Iteration 1` section (the failing check + its output
tail) to `FEEDBACK.md` and spin a second coder turn. If the judge had returned a `blocking` finding, the gate
would be green but convergence vetoed — another pass. If neither cleared by `--max-iters`, the verdict is
`not-converged` and the caller decides what that means.

---

## 7. How junji uses tengu — the 3-act flow

Yokai selects either the one-turn oni harness or tengu per phase. With `--flow tengu` (or `flow: tengu`
in `config.yml`), yokai re-splits `next` into three acts and hands the middle to tengu
([ADR-0006](../yokai/docs/adr/0006-anubis-self-correction-harness.md),
[ADR-0014](../yokai/docs/adr/0014-oni-and-tengu-implementation-harnesses.md)):

```
   yokai run --flow tengu
   ┌── Plan ───┐   ┌─────── Build · the tengu loop ────────┐   ┌── Seal ───┐
   │ agent     │──►│ spec    = the phase plan                │──►│ agent     │
   │ writes    │   │ guides  = CONTEXT.md + HOW-WE-WORK.md    │   │ compacts  │
   │ phase-NN, │   │ sensors = gate.sh (authoritative)        │   │ worklog,  │
   │ then stops│   │           + judge (advisory)             │   │ one commit│
   └───────────┘   └────────────────┬───────────────────────┘   └───────────┘
   HOW-WE-WORK                       │ not-converged                steps 6–7
   steps 1–3                         ▼
                            HALT before Seal · FEEDBACK.md left for a human
```

On convergence, junji deletes `FEEDBACK.md` before Seal (so it isn't committed). junji's on-disk contract —
**phase ✅ + a new commit + gate green + clean tree** — is unchanged and stays the arbiter. tengu's
`verdict.converged` is an *input* to that contract, never a replacement.

---

## 8. Standalone

tengu ships its own binary and knows nothing of junji — drop it on any repo:

```
   tengu run \
     --repo .                       # the working tree to converge
     --spec task.md                 # what "done" means (opaque to tengu)
     --sensor 'bash scripts/gate.sh'# repeatable; authoritative by default
     --judge                        # add the read-only review turn
     --guide CONTRIBUTING.md        # feedforward by reference (repeatable)
     --guide-text 'use snake_case'  # feedforward, inline (repeatable)
     --max-iters 3                  # the budget
     --agent opencode --model …     # claude | cursor | opencode
```

Because it's `lib + bin`, standalone tengu and in-process yokai share one code path — what you debug on the
command line is exactly what runs inside a phase.

---

## 9. Vocabulary cheat sheet

| Term | In one line |
|------|-------------|
| **Loop** | implement → sense → write feedback → correct → … until converged or out of budget |
| **Iteration** | one pass: a fresh agent turn + a sensing pass. Sits *below* a junji phase |
| **Sensor** | a check run after an iteration — computational or inferential; authoritative or advisory |
| **Computational sensor** | a deterministic command, exit 0 ⇒ pass. The only kind that can be authoritative |
| **Judge** | the inferential sensor: a read-only review emitting `blocking` / `nit` findings as JSON |
| **Authoritative** | a gate — must be green to converge |
| **Advisory** | informational, or (the judge) a veto that can never grant |
| **Guide** | feedforward injected *before* the coder acts — a file reference or inline imperative |
| **`FEEDBACK.md`** | the append-only thread of failures + findings; tengu is its sole writer |
| **Spec** | the task to converge toward — for junji, the phase plan |
| **Budget** | the loop bound (max iterations); exhausted ⇒ `not-converged` |
| **Verdict** | `converged` or `not-converged` + states/findings/iterations. tengu returns it; the caller owns "done" |

---

### The four rules that keep tengu honest

- **tengu is thin.** It edits nothing, commits nothing, marks nothing — coder and judge are agent turns; it
  holds only loop, sensor, feedback, and budget control.
- **The gate alone says "yes."** Only authoritative computational sensors grant convergence.
- **The judge only subtracts.** It can veto and explain, never approve or bypass.
- **State lives on disk.** Every iteration is a fresh, memoryless turn that rehydrates from the tree +
  `FEEDBACK.md` + spec — the same principle that makes [junji](../../skills/junji/GUIDE.md) work.
