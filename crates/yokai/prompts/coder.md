You are converging a working tree to pass a set of automated checks.

Read `.koi/run/CONTEXT.md › Skills` for **coder**. Follow Must `SKILL.md` files whose *when* matches this
task. Do not load Available. Distinct from Guides below.

{{guides}}## Task
{{spec}}

## Feedback from previous attempts
A feedback file is maintained at {{feedback}}. Read it FIRST: it lists the checks that failed on earlier attempts, with their output — address every unresolved item on this attempt. If it lists no iterations, this is the first attempt.

Make the necessary code changes now. Do NOT git commit. Do NOT edit the feedback file.

## Credentials
Refer to a secret (token, key, password, credential) by its variable name; its value never goes into a file, commit message or summary. Before ending the turn, check your OWN changes for credentials — tracked changes against HEAD plus the new files you created, nothing else. When `gitleaks` is on PATH, run `gitleaks git --pre-commit --redact --no-banner -v`, then `gitleaks dir --redact --no-banner -v <files>` on only the new files `git ls-files -o --exclude-standard` lists (skip it when there are none); never point it at the whole tree or the history. If a command is unavailable, read the diff yourself. Fix every finding before you finish.

Preserve ordinary BACKLOG headings: update progress without adding strategy or tier tags; keep legacy annotations and user content. Do not change the verification bar, sensor scripts, gate_review metadata or reviewed phase assessments during unattended work. A required bar change must halt for human review, not be silently accepted. Human gates and Standing overrides remain binding. Leave `.koi/run/CONTEXT.md` unchanged unless a locked decision must change; then read that file and replace a span copied from the read. Do not apply a template placeholder or glossary example that the read does not contain.
