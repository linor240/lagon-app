# The interface (`renderer\`)

`index.html` (French), `app.js` (one classic script, ~1650 lines), `style.css` (~870 lines),
`ranks\<tier>.png` (Valorant rank icons, tiers 3–27 and 0). Line numbers approximate (v0.8.0).

## index.html structure

```
#island
  .halo             colour glows: i.h1 i.h2 (layers 1.5x the island, drifted by animFrame with "halos")
  .compact          closed pill: img.c-art · .c-text · .eq · .c-clock · .c-dc (Discord/OBS mic badge)
                    · .face[data-look] > .face-in (eyes, cheeks, ears, antenna, mouth, zzz) · .c-osd (pop-up: .o-icon .o-text .o-bar .o-pct)
  .c-stats          stats pinned to the closed bar (right end)
  .ticker           live ticker row under the closed pill
  .full             open card
    nav.tabs        buttons data-page: music sound pc time twitch obs valorant discord game
    button.gear     (+ i.gear-dot: update waiting)
    .pages          section.page.<name> × 10 (the 9 above + settings); .page.game = canvas.gm-canvas + .gm-hud + .gm-msg
```

Settings page (0.9.0, osu!-like): the card grows to the big size (`#island.big`, 720×420) and shows
one scrolling list `.s-panels` with all the `.s-panel[data-cat]` one after the other; `.s-nav` buttons
`data-cat` = general (bar + performance), look (appearance + little face), modules (on/off + tab order
`.mod-list`, music/lyrics, PC, screen time), accounts (Twitch, OBS, Discord, Valorant), popups, keys.
A click scrolls to the category (`showCategory`), scrolling lights the category being read
(`spyCategory`, one rAF per scroll). Inside a category, `.s-group` blocks (`.s-k` title).
`.welcome` (inside `.full`, shown by `#island.wl-on` — **not** `.welcome` on the island, that class is
the screen itself and would hide the whole bar): the first-launch module picker. CSP meta: `default-src 'self';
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
| 1 | refs, shared state (`settingsLoaded`, `barXw`, `paused`, `winTheme`, `coverPal`…), pre-load default `settings` |
| 33 | open / close: `setOpen`, `onHover`, island click (click mode, focus exit), `sendSizes`, `peek` |
| 95 | pages: `PAGES` (in tab order, rearranged in place), `setPage` (also saves `lastPage`), `syncBig` (big card for settings / welcome), `applyTabOrder`, `syncStats` |
| 140 | media state, `render()` |
| 216 | position, progress, lyrics, clock (`tick` every 120 ms) |
| 304 | media controls |
| 330 | colours: `pickAccent` (→ `coverPal`), `hexPal`, `applyColors` (theme + cover / Windows accent → `--c1 --c2 --accent`), `applyTheme` (`body[data-theme]`), Windows theme listener |
| 418 | sound page |
| 542 | pop-ups: `renderHud`, `showHud`, `hideOsd`, `ICONS`, `HUD_SETTING`, `hudFor` |
| 674 | PC stats · 709 screen time |
| 855 | settings: categories (`showCategory`, `spyCategory`), `MODULES` + Modules rows + drag (pointer events on `.mod-grip`, saves `tabOrder`), welcome screen (`startWelcome`, `renderWelcome`, `.wl-go`), `applySettings`, `bindChoice`, `renderDisplays` |
| 926 | little face (`syncFace` every 250 ms; style = `data-look`, set in `applySettings`) |
| 1022 | widgets on/off: `WIDGET_OF_PAGE`, `applyWidgets` |
| 1040 | low-fps animations (~15 fps: equalizer, sleeping face, halos `haloWanted`) |
| 1105 | OLED care: `OLED_PATH`, `syncOled`, `oledTick` (every 90 s) |
| 1133 | pause (fullscreen) |
| 1150 | Twitch · 1204 live ticker |
| 1251 | Valorant: `renderLastMatch`, `renderValorant`, Riot ID and key fields |
| 1383 | Discord: `DC_*` icons, `dcMember`, `renderDiscordBadge`, `renderDiscord`, toggles, pop-ups |
| 1513 | OBS: `renderObs`, `setObs`, password field |
| 1605 | updates: `renderUpdate`, gear red dot |
| 1643 | stats pinned to the bar: `renderBarStats` |
| 1683 | shortcuts: `HK_DEFAULTS`, `renderHotkeys`, key recording (capture-phase keydown), reset |

## Things that must stay in sync

- `PAGES` order = order of `section.page` in index.html (both rearranged by `applyTabOrder`);
  `.pages { width: calc(var(--open-w) * 13) }` (the 13 = number of pages, settings included). The welcome grid has 6
  columns (11 modules on 2 rows). Adding a page: tab button,
  section, `PAGES`, the `* N` in CSS, `WIDGET_OF_PAGE`, `MODULES`, `PAGES` in settings.rs (`lastPage`,
  `tabOrder` default).
- `sendSizes()` widths/heights = CSS: `#island` 290 (+`--xw`), `.idle` 132, `.idle.face-mode` 184,
  `.focus` 64×6, `.ticker-on` height 58 (36 + 22), open 540×228 (`--open-w/--open-h`), big 720×420
  (`#island.big`, must fit `WIN_W/WIN_H` in main.rs), floating +8.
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
- PC tab: 6 tiles in 3×2; with `fpsCounter` on, `.pc.with-fps` adds the tall FPS tile (4 columns).
  Hide the FPS tile with `.pc:not(.with-fps) .fps-tile` (a plain `.fps-tile` loses to `.tile`'s
  `display: flex`); `.pc` has `overflow-y: auto` as a safety net.
- Safety: network text with `textContent`; `innerHTML` only for the app's own SVG strings; images
  only `data:image/…` from the app.
- Keyboard: call `window.lagon.keyboard(true)` before typing (the window refuses focus otherwise) and
  `false` after; shortcut recording also calls `hotkeysPause(true)`.
- **Light theme**: colours on the island come from tokens in `style.css` (`--bg`, `--fg` "r, g, b" for
  `rgba(var(--fg), a)`, `--text/--dim/--faint`, `--eye`, `--good`, `--bad`, `--on-accent`…) redefined on
  `body[data-theme="light"]`. Use them for anything new; SVG strings use `currentColor`,
  `stroke-opacity` or a class (`.carve`) instead of fixed colours.
- Face styles: `.face[data-look]` rules are written **before** the expression rules (happy, sleep,
  surprised…) with the same specificity, so expressions win. The Settings previews `.mini-face`
  reuse the same rules (`:is(.face, .mini-face)[data-look=…]`).
- Performance: no CSS animation that runs forever; PC stats only while shown; `sendSizes` dedups.
- **Mini-game** (end of app.js, an `(() => { … })()` function — never a bare block, see decisions.md — that sets the top-level `game = { sync }`): canvas, rAF only
  while playing on screen. `syncStats()` (called by `setOpen`, `setPage`, `onPaused`, `applySettings`)
  calls `game.sync()`, which pauses it and gives the keyboard back when the tab isn't shown. A click
  takes the keyboard (`keyboard(true)`) so Space works. Record in `gameBest`. The face drawn follows
  `faceStyle`; colours from the CSS tokens (`--accent`, `--fg`, `--on-accent`, `--bg`).
- **La Roue** (last block of app.js, `wheel = { sync(shown) }`, called by `game.sync`): the game tab holds
  two games, `.page.game[data-mode]` + `.gm-modes` chips (`gameMode`). A strip of 9 × 15 cases
  (`ORDER`: 1 green, 7 red, 7 black) moved by **one** CSS transition per spin; result from
  `crypto.getRandomValues`, decided before the strip moves, applied by a 4.3 s timer (not
  `transitionend`). The stake leaves `wheelCoins` before the spin; at 0 the bank goes back to 100.
- **Notes** (last block of app.js, an `(() => { … })()` that sets `notesUi = { sync, quickEnd }`; `quickOn` at
  the top): `.page.notes` = `.nt-cal` (month grid, 42 `.nt-day` buttons made once, Monday first) +
  `.nt-main` (field `.nt-in`, preview `.nt-when`, `.nt-list`). The page owns the list and sends it whole
  (`notesSave`). `parseWhen` reads French dates / times from the text (demain, après-demain, weekdays =
  the next one, `le 12`, `12/12`, `5 décembre`, `20h`, `20h30`, `20:30`; an hour < 6 needs « à »: « 1h de
  ranked » is a duration). A lone time = today, or tomorrow if already past. Reminders: one `setTimeout`
  to the next due note (max 6 h), pop-up `showHud({kind:'note'})`, held while `paused`, retried while open
  (4 s) or in focus mode (60 s); missed for more than a day = dropped silently. Quick note:
  `onQuickNote(true)` opens the card on Notes with the field focused (`.notes.quick`); Entrée saves and
  calls `noteQuickEnd(true)` (focus back to the game), Échap the same without saving, blur ends without
  giving focus back; `setOpen(false)` ends it too.
  **Delivery timer** (same block, 0.13.0): a text starting with livraison / livreur / uber (eats) /
  deliveroo / just eat with « 25 min », « dans 1h » or a time (the last one: « 20h35-20h45 » → 20h45)
  starts it instead of a note (keyword + a date = a note; keyword alone = hint). Stored in the
  `delivery` setting. Closed bar: row `.dlv` (`#island.dlv-on`, 22 px, under the live ticker if both:
  `sendSizes` adds both rows); Notes: strip `.nt-dlv` (+5 min, stop). The bike (`--p`) moves every
  15 s only while shown; one timer to the arrival pop-up (held while paused / open / focus mode);
  cleared 10 min after the time.
- **Long song names loop** (`marqueeFit` / `marqueeCheck` / `marqueeRun` / `marqueeMove`, before
  `updateClock`, 0.18.0): when "title · artist" doesn't fit, no "…": `marqueeFit` measures `.ct-in`
  (span inside `.c-text`) with a Range, sets `.c-text.over` (soft right fade; `.moving` fades both
  edges) and appends a copy `.ct-dup` 44 px after it. Loop: rest `MQ_REST`, then 30 px/s until the copy
  is where the name started, reset to 0. One `setTimeout` chain (`marquee.timer`, ~30 fps, whole
  pixels). Lyric lines (`ctLyric`) never scroll and keep their "…". `marqueeSync` (from `syncStats`,
  `render`, `hideOsd`, `renderBarStats`) stops it unless `marqueeShown()` (closed, no pop-up, not idle,
  music playing, not paused / focus) and restarts it from the beginning otherwise; `marqueeAfter` = no
  measuring before that time (bar changing size).
- **Music progress colour** (`drawProgress`, called by `tick`, 0.14.2): `.c-prog` (top 36 px of the
  closed bar, accent gradient) scaled with `scaleX(position / duration)` in half-pixel steps, **no
  transition** (a chained transition would redraw at the screen's refresh rate). `#island.prog-on`;
  setting `musicProgress`.
- **Clips tab** (0.16.0, page `clips`, `widgetClips`): the newest NVIDIA clip (`.vc-last`, Regarder / Dossier),
  the NVIDIA shortcut (`.vc-status`, from `clip_keys`), "Tester le clip" (`.vc-test`) and its result
  (`.vc-result`); pop-ups « Clip enregistré » / « Le clip n'a pas été enregistré ». `clipsUi.sync` reloads
  the newest clip and the shortcut each time the tab is opened. (Voice clip / assistant removed in 0.20.0.)
- **Seniority rank** (last block of app.js, `rankUi = { sync, play }`, 0.14.0): 7 ranks from `since`
  (0.17.0, a star that evolves: Étoile naissante 0, Soleil 1 day, Étoile blanche 1 week, Géante bleue 1 month,
  Pulsar 3 months, Supernova 6 months, Trou noir 1 year), original SVG drawings `ART[i]` built by `badge(i)` (flat body + tilted orbit ring drawn in two halves around it, `spark()` sparkles, `rays()`, `burst`) (class `rb rN`; gradient ids get a
  per-drawing suffix: a `url(#id)` pointing to a copy inside a hidden element draws nothing), one-off
  animations under `.rb.play` (`play(host)`, ~1.4 s). No `transform` attribute inside a badge: the CSS
  `transform-origin` given to `.rb` parts moves it. Settings › Général box `.rk-box` (drawn when the settings are open),
  pop-up once per new rank (`rankSeen`), one timer to the next rank. The badge shows top left of the open
  card (`.rk-corner`, 0.17.2; a click opens Settings › Général). It no longer replaces the face (the user
  found it a bad idea).
- **FPS** (section after the pinned stats): `fpsNow` / `fpsAccess` / `fpsGrant` at the top of the file,
  `renderFps()` (PC tile `.fps-tile`, shown with `.pc.with-fps` as a tall first column; the `.fps-chip`
  bar chip, always shown: a click on it also switches `fpsCounter` on; the status text and the
  "Autoriser" button exist twice, in Réglages › Modules › PC and under the bar chips `.fps-bar-note`). `syncStats` sends
  `fps 1` only with `fpsCounter` on and the PC page open or `barFps` pinned; `fpscheck` when the
  settings open or the counter is switched on.
- **Gages tab** (0.21.0, page `gages`, `widgetGages`, last block of app.js, `gagesUi = { sync }`): a room
  with friends on the relay (`relay\gages.js`). **The WebSocket lives in the page** (only exception to
  "network in Rust": a plain socket that only sends clicks and receives the room; CSP `connect-src` allows
  `wss://lagon-relay.lagon-app.workers.dev`; `localStorage.gagesRelay` overrides the address for local tests
  with `wrangler dev`, see testing). Nothing runs while not in a room; in a room: the socket + a `ping` every
  45 s (answered by the relay without waking the room). `localStorage`: `gagesId` (random id of this Lagon),
  `gagesRoom` (rejoined after a restart). Views `.page.gages[data-view]` = out | lobby | game | recap
  (= the room's `phase`), `.host` on the page shows the host's buttons (`.gg-host`). The relay sends the
  whole room after each change; `draw()` rebuilds the view with `textContent` only. Wheels: two
  `conic-gradient`s set from JS; the relay picks the cases, a new `spin.seq` makes every page turn its
  wheels with one CSS transition (3.6 s), no animation for a spin already there when joining. Recap totals
  add numbered gages by unit (« 5 pompes » ×3 → 15 pompes). Automatic conditions (`c.auto` =
  firstDeath | negative | under10 | lost): at the recap each Lagon asks `gagesMatch` and sends its own
  counts once per match (`{t:'auto'}`), only for a game that ended after the game started (`since`).
  Pop-ups (closed bar): someone gives you a +1, a game starts.
- **"Écran" tile** (0.23.0, PC tab, last block of app.js, `resUi = { sync }`): `button.res-tile`, a tall last
  column (`grid-column: -2 / -1; grid-row: 1 / span 2`; `.pc` has 4 columns, 5 with the FPS tile). Shows
  the current resolution + Hz and a pill « Étirer » (→ `stretchRes`) / « Revenir »; `.on` (accent outline)
  while stretched. `res_state` is read when the PC tab is opened and when `stretchRes` changes; the answer
  of a click comes as `res:state` (pop-up « Écran étiré / normal », shown only while the bar is closed and
  visible). Width checked with FPS on: « 1920×1080 » at 15 px = 77 of 78 px.
  The setting's buttons (`.res-chips`, Réglages › Modules › PC) are built by `drawChoices()` from
  `res.sizes` (0.23.1): sizes narrower than the screen and ≥ 1024 wide shown, the rest behind « Autres (n) »;
  the chosen one always shown, with `.res-note` when the screen lacks it. `resUi.sync` re-reads when
  `res.chosen` ≠ `settings.stretchRes`.
- **Valorant tip** (0.22.0, end of app.js, `valoTip(m)` / `renderValoTip(m)`, called by `renderLastMatch`;
  setting `valoTips`): one tip for the next game from the last ranked game's stats. Ordered rules, the first
  that matches wins (crosshair, first deaths — duelists judged differently —, forcing, teamfire, damage
  without kills, too slow / too passive, abilities, good game), thresholds for a high rank (~25 % HS,
  ~140 ADR); no tip under 8 rounds. Strip `.vl-tip` under the tiles (`.vl-grid.with-tip` adds a row): the
  texts are kept short so they are never cut (checked at 540 px). Pop-up once per game
  (`localStorage.valoTipSeen`; not for the game already there the first time). Old details without the new
  fields still get a tip (rules needing a missing field are skipped).
