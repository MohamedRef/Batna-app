# Batna design system

The 2026-10 redesign (Calm / Glossy · Material You / Liquid Glass). Every screen builds
from the tokens and shared classes below; feature stylesheets add layout,
never their own colours or their own copy of a button, chip or sheet.

## Ownership

The foundation (this file, `crates/core/src/theme.rs`, `crates/app/src/prefs.rs`,
`crates/app/src/look.rs`, `assets/main.css` root tokens, `assets/parts.css`,
`assets/appearance.css`, `assets/liquid-glass.css`, `assets/shape.css`,  `assets/nav.css`,
`assets/desk.css`, `more.rs`, the shell in `main.rs`, Settings › Look) is
changed by one owner at a time. A screen that needs a new token or shared
part asks for it, or adds a feature-local class in its own stylesheet.

## Colour tokens

Set on `:root` by `batna_core::theme::Palette::css`, per theme. Never write
a hex value in a feature stylesheet.

| Token | Role | Paper | Night |
|---|---|---|---|
| `--bg` | page | `#f2f5f2` | `#1b1413` |
| `--surface` | cards | `#ffffff` | `#251c1a` |
| `--surface-2` | raised: grouped rows, the bar, chips | `#e7ede8` | `#30241f` |
| `--text` | main text | `#2b201e` | `#f4ece9` |
| `--muted` | helper text | `#58625c` | `#c7b6b0` |
| `--line` | hairlines (`--line-soft` is fainter) | `#d9e1db` | `#4f3d38` |
| `--accent` | brand (liver maroon): main action, links, current tab (design: primary) | `#7a2e2a` | `#eba5ae` |
| `--on-accent` | text on a solid accent fill | `#ffffff` | `#3a1310` |
| `--accent-soft` | accent container: selected, active pill, tonal (design: accent) | `#f6e4e0` | `#4a2723` |
| `--accent-ink` | text on accent-soft when accent is too loud | `#6a2622` | `#f8d0c9` |
| `--soft` | quiet container: notes, flat cards | `#ecf1ec` | `#2d211e` |
| `--good`, `--good-soft` | right, done (liver-tissue green) | `#2b6a43` / `#e4f1e7` | `#a3d8b5` / `#1f3a2c` |
| `--bad`, `--bad-soft` | wrong, needs work (burnt orange / amber, never the brand) | `#a8431c` / `#fbeadf` | `#f6bb7c` / `#472b1b` |
| `--gold`, `--gold-soft` | supporting notes (guideline update, mnemonic), never a grade (bile gold) | `#86601a` / `#fbf1d9` | `#e3c581` / `#3d3324` |
| `--sheet` | the info sheet: its own raised tint, never a card colour | `#fcf2dc` | `#46312b` |

Aliases in `parts.css` for code ported from the design reference:
`--primary` = `--accent`, `--on-primary` = `--on-accent`, `--good-bg`,
`--bad-bg`, `--gold-bg` = the `-soft` tokens. Careful: the reference's
`--accent` is our `--accent-soft`.

Themes: Paper and Night carry the redesign's batna-light / batna-dark
(Paper's muted is one step darker than the reference's `#5b7080` to pass AA
on `--surface-2`). True black keeps `#000000` page and cards with Night's
brand blue. Night shift keeps its amber accent: it must have no colour where
blue outweighs red. Theme ids never change. `theme.rs` tests every pairing
above against WCAG AA (4.5:1).

## Appearance: Calm, Glossy and Liquid Glass

A device preference (`prefs::Appearance`, `appearance=` in
`device-prefs.txt`, default Calm, never synced), picked in
Settings › Look › "نمط الواجهة". It sets `data-appearance="calm|glossy|liquid-glass"`
on `.app`; only CSS reads it, so switching keeps every screen's state.

- Calm (default): solid surfaces, hairlines, 18px cards, 13px controls.
- Glossy (`assets/appearance.css`): tonal gradients from the theme's own
  tokens, a faint top highlight, pill buttons, 22px cards, a still sheen on
  `.hero`. Blur (18px) only on small floating surfaces (`.nav`,
  `.more-sheet`, `.sheet`); long lists get opaque gradients. Nothing
  animates on its own. Selected/right/wrong/disabled stay solid.
  `prefers-reduced-transparency` and `prefers-contrast: more` fall back to
  solid surfaces. On True black, `--glass-white` is black so pixels stay
  off. It does not take colours from the wallpaper; don't claim it does.
- Liquid Glass (`assets/liquid-glass.css`): an **iOS-inspired CSS treatment**, not
  Apple's native refraction. It reads as glass because there is something
  behind it: a fixed colour field from the theme (accent, accent-soft, gold,
  good) behind the page and Settings (`.app::before`,
  `.settings-window::before`). On `.app`, `--surface`, `--surface-2`,
  `--raised` and `--bg` become translucent copies of the solid values kept
  on `:root` (`--glass-solid`, `--glass-solid-2`, `--glass-solid-raised`,
  `--glass-solid-bg`), so every card, row, input and button turns to glass
  with no per-screen CSS. Overlays (sheets, dialogs, menus, onboarding, the
  figure viewer) and heroes get the solid values back. A bright rim and top
  glint (`light-dark()`: subtle on dark themes), pill controls and a tinted
  lens for the selected tab and segment. On phones the bottom bar floats over
  the page (same grid area as `.content`, which pads for it) so lists scroll
  under the frosted bar; focus mode is unchanged. Blur only on the bar, the
  Settings header, sticky bars and sheets, never per card. True black: the
  theme sets `--glass-field-on: 0` and `--glass-alpha*: 100%`, so pixels
  stay off. Ink painted in the surface colour must read
  `var(--glass-solid, var(--surface))` (test
  `surface_ink_stays_solid_under_liquid_glass`). Reduced transparency, more
  contrast and forced colours fall back to solid surfaces.

A feature that needs a Glossy variant of its own class writes
`.app[data-appearance="glossy"] .my-class { … }` in its own stylesheet,
from tokens only.

## Type, space, shape

Fonts are bundled (`fonts.rs`): IBM Plex Sans Arabic for the UI,
Plus Jakarta Sans for English (`bdi`, `--font-latin`). Sizes and spacing are
the existing rem tokens (`--fs-sm/md/lg/xl`, `--sp-1..6`, `--tap`,
`--tap-lg`, `--row`), so Settings › Look › interface size scales them all.
Radii: `--radius-control` 13px, `--radius-card` 18px (22px Glossy),
`--radius-sheet` 24px, `--radius-pill`. Touch targets: `--target` 48px.

## Shared classes

| Part | Markup | Notes |
|---|---|---|
| Buttons | `button.btn.btn-primary` / `.btn-tonal` / `.btn-secondary` / `.btn-ghost` / `.btn-good` / `.btn-danger`, `.btn-lg`, `.btn-block`, `.btn-link` | One `.btn-primary` per screen. |
| Icon button | `button.icon-button` with `aria-label` | 48dp touch area even when drawn smaller. |
| Page heading | `header.page-head > .page-eyebrow? + h1 + p.page-sub?` | Title ~22px, weight 600. |
| Section heading | `div.section-head > h2 + button.btn-ghost?` | The button opens the full list. |
| Status chip | `span.chip[data-tone=accent\|good\|bad\|gold]` | The word carries the state. |
| Card | `.card`, `.card-flat` | A card with one job is `card card-action` with its own `onclick`. |
| Hero | `.card.hero.card-action` (with onclick) or `button.hero`; its button `.btn-on-hero` | The one recommended next step. Test: `heroes_open_something`. |
| Stat tiles | `div.stat-tiles > button.tap.stat-tile > span.stat-num + span.stat-label` | Each opens what it counts. |
| Activity rows | `ul.tap-list > li > button.tap.tap-row > span.row-icon? + .tap-row-main + span.chev` | |
| Note | `.note[data-tone=gold\|good\|bad]?` | |
| Empty state | `div.empty > span.empty-icon + h2 + p + button.btn` | Say why and give the way forward. |
| Answer choice | `button.answer[data-state=selected\|correct\|wrong\|missed] > span.answer-key + span.answer-text + span.answer-mark` | Disabled after checking; `.answer-mark` says ✓/✗ in words or icon. |
| Counter | `span.num-ltr` | Any "3 / 12", %, count in Arabic text. |
| Progress | `div.progress[role=progressbar] > div.progress-fill` | `data-tone="good"` for done. |
| Rating row | `div.rating-row > button.rating[data-grade=again\|hard\|good\|easy] > span + span.rating-when` | Real intervals only. Content checks never sit here. |
| Sheet | `div.sheet-backdrop` + `div.sheet[role=dialog] > div.sheet-head` | Bottom sheet on phones, ≤430px box from 600px; scrolls inside. For forms, confirms and lists. |
| Info sheet | `crate::sheet::Sheet { label_id, on_close, head, children }` | What a tap opens to tell more (the book page, abbreviations). No scrim; `--sheet` colour. Phones: a bottom sheet he drags to any height (stops at 32/56/90%), flings or drags down to close; the size is remembered. From 600dp wide and 480dp tall: a floating card next to the chip that opened it (below, else above, else centred), at most min(36rem, 76% of the window) tall, moved by its heading row and sized from any edge or corner (size remembered). Esc/Back/tap outside close both (`assets/sheet.js`). |
| Field | `label.field > span + input + span.field-hint? + span.field-error[role=alert]?`, `[data-invalid=true]` | Keep the typed text on errors. |
| Search | `label.search > svg + input[type=search]` | |
| Segmented | `div.segmented[role=radiogroup] > button[role=radio]` | |
| Switch | `label > … + input[type=checkbox][role=switch]` | |
| Choice list | `div.choice-list[role=radiogroup] > button.choice[role=radio]` | Settings-style pickers. |
| View switcher | `parts::ViewBar { of: Collection }` → `div.view-bar > div.view-sort? + div.view-seg[role=radiogroup]` | Cards / list / compact plus the screen's orders (and "by lecture" groups where offered). Saved per screen on this device (local setting `view.<key>`). `BATNA_VIEW=cards\|list\|compact` forces a layout for screenshots. |
| Collection | `ul.coll[data-layout] > li > button.coll-btn > span.coll-lead(.coll-badge) + span.coll-main(.coll-title + .coll-sub + .coll-extra) + span.coll-end + span.chev`, `h3.coll-group` | One markup, three looks. Compact hides `.coll-sub`/`.coll-extra`/`.coll-when-roomy` and shows `.coll-when-compact`. Test: `every_view_of_a_list_opens_its_items`. |

No dead UI: anything that looks tappable opens what it shows.
`crates/app/src/dead_ends.rs` lists the tappable-looking classes; add a new
one there when you make it.

### List screens

Every screen that lists things (lessons, other lectures, a lecture's
lessons, References, cases and calc items) has a view switcher, like a
Files app: cards, a list, or a compact list, and an order (book order,
what's left first, by name, due first: each screen offers the ones that
mean something). A new list screen declares a `parts::Collection`, puts a
`ViewBar` above its `ul.coll`, and builds its items from the collection
markup so all three layouts work without per-layout code.

## Shell and navigation

- Phones (under 600dp): top bar, then the screen, then a floating bar with
  five tabs: Today, Lessons (`Learn`), Review (`Study`), Questions (`Bank`),
  More. More (`more.rs`) is a bounded sheet with two groups, "درّب طريقة
  تفكيرك" (Cases, Oral) and "مراجعك وأدواتك" (Progress, Settings). Every
  screen off the bar has a row there; `more.rs` tests enforce it. Add a row
  to `GROUPS` (a `Row` variant) rather than a new tab.
- Tablet and Mac (600dp and up): the rail, or the labelled sidebar from
  840dp, shows every screen; More hides.
- Focused study: `crate::parts::use_focus_mode(on)` in a running lesson,
  session or question set hides the phone's bar and top bar
  (`.app[data-focus="true"]`). The screen must show its own way out, a
  close or finish button with `"data-back": "true"` so Android Back takes
  it. The rail stays from 600dp.
- `main.content` is the one scroll container. Its children keep their
  natural height, and `scroll-padding` keeps a focused field clear of a
  sticky action bar. `.tab-grid` and `.tab-cols` rows are `max-content`
  and start-aligned, so a short card never stretches and a tall one never
  collapses.
- On expanded widths (≥840px) the content canvas uses balanced fluid inline
  padding rather than a fixed 60/80rem limit masquerading as trailing space.
  At ≥1440px, wide desktop screens use the available width: tabs and the
  question bank detail adapt, Settings grows, study split cards span the
  canvas, and the lesson Steps view uses a sticky context pane beside the
  active step. The lesson Pages view and single-column study text retain a
  readable measure. Tablets below 1440px and phone layouts keep their
  existing structure.

## Maintenance and shared primitives

See [UI-MAINTENANCE.md](UI-MAINTENANCE.md) for the code review, shared Card
and ActionRow components, Settings search and the remaining improvements.
