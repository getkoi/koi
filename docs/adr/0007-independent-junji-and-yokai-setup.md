# Independent Junji method and Yokai setup

Status: accepted. Amends framework ADR-0004/0005 and supersedes driver ADR-0015/0032.

Amended by [ADR-0014](0014-one-repository.md): the method skill's source is `skills/junji/` in this
repository again, not getkoi/junji. Amended by [ADR-0015](0015-koi-cli.md): there is now a `koi`
executable that installs the skills and Yokai, diagnoses installs and moves board cards; it does not
prepare projects, and "without an executable" / "no replacement installer" below no longer hold.

Preparation and receipt details below are amended by [0008](0008-reviewed-sensors-and-phase-assessments.md).
A reviewed phase mapping is tier and reason only ([0012](0012-assessment-tier-and-reason-only.md)).
Koi is the product umbrella and the public `.koi/` convention, without an executable. Junji is a
standalone free method skill: it creates its working documents and defines runnable verification
commands. Yokai owns installation, setup, diagnostics and executable gate preparation. This removes
runtime choices from ordinary method work while retaining a repository-file handoff that works
without either an installed skill on the execution machine or private driver source code.

## Shared contract

Junji owns `.koi/run/CONTEXT.md`, `METHOD.md`, `BACKLOG.md`, plans and phase artifacts. Verification
commands, dependency order, human gates, standing directives and commits remain binding. Sensor
scripts and strategy/model-tier annotations are optional for Junji. Fresh headings contain status,
phase ID and title, with optional `[gated]`; legacy annotations and customized documents remain usable.
Yokai changes progress without injecting runtime tags. It requires prepared files and accepts no raw goal.

Reusable Yokai preferences live in `.koi/yokai.yml`, including the nested sandbox declaration.
`.koi/run/yokai.yml` is an optional differences file, including phase strategy/tier overrides.
Precedence is defaults → durable → effort → explicit launch flags. Maps inherit recursively; lists
replace; explicit null resets a field to its built-in default. Missing and unreadable are different.
Consolidation deletes all of `.koi/run/`, including overrides, accounting, sessions and recovery.
Durable settings, scripts, gate review and `.koi/Dockerfile.sandbox` survive.

## Reviewed executable gate

Interactive Yokai proposes atomic sensors through its configured connector, in a read-only agent
turn. It presents the exact bar and scripts before writing, validates shell syntax, records the
reviewed inputs in `.koi/gate-review.yml`, checks readiness and offers to start. Existing omitted
sensors remain. Replaced scripts retain recovery copies. A valid check failing is a result to report,
not permission to weaken it. Changed verification text or sensor content invalidates review.
Headless/noninteractive startup and sandbox re-entry never launch onboarding or write setup defaults.
Configuring settings or reviewing sensors does not approve gated actions; `--allow-gated` is explicit
run authorization and never overrides standing directives.

## Migration and distribution

`yokai migrate` merges legacy `.koi/run/config.yml` and `.koi/sandbox.yml` into durable settings,
keeping original bytes in `.yml.legacy` copies. It validates before writing, reports field conflicts,
and requires reconciliation or an explicit `--prefer legacy|new`. Retrying after interruption is safe;
a different backup is never overwritten. Wizard edits preserve unexposed settings. Migration never
regenerates the active effort, copied method, backlog, plans or sensors.

There is no Koi compatibility wrapper, generic bootstrap/configuration layer, or replacement installer.
The method skill's source repository is [getkoi/junji](https://github.com/getkoi/junji)
([ADR-0011](0011-junji-repository.md)). Licensing and paid Yokai distribution remain follow-ups (#29), as do
external Yokai APIs (#57). Existing method copies are upgraded by reviewed template merges, never by
re-running begin over customizations. See [migration and settings](../yokai-settings.md).
