# Discoverable setup shares the preparation engine

Status: accepted. Amends the entry points in ADR-0056/0057. Flow and Detail follow ADR-0058 as
amended by [ADR-0060](0060-explicit-assessment-review.md).
Final setup review and timeline navigation now follow [ADR-0061](0061-setup-timeline-and-final-review.md).

`yokai setup` opens the same preparation surface as bare `yokai` and the cockpit's Setup control.
An explicit setup visit always offers Start run or Save and exit when ready. Bare startup keeps
Flow's automatic start. A named entry makes configuration discoverable without maintaining a second
setup implementation or restoring the removed `configure`, `sensors`, and `assess` commands.

Setup can save runtime preferences in a new Git repository before Junji prepares its working folder.
It then explains the missing method inputs and points to Junji. Environment builds, sensors,
assessments, and readiness require the method handoff; runtime-only setup creates no method stubs.
Headless startup and sandbox re-entry remain read-only. Starting from setup forwards only launch
options into the sandbox. Cockpit setup still waits for a phase boundary.

The default runtime form exposes agent, model, and environment together. Model discovery uses the
agent's ACP menu, with search, agent default, and custom ID fallbacks. First setup can use one model
for all bands. Existing custom mappings are available in Advanced; replacing custom bands is an
explicitly labeled runtime edit. The form shows draft values, with lowercase and uppercase shortcuts,
clicks, and focused controls sharing the same behavior.

Sensor and assessment review use selectable compact rows with a full inspector. Sources, coverage,
prerequisites, exact scripts, changes, removal reasons, gaps, and results remain inspectable. Wide
terminals place the inspector beside the list; compact terminals stack it below. Setup and cockpit
share focus and action styles, including reverse video for the terminal palette. Approval, smoke
reuse, cancellation, and environment-bound review keep their existing contracts.
