# Interface rules

Short rules for every Oasis Aero window. `DESIGN.md` holds the full visual reasoning; this file says what to use so apps stay alike. Tokens live in `src/index.css`, shared classes in the "Shared design system" section of `src/assets/App.css`.

## Buttons

| Role | Class |
| --- | --- |
| Main action, one per group | `btn btn-primary` |
| Ordinary action | `btn` or `btn btn-secondary` |
| Low-emphasis action | `btn btn-quiet` / `btn btn-ghost` |
| Compact action in a row or card header | add `btn-sm` |
| Smallest action, inside a note or alert | add `btn-xs` |
| Action that reads as a link | `btn-link` |

- Heights come from `--control-h` (38px), `--control-h-sm` (32px) and `--control-h-xs` (26px). Phones use 42, 36 and 32px. Never set a height, padding, radius or font size on one button.
- Buttons side by side use the same size class. A button beside a field takes the field's height automatically.
- An icon-only button needs an `aria-label`.

## Fields, tabs and pills

- Wrap a field in `.field` with a `<label>`. Without a visible label, add `aria-label`. A placeholder is not a label.
- Phone fields use 16px text; smaller text makes iOS zoom the page.
- Views inside a window: `aero-tabs` + `aero-tab`. Filters: `stats-filter-pill`. Both stay on one row and scroll sideways when narrow.
- Short states and tags: `aero-badge` with `data-tone` (`success`, `warning`, `danger`, `info`).

## Page structure

- Start a page with `<PageHero icon title subtitle actions>` from `src/components/PageHero.tsx`.
- Group content in `aero-card`. Do not nest cards or add a coloured bar to one side.
- Title on the left and actions on the right: `split-row`.
- Pop-ups: `aero-modal-backdrop` > `aero-modal`. On phones they sit above the dock.
- Tables: `aero-table` inside `aero-table-wrap`, which scrolls sideways. The window itself never does.

## Text and colour

- Text containers in flex or grid need `min-width: 0`. Names may be cut with an ellipsis; numbers may not.
- Numbers use `font-variant-numeric: tabular-nums`. Text is at least 11px, except dock badges.
- Use colour tokens only (`--text`, `--muted`, `--link`, `--success`, `--warning`, `--danger` and their `-bg` pairs), so Light and Dark both work. Normal text needs 4.5:1 contrast.
- Every string exists in RU and EN. Icons are sourced files, never emoji.
- Show Minecraft names through `displayPlayerName`.

## CSS order

`App.css` has three parts, in this order:

1. Desktop styles, then the shared design system.
2. "Responsive rules": all width rules, widest first. Use `@container` for window content and `@media (max-width: 760px)` only for the shell.
3. Capability fallbacks: no `backdrop-filter`, forced colours, reduced motion.

A width rule placed earlier loses to the desktop rule it should replace. `tests/designRules.test.ts` fails when that happens.

## Before finishing a change

Look at it in RU and EN, Light and Dark, at 1440px and 390px. Then run `npm run build`, `npm run lint` and `npm test`.
