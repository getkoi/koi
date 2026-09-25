# Sensor policy

Translate the prepared verification bar into thin wrappers around real checks.
Do not turn every sentence in CONTEXT into an executable assertion.

## Establish coverage

Read the verification bar, repository instructions, CI workflows, package scripts,
tool configuration and existing tests/sensors. For each proposed sensor report:
its source file and command, the requirement it covers, working directory,
prerequisites, and why it is new, retained or changed. Reference real files;
do not claim a command exists without inspecting it. Include a source comment in
new scripts so provenance survives the proposal.

Separate product verification from setup, environment prerequisites, manual
acceptance and workflow policies. A commit convention is normally enforced by
commit review or an existing commit-range check; it is not permission to validate
all historical commits or fail an unborn repository. Human approval requirements
remain human gates. List such exclusions explicitly.

If a required check does not exist, report the coverage gap and propose the missing
check as separate work. Do not invent grep/regex checks, inline test programs,
always-pass scripts, or new acceptance criteria just to finish setup. Required
coverage gaps block saving a complete gate. Existing tests that fail are not gaps.

## Script contract

One concern per visible `.sh` file in `.koi/sensors/`, usually `NN-concern.sh`.
Yokai runs scripts with the repository root as their working directory. Rely on
that cwd; explicitly `cd path/to/subproject` only for a subproject. Never derive
the root from `$0`, `BASH_SOURCE` or the script directory: temporary smoke copies
live at a different depth from saved sensors. For example, wrap an established
`package.json` test command as:

```bash
#!/usr/bin/env bash
set -euo pipefail
# Source: package.json scripts.test; covers unit tests.
exec npm test
```

Use bash with
`set -euo pipefail`; preserve the underlying command's exit status. Prefer the
project's package-manager/CI command over rebuilding its logic in shell.

Use syntax supported by the selected execution environment. Host macOS may have
Bash 3.2: avoid `${value,,}`, associative arrays and `mapfile` unless a newer Bash
is an explicit verified prerequisite. `bash -n` alone cannot prove portability.
Use the configured sandbox's toolchain when enabled, not the host's tools.

Checks must not install dependencies, fetch advisory databases, run formatters in
write mode, update snapshots/lockfiles, change settings, commit or push. Keep setup
in environment preparation. Quote paths. Do not add a clean-tree sensor: temporary
onboarding files and implementation work legitimately make the tree dirty.

## Repair and review

Keep legitimate failing checks. A replacement/removal must identify a concrete
wrong scope, duplicate, obsolete requirement or script defect, with a reason.
Failure alone never justifies weakening a check. Omitted scripts are retained;
removals are explicit, separately visible and require human approval.

For existing scripts, interactive `yokai sensors` also offers direct review without
an agent proposal. The human confirms command sources, coverage and prerequisites
from the displayed bar and scripts. Missing metadata alone is no reason to
regenerate sensors. The same smoke and final approval steps apply.

Review exact proposed commands and removals before execution. Smoke-run temporary
copies of every proposed check in the selected environment before saving; report
results individually, even after a failure. Distinguish script defects (shell
errors, wrong cwd, unavailable commands) from a correctly executed check reporting
a product failure. Fix defects through a new reviewed proposal. Preserve product
failures and their output; the human may approve such a gate but readiness remains
red. No sensor or review metadata is saved when either review is declined.
