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
  table: "7px"
  entry: "8px"
  card: "8px"
  tabs: "8px"
  modal: "10px"
  badge: "12px"
  window: "12px"
  dock: "15px"
spacing:
  button: "8px 17px"
  tab: "5px 14px"
  field: "9px 11px"
  table-cell: "9px 12px"
  note: "13px 16px"
  card: "16px 18px"
  modal: "18px 20px"
  claim: "21px"
  entry: "23px"
  main: "28px 32px 32px"
  settings: "28px"
components:
  button-primary:
    backgroundColor: "linear-gradient(var(--primary-top), #176c98 49%, var(--primary-bottom) 50%, #126b99)"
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
    backgroundColor: "linear-gradient(120deg, var(--reflection), transparent 55%), var(--panel-glass)"
    textColor: "{colors.text}"
    rounded: "{rounded.card}"
    padding: "{spacing.card}"
  aero-tabs:
    backgroundColor: "linear-gradient(var(--chrome-top), var(--chrome-bottom)), var(--panel-glass)"
    rounded: "{rounded.tabs}"
    padding: "4px"
  aero-tab:
    textColor: "{colors.text}"
    rounded: "{rounded.control}"
    padding: "{spacing.tab}"
  aero-tab-active:
    backgroundColor: "linear-gradient(var(--primary-top), #176c98 49%, var(--primary-bottom) 50%, #126b99)"
    textColor: "{colors.primary-text}"
    rounded: "{rounded.control}"
    padding: "{spacing.tab}"
  aero-badge:
    backgroundColor: "{colors.surface-soft}"
    textColor: "{colors.text}"
    rounded: "{rounded.badge}"
    padding: "2px 8px"
  aero-modal:
    backgroundColor: "linear-gradient(130deg, var(--reflection), transparent 45%), var(--content-glass)"
    textColor: "{colors.text}"
    rounded: "{rounded.modal}"
    padding: "{spacing.modal}"
---
# Design System: Oasis Aero

## Overview

**Creative North Star: "Old Mac desktop / Frutiger Aero"**

The website name is **Oasis Aero**. The menu pairs the sourced Search Globe with an Open Sans wordmark, with Aero in semantic link blue. The welcome panel, browser title, and Account footer share the same identity, while Minecraft remains the term for game accounts, inventories, clans, territories, and server telemetry. Bubble rim colors use soft radial patches instead of conic gradients so pointer-driven wallpaper animation never exposes hard axis seams.

The portal operates as a translucent desktop environment: a pearl menu bar, a bottom dock, twelve independent glass windows (**Account**, **Global Statistics**, **Player Controls**, **Minigames**, **Marketplace**, **Chat**, **Live Map**, **Leaderboards**, **Clans**, **Reports**, **Admin**, and **Settings**), and a dock-side animated music player. Aqua traffic lights and reflective blue controls ground the old Mac window silhouette inside the user-approved Frutiger Aero aesthetic. Light is the default fresh-browser appearance over the supplied Asadal landscape; optional Dark uses smoked deep blue over the user-supplied night park scene.

The supplied scenery is strictly decorative, never a depiction of the live Minecraft server. Every interactive app stays practical and honest: account registration and sign-in, in-game identity linking, real database-backed inventory/skin/economy/clan/private-block management, server-settled minigames, escrow marketplace trading, unified web-to-game messaging, moderation, and player reporting.

**Key Characteristics:**

- A pearl menu bar and bottom dock orchestrate independent, draggable, resizable glass windows across twelve desktop utilities alongside a synchronized music transport.
- Layered translucent glass wells, diagonal specular reflections, Aqua window lights, and sourced Vista status artwork across both Light and Dark themes.
- Shared `.aero-tabs`, `.aero-card`, `.aero-badge`, `.aero-table`, `.aero-modal`, and `.aero-avatar-chip` primitives keep every app consistent without hardcoded one-off colors.
- Truthful server-reported states, explicit error/retry paths, keyboard navigation, and full reduced-motion support.

## Colors

The frontmatter records the canonical CSS values: unprefixed keys belong to Light mode and `dark-` keys belong to Dark mode. `frontend/src/index.css` overrides the same semantic variables under `:root[data-theme='dark']`.

### Primary
- **Reflective Cerulean Gradient** (`primary-top`, `primary-bottom`, `primary-edge`, `primary-text`): Builds glossy primary actions, active `.aero-tab` pills, and `.aero-avatar-chip` monograms with crisp white label contrast.
- **Cerulean Link** (`link`, `dark-link`): Colors inline hyperlinks, navigation links, and `.aero-badge[data-tone='info']` chips.

### Neutral
- **Ink & Slate Hierarchy** (`text`, `muted`, `dark-text`, `dark-muted`): Separates primary facts and headings from supporting metadata in both Light and Dark themes.
- **Readable Grounds & Hairlines** (`surface`, `surface-soft`, `field`, `line`, `frame` and their `dark-` counterparts): Provides opaque fallback grounds, form inputs, table separators, and 1px component frames.
- **Aero Glass Materials** (`glass`, `workspace-glass`, `content-glass`, `panel-glass`, `chrome-top`, `chrome-bottom`, `glass-edge`, `reflection`, `backdrop` and their `dark-` counterparts): Constructs layered window chrome, diagonal specular highlights, and solid fallback tints when backdrop filtering is unavailable.

### Semantic & Named Rules
- **Status Tones** (`success`, `success-bg`, `danger`, `danger-bg`, `focus` and Dark overrides): Marks linked accounts, confirmed actions, destructive buttons, errors, keyboard focus outlines, and warning/info tones on `.note` and `.aero-badge`. Original Vista Firewall On/Off/Warning shields accompany explicit state copy.

**The Semantic Theme Parity Rule.** Every component references semantic CSS custom properties from `frontend/src/index.css` or shared helpers in `frontend/src/assets/App.css`, never un-themed light-only hex colors that break contrast or legibility in Dark Aero.

## Typography

**Display & Body Font:** `Open Sans` (self-hosted from `frontend/src/assets/fonts/open-sans.ttf`, with `Segoe UI` and sans-serif fallbacks, weights 300–800, `font-display: swap`). Preserve its SIL Open Font License.
**Label & Mono Font:** `Consolas` and `ui-monospace` fallbacks (`SFMono-Regular`, `Menlo`, `Monaco`) for link codes, dark console streams, coordinates, and command hints.

Typography balances clean utilitarian legibility on dense tables and forms with glossy compact controls.

### Hierarchy
- **Display** (`24px`, weight `400`, line-height `1.25`, `-0.5px` tracking): Welcome and authentication sidebar headings.
- **Headline** (`29px` desktop / `26px` mobile, weight `400`, line-height `1.25`, `-0.7px` tracking): Primary window page titles.
- **Title** (`16px`, weight `600`, `-0.2px` tracking): Section headers inside `.aero-card` and `.aero-modal-head`; window title bars use `13px` weight `600`.
- **Body** (`14px`, weight `400`, line-height `1.6`): General copy, notices, and form helpers; table cells and compact cards step down cleanly to `12px–13px`.
- **Label** (`13px` controls / `12px` `.aero-tab` and menu / `11px` `.aero-badge` and dock / `10px` footers, weight `600–700`): Buttons, form labels, tab pills, badges, and status chips.
- **Code** (`clamp(25px, 3vw, 34px)` / `24px` mobile, weight `600`, `2px` tracking): Display link codes and tabular expiry countdowns; `.console-terminal` logs use `12px` at `1.5` line-height.

**The Tabular Telemetry Rule.** Live coin balances, TPS metrics, ping counters, Minefall multipliers, coordinates, countdown timers, and leaderboard values use `font-variant-numeric: tabular-nums` or monospace stacks so periodic refreshes never cause horizontal jitter.

## Layout

The desktop reserves a `40px` fixed pearl menu bar and a stage of `calc(100dvh - 148px)` (minimum `280px`). The dock is centered `16px` above the bottom edge. A single full-viewport wallpaper covers the canvas: Light offsets the Asadal scene `130px` below center, while Dark keeps the night park scene centered in both WebGL and static CSS fallback.

Initial window rectangles in `frontend/src/lib/windowGeometry.ts` clamp to `12px` horizontal and `8px` vertical stage gutters with a `240px` minimum height:
- **Account**: up to `1000×650px` (`520px` min width) centered at `y=20px`.
- **Live Map**: up to `1080×680px` (`600px` min width) centered at `y=28px`.
- **Leaderboards**: up to `920×620px` (`520px` min width) centered at `y=32px`.
- **Reports**: up to `760×620px` (`520px` min width) offset right centered at `y=30px`.
- **Global Statistics**, **Player Controls**, **Marketplace**, **Clans**, and **Admin**: up to `900×560px` (`520px` min width) centered at `y=42px`.
- **Minigames**: up to `880×580px` (`520px` min width) offset right centered at `y=36px`.
- **Chat**: up to `680×540px` (`480px` min width) offset right centered at `y=45px`.
- **Settings**: `440×410px` (`380px` min width) aligned toward the right at `y=62px`.

Container and viewport breakpoints adapt cleanly without clipping controls:
- **Account container (`<= 740px`)**: Authentication sidebar hides, cabinet columns stack in DOM order, and main padding compacts from `28px 32px 32px` to `25px 22px`.
- **Shared Aero grids (`<= 720px` container)**: `.aero-grid-2` and `.aero-grid-3` collapse to single-column layout.
- **Chat window (`#chat-window .window-body <= 620px`)**: `.chat-body` switches from its two-column split (`220px` sidebar + stream) to a stacked column with `160px` sidebar max-height.
- **Music player**: Matches dock height (`94px` desktop / `84px` mobile) at `360px` width bottom-right; lifts above the dock at `<= 1100px` and fits within `8px` gutters at `<= 760px`.
- **Mobile desktop (`<= 760px`) and tight auth (`<= 380px`)**: Menu bar sticks top, windows stack full-width with `10px` gutters, drag/resize chrome hides, registration name/surname stack at `<= 380px`, and HTML minimum width stays `320px`.

## Elevation & Depth

Oasis Aero combines translucent backdrop blur (`24px` blur, `145%` saturation on windows, dock, and menu) with specular inner bevels and soft ambient shadows. Window glass sits at `75%` Light / `78%` Dark, content glass at `88%` Light / `90%` Dark, and panel glass at `70%` Light / `54%` Dark. Unsupported backdrop filtering falls back cleanly to solid surface colors. Motion uses the old Mac wobble on drag release, decelerating glide (`cubic-bezier(.16, 1, .3, 1)`) on maximize/restore/reset, docked lift transitions (`180ms` on hover), button brightness/press feedback (`140ms`), expanding bounded click ripples (`<= 8` nodes), and the subtle WebGL live wallpaper water/bubble shader (disabled under `prefers-reduced-motion`).

### Shadow Vocabulary
- **Light Window Shadow** (`box-shadow: 0 16px 48px rgb(13 49 67 / 24%), 0 2px 6px rgb(13 49 67 / 15%)`): Ambient window lift over daylight scenery.
- **Dark Window Shadow** (`box-shadow: 0 18px 60px rgb(0 8 18 / 55%), 0 2px 8px rgb(0 8 18 / 35%)`): Deep separation over night scenery.
- **Aero Card Lift** (`box-shadow: inset 0 1px 0 var(--glass-edge), 0 2px 6px rgba(13, 49, 67, 0.08)`): Tactile glass cards (`.aero-card`) inside scrolling windows.
- **Button Bevel & Press** (`inset 0 1px 0 rgb(255 255 255 / 65%), 0 1px 2px rgb(0 40 60 / 10%)` resting; `inset 0 2px 4px rgb(0 30 50 / 25%)` active): Glossy upper edge highlight with inward active depression.

**The Readable Glass Rule.** Interactive forms, tabular logs, modals (`.aero-modal`), chat feeds, and cards sit inside high-opacity `content-glass` or `panel-glass` wells with `glass-edge` borders rather than low-opacity wallpaper glass so contrast stays crisp over moving bubbles.

## Shapes

Corners graduate deliberately from small inputs and buttons up to desktop shells: buttons, `.aero-tab` controls, and form fields use `5px`; notices (`.note`) and `.aero-avatar-chip` monograms use `6px`; linking containers and `.aero-table-wrap` use `7px`; status entries, `.aero-card`, and `.aero-tabs` trays use `8px`; `.aero-modal` dialogs use `10px`; windows and `.aero-badge` pills use `12px`; and the bottom dock uses `15px`. Frames and dividers use crisp `1px` borders (`--line`, `--frame`, or `--glass-edge`). Aqua traffic-light buttons reserve `24×28px` hit targets around `14px` circular CSS lights, and supplied Vista status shields render at `48px`.

## Components

### Desktop Navigation & Window Chrome
Menu and dock launchers open and focus **Account**, **Global Statistics**, **Minigames**, **Marketplace**, **Chat**, **Live Map**, **Leaderboards**, **Clans**, **Reports**, **Admin** (administrators), **Player Controls**, and **Settings**. Traffic lights support close, minimize, maximize/restore, and Reset with pointer dragging, arrow-key movement (`10px` / `40px` Shift), lower-right resize grips, focus restoration on hide/minimize, and inert transitions during exit.

### Music Player & Interface Sounds
The horizontal dock-side transport controls track selection, playback, mute, `30%` default volume, looping, seeking, live level bars (active only while visible and playing), mobile overlay collapse (`Escape` dismisses), and track credits. A delegated sound engine plays soft interface clicks, open/close cues, and completion chimes strictly after confirmed actions, stopping immediately when muted and respecting across tabs.

### Buttons and Fields
- **Shape:** `5px` radius, `38px` minimum height (`33px` compact `.btn-sm`, `44px` `.btn-large`) for buttons; `42px` minimum height for `.field` inputs, selects, and textareas.
- **Primary:** Glossy vertical blue split gradient with white label and subtle text shadow.
- **Secondary / Quiet / Danger:** Secondary (`btn-secondary`) uses frosted pearl/smoked chrome; quiet (`btn-quiet`) keeps lightweight ghost chrome; danger uses semantic `--danger` text and subtle tinting.
- **Focus & Disabled:** `3px` `--focus` outline at `3px` offset (`-4px` inside title bars); disabled controls reduce opacity/saturation without hover lift.

### Aero Segmented Tabs (`.aero-tabs` / `.aero-tab`)
Shared pill-bar navigation used in Clans, Admin (Metrics, Console, Moderation, Chat Logs, **Player Reports**, Economy), Chat threads, Reports, and Mail. Unselected tabs rest transparently inside a chrome-tinted tray (`8px` radius, `4px` padding); `[aria-selected='true']` applies the reflective primary blue gradient and crisp specular inset highlight.

### Aero Cards, Tables, and Modals (`.aero-card`, `.aero-table`, `.aero-modal`)
- **Cards:** `8px` radius, `16px 18px` padding, diagonal `--reflection` overlay on `--panel-glass`, `--frame` border, and `.aero-card-head` flex header.
- **Tables:** Wrapped in `.aero-table-wrap` (`7px` radius, horizontal overflow safe) on `--content-glass` with chrome-gradient `th` headers and ruled rows.
- **Modals:** `.aero-modal-backdrop` dims and blurs (`8px`) behind a centered `.aero-modal` card (`10px` radius, `18px 20px` padding, `440px` max width). **Chat** modal actions also guard against `Escape` dismissal while a submission is in flight.

### Badges and Identity Chips (`.aero-badge`, `StatusBadge`, `.aero-avatar-chip`)
- **Badges:** `12px` radius pills (`info`, `ok`/`success`, `warn`, `danger`, and neutral default) supporting semantic light/dark color-mixing and high-contrast warning tones.
- **StatusBadge:** Reuses `.aero-badge` with glowing status dots for `in_game`, `sleeping`, `online_web`, and `offline`.
- **Identity Chips:** `.aero-avatar-chip` renders glossy cerulean rounded-square (`6px`) player initials cleanly when server texture hashes are unavailable, avoiding external avatar requests by username/UUID.

**The Sourced Icon & Privacy Avatar Rule.** Desktop and status icons use only sourced Vista and archive artwork; player heads use server-reported texture hashes via `PlayerHead` or glossy `.aero-avatar-chip` monogram pills—never generated icons or raw username avatar URLs.

### Settings, Linking, and Notices
- **Settings:** Appearance stores explicit Light, Dark, or System preference under `minecraft-theme`, defaults missing/invalid/unavailable storage to System, syncs tabs via `storage` events, and keeps early boot aligned with `frontend/src/lib/theme.ts`. Low performance mode toggles 3D shader reduction automatically when in game.
- **Account Linking & Auth:** Two-step registration validates email confirmation before creating an account; sign-in accepts email or login with generic errors; linking shows sourced Vista Firewall shields, selectable `Consolas` code, `/website link <code>` copy button with manual fallback, up to four linked accounts, and unlink confirmation.

### Statistics, Inventory, Skin & Marketplace
- **Statistics & Player Controls:** Shares one user-scoped snapshot polling every 5s while visible (`Global Statistics` totals linked accounts; `Player Controls` switches linked accounts via title-bar selector, persisting Statistics/Inventory/Skin subpage state per window). Skin renders server-reported Classic/Slim textures with `referrerPolicy="no-referrer"` and Performance Center fallback.
- **Inventory & Marketplace:** Inventory renders real 41-slot server snapshots inside gently bobbing Fresnel glass bubbles with packaged version-matched textures, amount pills, `remaining / max` durability pills (`1171 / 1561`, green → amber → red), violet enchantment glow, and viewport-bounded portal tooltips. Marketplace reuses `ItemBubble` for search, cursor pagination, buyer/gift parcel dispatch (`/mail claim`), fee quotes, and delivery tracking.

### Minigames & Economy Disclosures
Minigames groups **Lucky Chest**, **Minesweeper**, and **Minefall** under a single window with an explicit linked-account payer selector (`PayerSelect`), live server balance pill, recent history cards (`.aero-card`), and bank transfer (`BankTransferCard`). Lucky Chest animates three glass bubble reels to the server's result and supports recovering unresolved spins; Minesweeper preserves the `288px` classic beveled 5×5 cabinet (`258px` field, arrow-key cell navigation); Minefall renders a `10×120` column-selectable ore shaft (`408px` column selector grid) with server-published pickaxe durabilities, dynamic `oreMultiplierX100` paytable, TNT blasts, crafting-table repairs, and clean `requestAnimationFrame` unmount cleanup. All odds, stakes, payouts, and quotes are server-authoritative.

### Social & Operations Windows (Chat, Mail, Privates, Clans, Reports, Admin)
- **Chat:** Sidebar threads (public realm channel + private DMs/groups) with member invitations, active chat restriction feedback, unified Aero cards/inputs, and `@container` responsive collapse.
- **Mail & Privates:** Parcel inbox/send tabs (`.aero-tabs`) invalidating stats on dispatch/claim, plus 3-slot Protection Core dashboards showing sequential fuel queues (Tier 1–4 crystals), fast-travel command pills, critical low-fuel alerts, and `409` full-tank feedback.
- **Clans & Reports:** Clan Roster, Treasury, Diplomacy, Territories, and Settings tabs with treasury audit logs and stats invalidation; Reports lets players file typed bug/player/feedback reports with cooldown clarity.
- **Admin:** Live TPS/RAM telemetry, dark monospace `.console-terminal`, Ban/Mute management, Chat log filters, Coin adjustments, and a **Player Reports** triage tab (`open`, `reviewed`, `resolved`, `dismissed` + moderator notes).

### Sourced Artwork and Audio
Preserve `frontend/src/assets/icons/SOURCES.md`, `frontend/src/assets/cursors/SOURCES.md`, `frontend/src/assets/sounds/SOURCES.md`, `frontend/src/assets/music/SOURCES.md`, `frontend/src/assets/fonts/open-sans.ttf` licensing, `frontend/src/assets/ARTWORK.md`, and wallpaper `.webp.json` provenance sidecars. Green Aero CUR assets apply only to fine hover pointers outside forced colors while retaining native hotspots.

## Do's and Don'ts

### Do:
- **Do** use semantic CSS variables in both Light and Dark themes and preserve the `75% / 78%` window glass, `88% / 90%` content glass, and `70% / 54%` panel glass hierarchy.
- **Do** keep shared primitives (`.aero-tabs`, `.aero-card`, `.aero-badge`, `.aero-table`, `.aero-modal`, `.aero-avatar-chip`, `.note`, `.field`, `.btn`) consistent across all twelve desktop windows.
- **Do** keep window gestures, keyboard alternatives, bounds clamping, focus restoration, reduced-motion fallbacks, clipboard fallbacks, polling, and server-error retries intact.
- **Do** preserve theme persistence, early-boot parity with `frontend/src/lib/theme.ts`, cross-tab storage synchronization, and OS-following System defaults.
- **Do** keep the `MinesweeperGame` cabinet capped at `288px` max width (`258px` field) with classic beveled cells even when maximized.

### Don't:
- **Don't** present wallpaper scenery as a live server preview or invent fake counts, balances, odds, payouts, or unimplemented controls in the browser.
- **Don't** reintroduce pixel-font, dirt, wood, or Minecraft sprite chrome, raw un-themed Tailwind hex colors, emojis as UI chrome icons, or external username-based avatar URLs.
- **Don't** invalidate UI guarantees by mutating coin balances client-side without `invalidateServerData('stats')` and server confirmation.
- **Don't** generate replacement raster icons or audio assets instead of using the sourced Vista, Green Aero, and archive assets.
