# Dotto anatomy

Open-box contract for v1. CSS targets these attributes. Hours remap on `html[data-theme]`. Base UI adds `data-open`, `data-pressed`, `data-highlighted`, `data-checked`, `data-unchecked`, `data-disabled`, `data-starting-style`, `data-ending-style`, `data-panel-open`.

## Axes

| Attribute | Values |
|-----------|--------|
| `data-variant` | `default` · `accent` · `ghost` · `outline` · `destructive` |
| `data-status` | `neutral` · `accent` · `jade` · `amber` · `blood` · `plan` · `tool` · `file` · `judge` |
| `data-surface` | `frame` · `notch` |
| `data-size` | `sm` · `md` · `lg` |

`md` / `lg` interactive hits are 44px. `sm` is 36px. Ash is never copy. Jade/amber/blood only on Badge, Alert, Progress.

Links that look like buttons: `<a data-slot="button" …>` — do not wrap `<a>` in Base UI Button.

## Parts

| Component | Slots |
|-----------|--------|
| Button | `button` |
| IconButton | `icon-button` |
| CopyButton | `copy-button` |
| Link | `link` |
| Field | `field`, `field-label`, `field-description`, `field-error` |
| Input | `input` |
| Checkbox | `checkbox` (native, chips) · `checkbox-control` (Base UI) · `checkbox-indicator` (pixel check) |
| Chip | `chip`, `chip-label` |
| Combobox | `combobox`, `combobox-label`, `combobox-input`, `combobox-positioner`, `combobox-popup`, `combobox-list`, `combobox-item`, `combobox-empty`, `combobox-status` |
| Tooltip | `tooltip-trigger`, `tooltip-positioner`, `tooltip-popup` |
| Drawer | `drawer-trigger`, `drawer-backdrop`, `drawer-viewport`, `drawer-popup`, `drawer-title`, `drawer-description`, `drawer-close` |
| ScrollArea | `scroll-area`, `scroll-area-viewport`, `scroll-area-scrollbar`, `scroll-area-thumb` |
| Collapsible | `collapsible`, `collapsible-trigger`, `collapsible-panel` |
| Separator | `separator` |
| Breadcrumb | `breadcrumb`, `breadcrumb-list`, `breadcrumb-item`, `breadcrumb-link`, `breadcrumb-current` |
| NavLink | `nav-link` |
| Toc | `toc`, `toc-title`, `toc-list`, `toc-link` |
| PrevNext | `prev-next`, `prev-next-link`, `prev-next-kicker`, `prev-next-title` |
| Panel | `panel` |
| Badge | `badge` |
| Alert | `alert` |
| Kbd | `kbd` |
| CodeBlock | `code-block` + nested `copy-button` |
| Table | `table` |
| Prose | `prose` |
| Mermaid | `mermaid`, `mermaid-error` |

## A11y

- Body: bone or fog on void/obsidian. Fog on charcoal fails AA on asa — mermaid labels and default badges use bone.
- Interactive chrome (buttons, chips, fields, badges, panels, code frames) shares the same 2px `--btn-line` and single-step pixel corner. Hairline `--line` / `--line-2` stay atmospheric.
- Do not `filter: drop-shadow` text-bearing or translucent chrome: it ghosts the label. Copy sits on an opaque charcoal plate, never transparent over code or mermaid.
- Links as buttons (`<a data-slot="button">`) keep `--btn-fg`; `a { color: inherit }` lives in `@layer base` so it cannot override slot color on landings.
- Accent hover uses `--accent-btn-hover` (darker than `--accent-core` on hiru) so accent-btn-fg stays AA.
- Destructive fill is blood mixed toward black so white label hits 4.5:1 on dark hours.
- Focus: 2px accent outline, offset 2, outside the clip.
- `prefers-reduced-motion: reduce` kills drawer/collapsible transitions and notch dither.
- Combobox is the docs search listbox. `/` focuses the visible `combobox-input`.
