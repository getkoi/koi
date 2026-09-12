# Orihon workflow

## Start or reopen

From the project root:

```bash
orihon init
orihon new <id> --archetype <archetype> --title "<title>"
orihon check .koi/orihon/artifacts/drafts/<id> --format json
orihon open <id>
```

If the ID already exists, reopen its files. Never replace the bundle.

`orihon ignore` displays the exact `.gitignore` addition. Apply it only after the
user confirms. Drafts remain under `.koi/orihon/artifacts/drafts/`.

## Review

Reader comments and answers stay in browser memory until **Send batch**. Submission
creates one `batch_submitted` line in `feedback.jsonl`.

```bash
orihon feedback <id> --since <seq> --format jsonl
orihon feedback <id> --since <seq> --wait 15s
orihon watch <id> --since <seq>
```

Use `feedback` by default. Use bounded waiting only when the user asks. Reread source
before editing because a person may have changed it directly.

After an edit:

```bash
orihon check .koi/orihon/artifacts/drafts/<id> --format json
```

To answer a submitted comment in the artifact thread (visible as **Agent** next to **You**):

```bash
orihon reply <id> --to <feedback_id> --body "The concrete answer."
```

The open reader reloads valid source. Invalid saves display diagnostics while retaining
the last valid render.

Open the catalog gallery with `orihon catalog --open`.

The open reader reloads valid source. Invalid saves display diagnostics while retaining
the last valid render.

## Finish

Stop a local reader with `orihon stop <id>`. To preserve a draft, ask for a normal
project directory, then run:

```bash
orihon promote <id> --destination <directory>
```

Promotion moves the complete bundle and never overwrites an existing destination.
