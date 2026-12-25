---
name: Oasis Aero
description: An old Mac desktop with Frutiger Aero glass over the supplied Asadal landscape.
colors:
  text: "#173c50"
  muted: "#355467"
  link: "#09658f"
  surface: "#f8fcff"
  surface-soft: "#eaf3f8"
  field: "#fff"
  line: "#bfd2df"
  frame: "#b5d3df"
  chrome-top: "rgb(247 253 255 / 72%)"
  chrome-bottom: "rgb(162 208 230 / 35%)"
  glass: "rgb(243 250 255 / 75%)"
  workspace-glass: "rgb(235 247 255 / 25%)"
  content-glass: "rgb(248 252 255 / 88%)"
  panel-glass: "rgb(244 251 255 / 70%)"
  glass-edge: "rgb(255 255 255 / 72%)"
  reflection: "rgb(255 255 255 / 44%)"
  primary-top: "#1875a4"
  primary-bottom: "#086699"
  primary-edge: "#075c8b"
  primary-text: "#fff"
  success: "#247141"
  success-bg: "#e4f4e6"
  danger: "#a9342b"
  danger-bg: "#fff0e9"
  focus: "#006da6"
  backdrop: "#9dcbdc"
  dark-text: "#e4f4fb"
  dark-muted: "#a6c3d2"
  dark-link: "#86d7fb"
  dark-surface: "#172d3c"
  dark-surface-soft: "#1d3849"
  dark-field: "#102534"
  dark-line: "#3d5a6c"
  dark-frame: "#466477"
  dark-chrome-top: "rgb(107 149 174 / 48%)"
  dark-chrome-bottom: "rgb(15 39 59 / 28%)"
  dark-glass: "rgb(12 35 53 / 78%)"
  dark-workspace-glass: "rgb(12 31 48 / 24%)"
  dark-content-glass: "rgb(14 34 51 / 90%)"
  dark-panel-glass: "rgb(38 65 84 / 54%)"
  dark-glass-edge: "rgb(185 226 255 / 28%)"
  dark-reflection: "rgb(205 238 255 / 12%)"
  dark-primary-top: "#1875a4"
  dark-primary-bottom: "#13658e"
  dark-primary-edge: "#56b9df"
  dark-primary-text: "#fff"
  dark-success: "#9ee4ad"
  dark-success-bg: "#1a4235"
  dark-danger: "#ffb4a2"
  dark-danger-bg: "#492e30"
  dark-focus: "#7bdcff"
  dark-backdrop: "#071521"
typography:
  display:
    fontFamily: "'Open Sans', 'Segoe UI', sans-serif"
    fontSize: "24px"
    fontWeight: 400
    lineHeight: 1.25
    letterSpacing: "-.5px"
  headline:
    fontFamily: "'Open Sans', 'Segoe UI', sans-serif"
    fontSize: "29px"
    fontWeight: 400
    lineHeight: 1.25
    letterSpacing: "-.7px"
  title:
    fontFamily: "'Open Sans', 'Segoe UI', sans-serif"
    fontSize: "16px"
    fontWeight: 600
    letterSpacing: "-.2px"
  body:
    fontFamily: "'Open Sans', 'Segoe UI', sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.6
  label:
    fontFamily: "'Open Sans', 'Segoe UI', sans-serif"
    fontSize: "13px"
    fontWeight: 600
  code:
    fontFamily: "'Consolas', monospace"
    fontSize: "clamp(25px, 3vw, 34px)"
    fontWeight: 600
    lineHeight: 1.4
    letterSpacing: "2px"
rounded:
  field: "5px"
  control: "5px"
  avatar: "6px"
  note: "6px"
  claim: "7px"
  table: "3px"
  entry: "8px"
  card: "6px"
  tabs: "5px"
  modal: "10px"
  badge: "3px"
  window: "12px"
  dock: "15px"
spacing:
  button: "5px 15px"
  tab: "3px 13px"
  field: "5px 10px"
  table-cell: "5px 10px"
  note: "13px 16px"
  card: "16px 18px"
  modal: "18px 20px"
  claim: "21px"
  entry: "23px"
  main: "14px 18px 22px"
  settings: "28px"
components:
  button-primary:
    backgroundColor: "var(--gel)"
    textColor: "{colors.primary-text}"
    rounded: "{rounded.control}"
    padding: "{spacing.button}"
  button-secondary:
    textColor: "{colors.text}"
    rounded: "{rounded.control}"
    padding: "{spacing.button}"
  button-danger:
    textColor: "{colors.danger}"
    rounded: "{rounded.control}"
    padding: "{spacing.button}"
  field:
    backgroundColor: "{colors.field}"
    textColor: "{colors.text}"
    rounded: "{rounded.field}"
    padding: "{spacing.field}"
  claim:
    backgroundColor: "linear-gradient(var(--reflection), transparent 55%), var(--panel-glass)"
    rounded: "{rounded.claim}"
    padding: "{spacing.claim}"
  entry:
    backgroundColor: "linear-gradient(110deg, var(--reflection), transparent 60%), var(--panel-glass)"
    rounded: "{rounded.entry}"
    padding: "{spacing.entry}"
  note:
    backgroundColor: "{colors.surface-soft}"
    rounded: "{rounded.note}"
    padding: "{spacing.note}"
  aero-card:
    backgroundColor: "var(--group)"
    textColor: "{colors.text}"
    rounded: "{rounded.card}"
    padding: "{spacing.card}"
  aero-tabs:
    backgroundColor: "var(--pearl)"
    rounded: "{rounded.tabs}"
    padding: "0"
  aero-tab:
    textColor: "{colors.text}"
    rounded: "{rounded.control}"
    padding: "{spacing.tab}"
  aero-tab-active:
    backgroundColor: "var(--gel)"
    textColor: "{colors.primary-text}"
    rounded: "{rounded.control}"
    padding: "{spacing.tab}"
  aero-badge:
    textColor: "{colors.muted}"
    rounded: "{rounded.badge}"
    padding: "0 6px"
  aero-modal:
    backgroundColor: "linear-gradient(130deg, var(--reflection), transparent 45%), var(--content-glass)"
    textColor: "{colors.text}"
    rounded: "{rounded.modal}"
    padding: "{spacing.modal}"
---

# Design System: Oasis Aero

The short working rules for building screens are in `frontend/DESIGN_RULES.md`.

## Window materials

Every window is built from the same five materials, defined as tokens for Light and Dark in `frontend/src/index.css`:

1. **Metal** (`--bar-*`): the title bar runs into one toolbar without a seam; the status bar closes the window.
2. **Pane** (`--pane`): the tinted ground, never white, so wells read as sunk into it.
3. **Well** (`--well-*`): white or smoked, 3px corners, inner shadow, striped rows. Holds lists, tables, news and chat.
4. **Group box** (`--group`): one light bevelled panel for forms and settings. Never nested.
5. **Gel and pearl** (`--gel`, `--pearl`): the main action and pressed segments are blue gel; everything else is pearl.

Windows that do one job borrow a familiar form: Settings is a preferences window with an icon row, Music a player with a display over a playlist, Chat has bubbles beside a source list, Statistics, Leaderboards and Players are sortable lists, Minigames is a game library, and Administration has a source list down its side.

<!-- impeccable:design-map -->
Name: Oasis Aero
Colors: primary: link #09658f; neutral: text #173c50; primary: primary-top #1875a4; primary: primary-bottom #086699; primary: primary-edge #075c8b; primary: primary-text #fff (+46 more in the sidecar)
Fonts: Open Sans (display, headline, title, body, label); Consolas (code)
Spacing: button 5px 15px, tab 3px 13px, field 5px 10px, table-cell 5px 10px, note 13px 16px, card 16px 18px, modal 18px 20px, claim 21px, entry 23px, main 14px 18px 22px, settings 28px
Radius: field 5px, control 5px, avatar 6px, note 6px, claim 7px, table 3px, entry 8px, card 6px, tabs 5px, modal 10px, badge 3px, window 12px, dock 15px
North Star: "Old Mac desktop / Frutiger Aero"
Rules:
- The Semantic Theme Parity Rule. Every component references semantic CSS custom properties from `frontend/src/index.css` or shared helpers in `frontend/src/assets/App.css`, never un-themed light-only hex colors that break contrast or legibility in Dark Aero.
- (+3 more)
Elevation:
- Light Window Shadow: 0 16px 48px rgb(13 49 67 / 24%), 0 2px 6px rgb(13 49 67 / 15%)
- Dark Window Shadow: 0 18px 60px rgb(0 8 18 / 55%), 0 2px 8px rgb(0 8 18 / 35%)
- Group Box: inset 0 1px 0 var(--gloss), 0 1px 0 var(--gloss-soft). No drop shadow inside a window.
- Recessed Well: var(--well-shade), 0 1px 0 var(--gloss-soft)
- Button Bevel: inset 0 1px 0 var(--gloss), 0 1px 1px var(--drop); pressed: inset 0 2px 4px rgb(0 30 50 / 32%)
Don't:
- Don't present wallpaper scenery as a live server preview or invent fake counts, balances, odds, payouts, or unimplemented controls in the browser.
- Don't reintroduce pixel-font, dirt, wood, or Minecraft sprite chrome, raw un-themed Tailwind hex colors, emojis as UI chrome icons, or external username-based avatar URLs.
- Don't invalidate UI guarantees by mutating coin balances client-side without `invalidateServerData('stats')` and server confirmation.
- Don't generate replacement raster icons or audio assets instead of using the sourced Vista, Green Aero, and archive assets.
Map: frontend/src/index.css
Map: frontend/src/assets/App.css
Map: frontend/src/assets/fonts/open-sans.woff2
Map: frontend/src/lib/windowGeometry.ts
Map: frontend/src/lib/theme.ts
Map: frontend/src/assets/icons/SOURCES.md
Map: frontend/src/assets/cursors/SOURCES.md
Map: frontend/src/assets/sounds/SOURCES.md
Full: .impeccable/design-full.md (read a section when you need its detail)
