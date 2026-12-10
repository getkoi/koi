# Runs

A run is work that starts from a thread, leaves your context and comes back with a result. Every
run has one row in the Runs table of `INDEX.md` from the moment it starts.

## The row

- **id**: `r1`, `r2`, … in the order runs start.
- **kind**: `investigation`, `consolidation`, `plan` or `execution`.
- **state**: `running`, `waiting` (on a pending decision), `done`, `failed` or `interrupted`
  (the session ended or the subagent is gone before it reported).
- **thread**, **repository** (a path, or `—`), **branch** (or `—`), **result** (one line, written
  when the run returns).

A plan or execution run works in `worktrees/<id>/` inside the session folder (`.baku/` ignores
itself in git, so the worktree does not show in the repository around it), on the branch
`baku/<thread>-<id>`. An execution run reuses the worktree and branch of the plan it executes
and names that plan in its result column until it returns.

## Starting any run

1. Add the row with state `running`, and a log line to the thread.
2. Start a **background** subagent with a brief that stands alone: the goal, the paths to read,
   what you already know and have ruled out, what to return, and the rule that it writes only
   where this file allows. The subagent has none of your conversation.
3. Put the run in the notice and return to the conversation. Wait for the subagent's report;
   state nothing about a run that has not reported.

## Investigation

Start one when the reading is more than a few files or one long document: a repository, a wide
search, a comparison of options. A subagent costs tens of thousands of tokens of its own, so
read one or two short files yourself. No question to the user is needed.

The subagent reads and researches. It may write one file, `threads/<thread>.<id>.md`, when its
findings are longer than a screen. Ask it to return a conclusion of at most 300 words with
paths and line references, and to mark each claim as confirmed or inferred.

## Consolidation

Notes written in the middle of a conversation go wrong: a guess recorded as a fact, two topics
for one idea, a topic nobody returned to. A consolidation run finds this by comparing the notes
with the transcript. Start one when the user asks to tidy or when you catch the notes
contradicting the conversation. Before a harvest in a session that was compacted, offer one in
a sentence and let the user decide: it is the most expensive run. Its thread column is `—`.

The subagent reads `INDEX.md`, the thread files in its scope (the threads about to be
harvested, or the ones you name) and their topics' lines in `MEMORY.md`. It **searches** the transcript for each thread's
terms (`grep`, then the lines around a hit) and never reads it whole, since a transcript is
hundreds of thousands of tokens. It edits no session file: two writers on one file lose facts. It writes its
proposals to `consolidation.<id>.md` in the session folder and returns a summary of at most 200
words. Ask it for, each with the transcript passage that supports it:

- notes that contradict what was said, and the correction;
- notes marked `(inferred)` that the conversation later confirmed or refuted;
- ideas, decisions and open questions the notes missed;
- topics or threads that are one idea and should merge, and topics that died.

When it returns, apply the proposals you agree with yourself, as appended lines and one rewrite
of each affected "where it stands", tell the user in two lines what
changed, and move to `ARCHIVE.md` every harvested thread whose runs have all ended, with those
runs' rows. A proposal that changes a decision of the user becomes a pending row instead.

## Plan

A plan run creates a branch and commits in a repository, so it starts on the user's yes to one
question that names the thread, the repository and what will happen.

Before asking, check: the thread has a brief (harvest it first), the repository is a git
checkout, and the junji skill and `koi` are installed. Say what is missing instead of asking.

On a yes:

1. `git -C <repository> worktree add <session folder>/worktrees/<id> -b baku/<thread>-<id>`.
2. Start the subagent in that worktree. Tell it to run `junji begin`, then `junji plan` with
   `briefs/<thread>.md` as the source document, and to commit the result. Tell it that every
   question the method asks a person comes back to you as a question, unanswered, and that
   `junji grill` is yours to run with the user, never its own.
3. When it reports, record the result, set the state to `done` or `waiting`, and add one
   pending row per question it brought back.

## Execution

An execution run writes code. Propose it only after the user has seen the plan of the run it
executes, in a separate question; the yes for the plan does not cover it.

Before asking, check that `yokai` is installed and that `yokai doctor` passes in the worktree.

On a yes, start the subagent in the plan's worktree and tell it to follow the yokai skill's
steer operation (`yokai guidance steer` prints it): launch `yokai --json` there, wait for it to
exit, read the result record and act on the halt code. Tell it that a halt which needs a person
(`gated`, `gate-review-required`, `login-required`, `budget`, `refusal`) ends its work: it
reports the halt code, the reason and the phase to you. That halt becomes a pending row and the
run goes to `waiting`.

## When a run returns

1. Rewrite the run's row: state and a one-line result.
2. Append a dated log line to the thread with what was found or built, and rewrite the thread's
   "where it stands" only when the result changes its state or direction.
3. Add one row to the Pending table for each decision the run needs from the user.
4. Put the return in the notice of the reply you are writing. Stay on the user's subject.

Write what a run found with its mark: `(checked: r3)` for what the run confirmed, `(inferred)`
for what it only supposed.

## The pending queue

Each pending row has an id (`p1`, `p2`, …), the run, the thread and the decision as a question.
When the user opens the queue, take the oldest row first, ask it as one question with options,
act on the answer (send it to the run's subagent, or start the next run), and remove the row.
A run in `waiting` returns to `running` when its last pending row is answered.

## After compaction, a resume or a new `/baku`

For each run in state `running`: if you are still waiting on its subagent, leave it. Otherwise
set it to `interrupted`, and for a plan or execution run look at what its worktree holds
(`git -C <worktree> log --oneline -5`, `koi board status` there) and write that into the result
column. Tell the user which runs were interrupted and offer to start each again as a new run in
the same worktree.

A run lives only while this session is open. Committed work stays in the worktree and on its
branch after the session ends. Baku pushes nothing and removes no worktree; the user does both.
