# Constrained MDX authoring

Orihon source is prose plus the generated semantic catalog. It is not executable MDX.

Allowed:

- CommonMark and GFM headings, lists, links, tables, emphasis, and fenced code
- registered PascalCase catalog components
- quoted strings, literal finite numbers, and literal booleans where the catalog allows
- images below `assets/`

Rejected:

- `import`, `export`, JavaScript expressions, spreads, fragments, and dynamic values
- raw HTML, `className`, `style`, and project-defined components
- absolute, parent-relative, remote, or escaping asset paths
- duplicate component IDs and components nested outside declared slots

Use stable, descriptive kebab-case IDs such as `failure-recovery`, not visual or ordinal
names such as `left-card` or `section-3`. Preserve IDs once comments target them.

Run `orihon catalog --format markdown` for the installed catalog and
`orihon check <bundle> --format json` after every source change.
