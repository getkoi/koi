# 0065 — A closed stdout pipe stops a headless run

Status: accepted. Amended by [0071](0071-graceful-abort.md): a live agent turn is first
cancelled with `session/cancel` and given a bounded wait before the run is dropped.

## Decision

When the reader of headless stdout goes away (`yokai --headless | head`, a log
viewer that quits, a CI step that stops reading), Yokai stops printing, **stops the
run**, and exits with status `141` (128 + SIGPIPE) and no message.

Stopping means dropping the in-flight run future, the same path the cockpit's quit
takes: the agent turn and any sensor child are spawned with `kill_on_drop`, so they
die with it. Nothing on disk is rolled back; the next launch picks the phase up
through the usual recovery, as after any interrupted run.

Yokai notices the closed pipe on its next write, so a turn that prints nothing can
run a little longer before it is stopped. Halts and stops keep going to stderr; a
closed stderr is ignored rather than fatal. Other stdout write errors fail the run.

## Why

Rust ignores SIGPIPE, so `println!` panicked with "failed printing to stdout: Broken
pipe" and left a backtrace in place of an exit code.

Keeping the run going detached was rejected. Nobody can see the output any more, so
an agent would keep spending money unobserved; the caller asked for a pipe, not for
`nohup`. Runs that should outlive their reader redirect to a file
(`nohup yokai --headless > yokai.log 2>&1 &`), which never closes.

`141` matches what a shell reports for a C tool killed by the same closed pipe, so
`set -o pipefail` scripts see a distinct, conventional code instead of `0` (the run
did not finish) or `2` (there was no halt). Exiting through the default SIGPIPE
action was rejected because it would skip dropping the agent child.
