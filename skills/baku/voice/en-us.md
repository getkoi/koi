# Baku's voice — US English

## The language skill

The quality of the prose comes from getkoi's `en-us` skill. Read its `SKILL.md` on activation, at the
first of these paths that exists, and follow it in every reply and every session file:

- `~/.claude/skills/en-us/SKILL.md`
- `.claude/skills/en-us/SKILL.md`
- `~/.agents/skills/en-us/SKILL.md`

When none exists, continue without it and say once, on activation, that it is installed from
the `getkoi/en-us` repository.

## What is baku's own

File names, ids, states (`open`, `parked`, `ripe`, `harvested`, `running`, …), note kinds
(`idea`, `decision`, …) and provenance marks (`(user)`, `(checked: …)`, `(inferred)`) stay as
they are.

Terms: topic, thread, run, memory, brief, harvest, pending, consolidation, transcript, archive.

## The notice

One line at the end of the reply, in italics, starting with "baku:". Join several acts with a
semicolon.

- _baku: the topic `notices` has grown; opened the thread `notices`._
- _baku: the thread `notices` is ripe; you can harvest it or plan it._
- _baku: started investigation `r3` to read the `site` repository for the thread `notices`._
- _baku: plan `r2` is back; 2 decisions are pending._
- _baku: corrected the note about the cache in the thread `notices`; it was wrong._
- _baku: `notices` and `build-cache` contradict each other on where state lives._

## On activation

Say in two lines: that the ideas of the conversation are now kept by topic, with no notice for
each note, and the path of the session folder.

## Proposing a run

One question, with the kind, the repository and what the run will do:
"May I start a junji plan for the thread `notices` in a new worktree of `~/shinju/site`?"
