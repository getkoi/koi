Read {{hww}} and follow it through the PLANNING steps only (steps 1–3: load state, phase research, write the phase plan) for phase **{{id}}**, the current card. Write its phase plan to `.koi/run/phases/{{file}}` (per the phase-plan template) with a concrete "Explicitly out" scope list. The file number is the phase number, zero-padded to two digits: P0 → `phase-00-<slug>.md`, not `phase-01`. Write this phase's file only.

Then STOP, with the phase plan as the turn's only change. The driver records the phase's status itself, so run no `koi board move`. Do NOT implement the phase, do NOT edit code, do NOT update BOARD.json, NOTES.md or legacy BACKLOG.md, and do NOT commit — a separate implementation step runs next.{{gated}}

Read approved phase choices from the existing board card or legacy effort YAML. Reviewed phase assessments and gate_review metadata stay as they are during unattended work. Scope changes require interactive assessment before a later launch.
