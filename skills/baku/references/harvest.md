# Harvest

A **brief** turns one ripe thread into a document another agent or person can act on without
this conversation. It is the source document a `plan` run hands to `junji plan`.

1. When the session was compacted since these threads were written, offer a consolidation run
   scoped to them and wait for the user's answer: a brief built on a wrong note carries the
   error into a plan, and the run is expensive. In a session that was never compacted, your
   context still holds the conversation, so check the notes against it yourself.
2. Pick the threads: the ones the user named, else every thread in state `ripe`. For a thread
   that is still `open`, say what is missing and ask whether to harvest it anyway. A topic the
   user names that has no thread yet gets its thread first.
3. For each thread, read `threads/<id>.md` and the `#session` lines of `MEMORY.md`
   (`grep '#session' MEMORY.md`), then
   write `briefs/<id>.md` from [the brief template](../templates/brief.md). Write it for a
   reader who has none of this conversation: full paths, the reasons behind decisions, every
   open question named. Keep each note's mark (`(user)`, `(checked: …)`, `(inferred)`), so the
   reader knows what was decided, what was verified and what is still a guess.
4. Set the thread's state to `harvested`, add a log line to the thread, and move its row to
   `ARCHIVE.md`, with the rows of its runs, once none of them is `running` or `waiting`.
5. Tell the user where each brief is and what it can become: a `plan` run, an issue, a
   document. Start nothing; a `plan` run is proposed as its own question.

Done when every chosen thread has a brief in which each section of the template is filled or
marked "none", every statement in it carries its mark, and its row says `harvested`.
