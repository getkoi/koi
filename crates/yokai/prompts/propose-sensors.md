{{policy}}

## This turn

Propose the sensor scripts for the verification bar below. Read {{context}} and {{method}}, the repository instructions and the existing checks in {{repo}}. Respect standing directives and human gates.

This is a read-only proposal: a human reviews it before anything is saved or run. Make no writes, run no checks, delegate nothing and commit nothing.

- Include every retained script; a script you leave out is kept as it is.
- Keep genuine failing checks: a failure is a result, not a reason to remove a check.
- `source` names the actual file and command the check comes from.
- Selected environment: {{backend}}, sandbox={{sandbox}}, image={{image}}.

## Output

Return ONLY one JSON object with exactly the fields and types in the example below. rationale, content, source, covers and each removal reason are strings. prerequisites, gaps and exclusions are arrays of strings, not objects. Use empty arrays/maps when there are no entries. Replace every example value with repository-backed evidence; the placeholder script and removal are shapes, not content.

Response format example:
{{example}}

Verification bar:
{{bar}}
Original scripts:
{{original}}
Current proposal:
{{proposal}}
Human revision request:
{{feedback}}
