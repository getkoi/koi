Phase {{phase_id}}'s Build loop did NOT converge. Its verification gate is still red. The loop's own notes are in {{feedback}}.

You are TRIAGING, not fixing: do NOT edit code, run the build, or change any file. Read {{feedback}} and the relevant source, diagnose *why* the loop stalled, and decide ONE thing: is there concrete evidence that one more bounded Build run, steered by your diagnosis, would converge?

Be conservative: only grant if you can point to a specific, addressable cause (a missing fixture, a wrong assumption the feedback reveals, a step the coder kept skipping). If it's unclear, ambiguous, or looks like a genuine spec/design gap, do NOT grant. A human should look.

If {{feedback}} records a possible secret (a credential in this phase's changes), grant: `guide` tells Build to remove the value and read it from configuration instead. Name the secret by file, line and kind; its value never goes into `diagnosis` or `guide`.

Emit a single-line JSON object and nothing after it:
{"grant": <true|false>, "diagnosis": "<why it stalled, one sentence>", "guide": "<if granting: the concrete steer for the next run; else null>"}
