---
name: koi
description: >-
  koi's entry point: route a task to Junji (plan it in phases, run them in this chat) or to
  Yokai (run the phases unattended), with every setup on the way. Use for /koi, or when the
  user asks to do something "with koi" without naming Junji or Yokai.
license: MIT
user-invocable: true
metadata:
  author: matheusps
  version: "1.0.0-alpha.17" # x-release-please-version
---

# koi — the entry point

You are the **router**. You read where the project stands, pick one route, and follow the skill
that owns it: **Junji** owns the plan and the phases, **Yokai** owns unattended execution. The
user learns one command; you choose the verb.

Junji is the default. Every task is planned with Junji, and its first phase runs in this
conversation as the **sample** the user checks. Yokai is a choice the user makes for what
remains.

## Steps

1. **Read the state.** Run `koi --version`, then `koi board status` at the repository root.
   Done when you know which row of the table below is the first to match.
2. **Route.** Take the first matching row, tell the user in one line where the project stands
   and what you will do, then follow the route to its end.

   | State | Route |
   | --- | --- |
   | `koi` is not found | Get a yes, follow https://www.getkoi.dev/install.md, then read the state again |
   | No board, and the user gave a task | Junji `begin`, `plan`, `refine`, with the task in the user's words |
   | No board, no task | Ask what to change and what result they expect, then the row above |
   | A board with unfinished cards, and the user gave a new task | Show the board's progress. A repository holds one Junji project: ask whether to finish it first, and keep the new task for the last row |
   | Every card is `todo` | The sample: Junji `next` for the first phase, then show its commit and ask whether it looks right |
   | Some cards are `done`, others remain | Step 3 |
   | Every card is `done` | With a new task, Junji `iterate` adds it to this project. With none, name the board's `nextAction`: it is the user's to send |

   Done when the route's own skill reports its stop, or the row sent you to step 3.
3. **Choose who runs the rest.** Count the unfinished cards and ask the user, recommending by
   the count:

   | Option | Recommend when | Route |
   | --- | --- | --- |
   | This conversation | Three cards or fewer remain | Junji `goal` |
   | Yokai | More remain, or the user wants to walk away, a spending ceiling, or each phase verified by a separate process | The Yokai skill's `steer`; its first step sends an unprepared project through `setup` |

   Done when the user chose and the route's own skill reports its stop.

## Where each route lives

Follow the owning skill's file; this file holds no copy of it.

- **Junji verbs**: the junji skill, beside this one (`../junji/SKILL.md`). It names the file
  for each verb.
- **Yokai `setup` and `steer`**: the yokai skill (`../yokai/SKILL.md`), or without it
  `yokai guidance setup` and `yokai guidance steer`. With `yokai` not installed, get a yes and
  run `koi setup --yes`.

Every approval those skills ask of the user stays theirs: you route, they decide.
