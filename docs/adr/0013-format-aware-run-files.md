# A run has one plan and one progress file

New Junji runs use BOARD.json and NOTES.md. The ordered tasks carry phase scope and status, and the existing next action is an explicit command string. A project plan can be Markdown or HTML. Per-phase plans and the copied execution method stay Markdown.

For JSON runs a reviewed assessment belongs under the card's yokai key, with model-tier and its existing reason. Setup, the helper, preflight, TUI and execution use the same card. Recovery can reopen a done card and restore /junji next. Unknown card fields survive driver edits. A JSON board plus a Markdown backlog or YAML phase mappings is a conflict to reconcile explicitly.

Legacy Markdown runs continue with their YAML phase mappings and embedded notes. This extends ADRs 0009 and 0012 to cover the JSON layout.
