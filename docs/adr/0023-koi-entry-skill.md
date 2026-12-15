# The `koi` skill is the entry point: it routes to Junji and Yokai

Status: accepted. Adds to framework [ADR-0015](0015-koi-cli.md) (what `koi setup` installs) and
[ADR-0007](0007-independent-junji-and-yokai-setup.md) (Junji and Yokai stay independent). Uses
driver [ADR-0083](../../crates/yokai/docs/adr/0083-first-setup-from-chat.md) (Yokai's first
setup from chat). Number 0022 is taken by an open proposal.

## Context

A new user has to learn two names before the first result: `/junji` with twelve verbs, and
`/yokai` with six operations, plus which one to reach for and in what order. A user who says
"use koi for this task" names neither, and no skill answered to that.

Nothing stated the default between the two ways of running phases either. The guides ran the
first phase with Junji in the chat and then offered `/junji goal` or Yokai; the site's start
guide, written later, recommended Yokai whenever it was installed.

## Decision

A third skill, `koi` (`skills/koi/`), is the **entry point**. `/koi <task>` reads the state
(`koi --version`, `koi board status`), picks one route from a table, and follows the skill that
owns it. It holds no copy of a verb or an operation.

- **Junji is the default.** Every task is planned with Junji, and the first phase runs in the
  conversation as the sample the user checks.
- **Yokai is a choice for what remains.** The entry skill recommends `/junji goal` for three
  unfinished cards or fewer and Yokai for more, or when the user wants to walk away, a spending
  ceiling or a separate process per phase. Choosing Yokai goes through its `steer` operation,
  which sends an unprepared project through `setup`.
- **Installed with junji, always.** `koi setup` copies it for every chosen agent, with or
  without the yokai helper. `koi setup --sync` adds it beside a koi-managed junji that has
  none, so an older install gets it on `koi update`. It is a plugin in the Claude Code
  marketplace and part of the Codex plugin.
- **Nothing depends on it.** Junji and Yokai work without it, Yokai never reports it missing,
  and the status panel's next action changes only for a missing junji. `koi doctor` lists it
  and names the fix when an agent has junji and not the entry skill.
- **`koi setup` and the bare `koi` panel name `/koi` as the first thing to run.** A board's own
  `nextAction` still wins once a run exists.

## Consequences

- The default between `goal` and Yokai lives in one file, `skills/koi/SKILL.md`. The site's
  `/start.md` guide hands the task to that file and states no default of its own.
- The usage recordings on the site still end on `/junji begin` until they are recorded again.
- The always-loaded description of a third skill costs context in every session of every agent
  that has it. It is kept to the two triggers that no other skill answers.
