# Baku: an ideation skill with threads on disk, and a read-only `koi baku`

Status: accepted. Adds a third skill to the repository of [ADR-0014](0014-one-repository.md) and a
command to the `koi` executable of [ADR-0015](0015-koi-cli.md).

## Context

Junji starts once the work is known. Before that, ideas arrive in a long conversation that jumps
between topics and repositories. Such a conversation fills the context window, the agent compacts
it, and ideas that were said once are lost. Several ideas also mature at different speeds: one is
ready to plan while another still needs reading, and the plans and executions they start run at the
same time as the conversation.

## Decision

1. **Baku is a skill, `skills/baku/`, invoked with `/baku` and only by the user**
   (`disable-model-invocation`), so its description costs no context in a session that never
   calls it. For the rest of the session the agent
   is a conversation partner that also places every idea on disk, quietly. It is optional, like the yokai
   helper skill, and it is not a second method: planning and execution stay with junji and yokai.
2. **One folder per session, `.baku/<session id>/`, in the directory the agent was started in.**
   A folder under the user's home (`~/.baku/`) was the first design and was dropped: every write
   outside the working directory can ask the user for permission, and the files were out of
   sight. `.baku/.gitignore` holds `*`, so the folder ignores itself and the repository around
   it needs no change. `INDEX.md` holds
   three tables (threads, runs, pending decisions) and the path of the agent's transcript.
   `ARCHIVE.md` takes the rows of harvested threads and their finished runs, so the index, which is
   loaded whole after a compaction, stays short. A state is written only in those two files.
   `MEMORY.md` holds every note that is not in a thread yet, one line each, tagged with its topic.
   `threads/<id>.md` and `briefs/<id>.md` hold one thread and its harvested brief. The files are
   Markdown the agent edits directly.
3. **Notes are chosen, written in the same turn, and marked.** The agent writes what it would need
   after a compaction and could read nowhere else: ideas with their reasoning, decisions and what
   was ruled out, conclusions that took work, open questions. What a repository or file already
   says is recorded as a path. A fixed "save everything every turn" rule was rejected: it takes
   attention from the conversation and fills the folder with notes nobody reads. Each note ends
   with how it is known: `(user)`, `(checked: …)` or `(inferred)`, and the marks carry into briefs.
   A note is one line appended with a shell command, because an edit first loads the whole file
   into the context. A thread's "where it stands" is rewritten only when its state or direction
   changes.
   **Notes are filed without a word, and a thread opens late.** A note carries a topic
   (`#<slug>`) and goes to `MEMORY.md`. A topic becomes a thread when the user asks, when it needs
   a run, or when it holds five notes; the append that files a note returns the topic's count,
   so the agent knows without reading the file. The thread starts from the topic's lines. The agent
   ends a reply with a one-line notice only for an event: a thread opened or changed state, a run
   started or returned, a pending decision, two topics in conflict, a corrected note. Opening a
   thread for each idea and announcing each saved note was the first design; it interrupted the
   conversation it was meant to serve.
4. **The transcript is the safety net.** The agent's own log of the session survives compaction, so
   a detail that earned no note can still be searched. Two hooks in the skill's front matter cover
   the compaction itself: `PreCompact` tells the summary to keep the session folder and the current
   thread, and `SessionStart` with matcher `compact` prints the transcript's path, `INDEX.md` and the
   topics of `MEMORY.md` with their counts back into the context. Both read the hook input with `sed`, so they need neither `jq` nor koi.
   A skill cannot read how full the context is, which is why notes are written in the turn itself.
5. **A thread can start runs.** A run is work that leaves the agent's context and returns with a
   result: an `investigation` (a background subagent that reads), a `consolidation` (see 7), a `plan` (`junji begin` and
   `junji plan`) or an `execution` (yokai, steered as in driver ADR-0082). The agent starts
   investigations on its own and says so. It proposes a plan or an execution in one question and
   starts on a yes; the yes for a plan does not cover its execution.
6. **One git worktree per plan or execution run**, at `.baku/<session id>/worktrees/<run>/` on
   branch `baku/<thread>-<run>`. Junji holds one effort per checkout (`.koi/run/`), so a worktree per
   run is what lets several plans exist in one repository, and the user's checkout stays untouched.
   Baku pushes nothing and removes no worktree.
7. **Consolidation is a run.** A background subagent compares the notes with the transcript and
   proposes corrections, merges and removals in one file; the agent applies them, because two
   writers on one file lose facts. It searches the transcript for the terms of the threads in its
   scope and never reads it whole. It is the most expensive run, so it starts on request or when
   the notes contradict the conversation, and is offered before a harvest that follows a compaction.
8. **Returns go to a queue.** A returning run updates its row and its thread, and each decision it
   needs becomes a row in the pending table. The agent mentions it in one line and stays on the
   user's subject. `junji grill` never runs inside a run, because it needs a person.
9. **Harvest on request.** `/baku harvest` writes one self-contained brief per ripe thread, in the
   session folder. The brief is the source document a plan run gives to `junji plan`.
10. **The prose follows getkoi's language skills.** The agent detects the user's language and
   reads `voice/pt-br.md` or `voice/en-us.md`, which holds baku's own terms and notice format and
   points at the installed `pt-br` or `en-us` skill. Those skills set
   `disable-model-invocation`, so the agent reads their `SKILL.md` by path instead of invoking
   them, and works without them when they are not installed.
11. **`koi baku` reads, the skill writes.** `koi baku list`, `show` (`--all` adds the archive), `thread` and `brief` print what
   the session folders of the nearest `.baku/` (the current directory's, or one above) hold,
   topics included, as text or `--json`, for a person outside an agent session. The command
   never writes, so a session works without koi installed (`crates/koi/src/baku.rs`).
12. **`koi setup` installs baku with the optional skills.** It is in `koi-skills.tar.gz`, in the
    Claude Code marketplace as the plugin `baku`, and in the Codex plugin. Yokai's first-run hint
    does not mention it.

## Consequences

- The full behaviour is guaranteed in Claude Code, where the skill body receives the session id and
  the front matter can declare hooks. In other agents the skill works by the write-every-turn rule
  alone and uses the newest folder in `.baku/`.
- Token cost is a design constraint. Entering costs the skill body, one voice file and the
  language skill, which is the largest of the three (about 20 KB for `pt-br`) and is read again
  after a compaction; a note costs
  one short shell append; `references/runs.md` is read once per session; a subagent is used only
  when the reading is larger than what it costs to start one.
- Skill hooks last until `/clear` or a resume. After a resume, `/baku` must be invoked again to
  restore them; the skill says so.
- A run lives only while the session is open. A run whose subagent is gone is marked `interrupted`
  on the next `/baku`; its committed work stays in the worktree.
- `INDEX.md` and `ARCHIVE.md` are parsed by `koi baku`. Their `##` headings and column order are a
  format shared by the templates in `skills/baku/templates/` and the parser; a test reads both.
- What is written follows the findings in Anthropic's
  [Components of agent memory](https://www.anthropic.com/research/components-of-agent-memory):
  a transcript under the notes, notes chosen by judgment instead of a fixed rule, provenance on each
  note, a background pass that corrects them, and a small always-loaded layer.
- `--no-helper-skill` in `koi setup` now skips both optional skills, and the wizard's choice is
  named "optional skills".
- Session folders hold conversation content in plain files inside the project. Nothing sends
  them anywhere. They live as long as the directory: a session started in a disposable git
  worktree goes when the worktree is removed, and the skill says so on activation.
- `koi baku` sees one directory's sessions. A list across every project no longer exists.
