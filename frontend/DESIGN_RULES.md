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

- Heights come from `--control-h` (32px), `--control-h-sm` (27px) and `--control-h-xs` (24px). Phones use 42, 36 and 32px. Never set a height, padding, radius or font size on one button.
- Buttons side by side use the same size class. A button beside a field takes the field's height automatically.
- An icon-only button needs an `aria-label`.

## Fields, segmented controls and tags

- Wrap a field in `.field` with a `<label>`. Without a visible label, add `aria-label`. A placeholder is not a label.
- Phone fields use 16px text; smaller text makes iOS zoom the page.
- Views inside a window: `aero-tabs` + `aero-tab`. Filters: `segmented` + `stats-filter-pill`. Both are one joined control with one pressed segment, stay on one row and scroll sideways when narrow. Never leave a loose row of pills.
- Search inside a toolbar: `toolbar-search`, the only rounded field.
- Tags: `aero-badge` with `data-tone` (`success`, `warning`, `danger`, `info`) only when the state matters. Without a tone it is plain grey text, which is right for counts and notes.
- Presence and connection: an `orb` beside its word, never a coloured pill.

## Page structure

- The title bar already names the window, so a page never repeats it in a banner. Start with `<WindowToolbar title status tabs>` from `src/components/WindowToolbar.tsx`: views on the left, actions on the right. `status` is one sentence shown in the window's status bar. Pass `titled` only when the heading says something new, such as a clan's name.
- Filters for the list below go in a `scope-bar` directly under the toolbar.
- Toolbars reach the window edges through `--gx` and `--gy`. To change a page's padding, set those two variables, not `padding`.
- Lists, tables and documents sit in a recessed well: `aero-table-wrap`, `list-well` or an `aero-list` of `aero-item-row`. Rows alternate; the selected row is solid blue with white text.
- A list people compare gets `SortHeader` column headings.
- Settings and forms sit in one light group box: `aero-card`. Do not nest boxes or add a coloured bar to one side.
- Title on the left and actions on the right: `split-row`.
- Pop-ups: `aero-modal-backdrop` > `aero-modal`. On phones they sit above the dock.
- Tables: `aero-table` inside `aero-table-wrap`, which scrolls sideways. The window itself never does.

## Text and colour

- Text containers in flex or grid need `min-width: 0`. Names may be cut with an ellipsis; numbers may not.
- Numbers use `font-variant-numeric: tabular-nums`. Text is at least 11px, except dock badges.
- Materials are tokens too: `--bar-*` metal, `--pane`, `--group`, `--well-*`, `--pearl`, `--gel`, `--select`. Do not draw a new gradient for one app.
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

## Phone launcher, dock and item slots

- The phone home screen and the Apps sheet are the same `MobileAppsWindow`: a window with a metal bar, bare icons in a well, a status line. Icons never sit in tiles or boxes.
- The bottom bar is the Dock's glass shelf. Open apps are bare icons with a light under them.
- Low-performance mode and browsers without blur make `--glass`, `--content-glass` and `--pane` opaque and use `--shelf-solid` for the dock. Build surfaces from these tokens; never add a flat surface colour for this mode.
- Item slots are square, sunk wells (`--slot*` tokens). Purple edge = enchanted, blue frame = selected, amount at the bottom right with no pill.
- On phones every toolbar row fills the width. A balance reads label left, number right; buttons in one row share it.
- Data tables take the `stack-table` class and a `data-label` on each cell, so a phone shows each row as a labelled record instead of scrolling sideways.
