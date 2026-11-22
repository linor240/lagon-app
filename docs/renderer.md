# The interface (`renderer\`)

`index.html` (French), `app.js` (one classic script, ~1650 lines), `style.css` (~870 lines),
`ranks\<tier>.png` (Valorant rank icons, tiers 3–27 and 0). Line numbers approximate (v0.7.6).

## index.html structure

```
#island
  .compact          closed pill: img.c-art · .c-text · .eq · .c-clock · .c-dc (Discord/OBS mic badge)
                    · .face > .face-in (eyes, cheeks, zzz) · .c-osd (pop-up: .o-icon .o-text .o-bar .o-pct)
  .c-stats          stats pinned to the closed bar (right end)
  .ticker           live ticker row under the closed pill
  .full             open card
    nav.tabs        buttons data-page: music sound pc time twitch obs valorant discord
    button.gear     (+ i.gear-dot: update waiting)
    .pages          section.page.<name> × 9 (the 8 above + settings)
```

Settings page: `.s-nav` buttons `data-cat` = bar, music, sound, pc, time, twitch, obs, valorant,
discord, face, hud, keys, perf; one `.s-panel[data-cat]` each. CSP meta: `default-src 'self';
img-src 'self' data:` — no inline script/style, images only local or `data:`.

### Binding settings (no code needed for simple ones)

- `<input type="checkbox" data-setting="key">` in a `label.sw-row` → boolean.
- `<div class="seg" data-setting="key" [data-type="num"]><button data-v="…">` → one of several values
  (`.on` on the current one). Font chips use the same mechanism.
- `data-needs="key"` on a panel / block greys it out when that setting is false (`styleGlass` is a
  synthetic key = glass style).
- Specials: `.seg.displays` (filled by `renderDisplays`), `.bar-stats button[data-k]` (booleans),
  `.hk-row[data-hk]` (shortcuts), text inputs (`.ping-host`, `.valo-id`, `.valo-key`, `.ob-pass`)
  handled by hand with `keyboard(true/false)`.

## app.js sections (start line)

| Line | Section |
|---|---|
| 1 | refs, shared state (`settingsLoaded`, `barXw`, `paused`…), pre-load default `settings` |
| 30 | open / close: `setOpen`, `onHover`, island click (click mode, focus exit), `sendSizes`, `peek` |
| 92 | pages: `PAGES`, `setPage` (also saves `lastPage`), `syncStats` |
| 137 | media state, `render()` |
| 213 | position, progress, lyrics, clock (`tick` every 120 ms) |
| 301 | media controls · 327 colours from the cover (`--c1 --c2 --accent`) |
| 385 | sound page |
| 509 | pop-ups: `renderHud`, `showHud`, `hideOsd`, `ICONS`, `HUD_SETTING`, `hudFor` |
| 618 | PC stats · 653 screen time |
| 758 | settings: categories, `applySettings` (772), `bindChoice`, `renderDisplays` |
| 867 | little face (`syncFace` every 250 ms) |
| 963 | widgets on/off: `WIDGET_OF_PAGE`, `applyWidgets` |
| 981 | low-fps animations (~15 fps: equalizer, sleeping face) |
| 1029 | pause (fullscreen) |
| 1046 | Twitch · 1100 live ticker |
| 1147 | Valorant: `renderLastMatch`, `renderValorant`, Riot ID and key fields |
| 1279 | Discord: `DC_*` icons, `dcMember`, `renderDiscordBadge`, `renderDiscord`, toggles, pop-ups |
| 1409 | OBS: `renderObs`, `setObs`, password field |
| 1501 | updates: `renderUpdate`, gear red dot |
| 1539 | stats pinned to the bar: `renderBarStats` |
| 1579 | shortcuts: `HK_DEFAULTS`, `renderHotkeys`, key recording (capture-phase keydown), reset |

## Things that must stay in sync

- `PAGES` order = order of `section.page` in index.html; `.pages { width: calc(var(--open-w) * 9) }`
  (the 9 = number of pages). Adding a page: tab button, section, `PAGES`, the `* N` in CSS,
  `WIDGET_OF_PAGE`, `lastPage` values in settings.rs.
- `sendSizes()` widths/heights = CSS: `#island` 290 (+`--xw`), `.idle` 132, `.idle.face-mode` 184,
  `.focus` 64×6, `.ticker-on` height 58 (36 + 22), open 540×228 (`--open-w/--open-h`), floating +8.
  The app hit-tests with what `sendSizes` sends.
- `HK_DEFAULTS` = defaults in settings.rs; `.hk-row` rows = `HK_NAMES` = `HOTKEYS` in main.rs.
- `HUD_SETTING` keys = `hud*` settings.

## Patterns and gotchas

- **TDZ**: top-level `let/const` exist only from their line on. `setPage('music')` and `render()` run
  during the first pass; `applySettings` runs later (async) and guards with `typeof X === 'function'`.
  Shared state used early goes at the top of the file.
- `settingsLoaded`: before the saved settings arrive, `setPage` must not save `lastPage`.
- Pop-ups: `showHud({kind, icon, title, sub?, bar?, value?, tone?}, ms)`. Text pop-ups keep the bar's
  width (`osdBase`), centre the text, and only grow when needed: wider first (20 px steps, up to
  520 px, less at big `islandScale` so it fits the 620 px window), then `.osd-wrap` (text on several
  lines, height `--osd-h` measured with the hidden `.o-measure` copy). **Text is never cut with
  "…"** (user's request). Long texts stay longer (+50 ms per char over 40, max 8 s). `.calm` makes
  size changes soft (no spring). Ignored while open or in focus mode.
- Closed-bar badge `.c-dc`: Discord mute/deafen (red) and OBS mic muted while live (orange); a click
  gives your voice back (Discord) without opening the bar.
- Pinned stats: `.c-stats` lives outside `.compact`; the island grows by `--xw` (rounded to 8 px)
  and `.compact` gets `right: var(--xw)` so its content stays centred.
- Tiles: `.tile { min-width: 0 }` so long text ends with "…" instead of widening the grid.
- Safety: network text with `textContent`; `innerHTML` only for the app's own SVG strings; images
  only `data:image/…` from the app.
- Keyboard: call `window.lagon.keyboard(true)` before typing (the window refuses focus otherwise) and
  `false` after; shortcut recording also calls `hotkeysPause(true)`.
- Performance: no CSS animation that runs forever; PC stats only while shown; `sendSizes` dedups.
