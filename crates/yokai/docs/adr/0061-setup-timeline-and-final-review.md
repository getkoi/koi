# Setup timeline and final review

Status: accepted. Amends startup and setup interaction in ADR-0058/0059/0060.

Setup now ends with an explicit **Start run**, **Back**, or **Save and exit** choice. Completing
preparation is not an instruction to execute. This applies to every preparation visit, including
bare startup that needs preparation. Later bare launches of already prepared projects still execute
directly; they do not add a new approval. `--detail` remains accepted for compatibility.

A vertical timeline separates the inspected step from the active job. Visiting earlier steps keeps
drafts and does not rerun work. Jobs continue while inspected; editing cancels and awaits the job
before opening the selected step. Results remain owned by their originating step. Changed checks
and phase choices require review; environment edits retain commands but invalidate smoke evidence.

Configuration first asks **One model** or **Use tiers**. Tiers opens the four bands directly; Details
holds other settings. `model_mode: single|tiers` remembers that presentation choice without replacing
candidate-list execution semantics. Existing settings infer a choice from their bands. Arrow keys,
clicks, and existing field shortcuts share dispatch; text entry retains normal characters.

Quiet jobs redraw on a bounded clock with a small Kitsune, elapsed time, and task-specific messages.
Detailed output stays available under Details. Reduced-motion mode uses a static mark and updates
status text. Idle screens stop redrawing. The timeline ends with a summary linked to each step;
readiness alone never releases execution after setup.

## Workspace refinement

Review panels use the available terminal height. Wide tier configuration uses selectable cards;
the inspector and Output own separate scroll positions and scrollbar hit targets. F6 switches the
keyboard scroll target. The running cockpit emphasizes live activity beside a compact phase list,
with connected Plan/Build/Seal cards on spacious terminals. Activity labels name observed events,
not an inferred tool lifecycle. Sessions supports independent history scrolling and recorded-turn
inspection. Deliverables label verification separately from commit existence.

The cockpit exposes Setup only while stopped. The supervisor's existing preparation handoff remains
phase-boundary-safe; live execution does not advertise or accept the setup shortcut.
