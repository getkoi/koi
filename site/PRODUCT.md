# Koi website

The site helps a developer hand a change to coding agents and leave it running. You decide what changes and how to prove it works. Koi runs the phases on its own, checks each one, and only calls you in when it needs a decision or when the delivery is ready for you to try. The first visit should end with one verified phase in a real repository and the rest running on its own.

## Product

Koi is the project name and the shared `.koi/` convention. Junji is the standalone method skill. Its plan, decisions, verification commands, and phase board live in the repository. Yokai optionally runs prepared phases with a configured agent and checks the outcome on disk.

The method travels with the repository, and that is what lets a run continue unattended across many sessions and agents. Junji's `goal` verb runs the phases inside the user's agent chat. Yokai runs them in a terminal, on a server or in CI, with a judge, recovery and a cost ceiling, and supports the agents its connector implements. A project can start with Junji and add the driver when it needs one. Preserve dependency order, verification requirements, standing instructions, and human approvals. Consolidation removes the run folder after acceptance.

## Public site

The landing page introduces the method through one example. The manual covers Koi, Junji, Yokai and reusable recipes, and its First run topic leads to a first verified phase. Stories retain the author's experiences and illustrations. The pricing page says Koi is free forever and carries the support link; the author's page does not.

Write for Brazilian Portuguese and US English readers. Use a single top bar, short instructions, monochrome Japanese illustrations, and square-edged layouts inspired by the Box theme. The landing starts with the actual repository folder and the files the next agent reads. Use the site’s intrinsic layouts for the top bar, cover, file list, and reading pages. Reader-facing pages and machine-readable documents share their technical sources.

Koi has no notifications. When it needs a person it stops and shows why: a gated phase, a halt with its reason, a HALT in the cockpit, exit code 2 in headless mode, and consolidation, which always needs a person. Say exactly that. Do not promise alerts; users may wire the exit code to their own.

Engineers at VTEX use Koi. Describe their use at that level. Keep source links visible as the system moves to open source.

The visual system (tokens, type, components, motion, diagrams) is in [DESIGN.md](DESIGN.md).
