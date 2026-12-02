# Dispatch progress operations by the run's board format

The supervisor reads BOARD.json when present. The JSON adapter locks and replaces the board atomically when recording act status, saving reviewed assessments, or reopening a completed phase. Seal owns the verified outcome and notes. On recovery the driver reopens only the named done card and restores the next action in the same write.

Existing Markdown efforts use the original heading parser and YAML assessment storage. See framework ADR-0013.
