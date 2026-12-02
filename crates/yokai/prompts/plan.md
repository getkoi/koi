Read {{hww}} and follow it through the PLANNING steps only (steps 1–3): load state, pick **{{id}}** (the current `[planning]` or first `[todo]` heading), phase-research it, and write its phase plan to `.koi/run/phases/{{file}}` (per the phase-plan template) with a concrete "Explicitly out" scope list. NN is the heading number, zero-padded to two digits: P0 → `phase-00-<slug>.md`, not `phase-01`. Do not write the next phase's file.

Then STOP. Do NOT implement the phase, do NOT edit code, do NOT update BOARD.json, NOTES.md or legacy BACKLOG.md, and do NOT commit — a separate implementation step runs next.{{gated}}

Read approved phase choices from the existing board card or legacy effort YAML. Do not edit or refresh reviewed phase assessments or gate_review metadata during unattended work. Scope changes require interactive assessment before a later launch.
