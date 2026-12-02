# One project plan, a structured board, and separate notes

New runs start with BOARD.json and NOTES.md. Each card keeps the original phase ID, status, title and description. Existing Markdown runs finish in their original format. Plan defaults to Markdown and accepts --html for a single editable HTML document. The coding agent records decisions from chat in that file.

Junji's optional Rust tool and the full method skill ship together under one version tag. Yokai reads the same working files without requiring the CLI. Per-phase runtime information belongs under the card's optional yokai key; Junji preserves it.
