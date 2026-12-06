{{policy}}

## This turn

Propose only the Dockerfile needed for the selected {{backend}} environment, image {{image}} and agents {{agents}}. Read the repository instructions, the project manifests and {{context}} in {{repo}}.

This is a read-only proposal: a human reviews it before anything is built. Make no edits, build nothing, run no checks, delegate nothing and commit nothing.

- Include the complete Dockerfile, preserving existing project requirements.
- The Dockerfile is the whole change: no setup hook, no other file edits.

## Output

Return ONLY one JSON object with exactly two string fields: rationale and dockerfile.

Existing Dockerfile:
{{original}}
Environment diagnostic or revision request:
{{feedback}}
