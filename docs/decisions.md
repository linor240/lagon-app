# History and decisions

Why things are the way they are. Read before "simplifying" something.

## Product

- Open source since 2026-12-08, the user's choice: MIT licence (anyone may reuse, even
  commercially, if they keep the notice), `linor240/lagon-app` made public with its full history
  (checked first: no secret, no family name, noreply identity only). Riot's rank icons are excluded
  from the licence. Secrets still live only outside the project; the relay's secrets stay in
  Cloudflare.
- Lagon is the user's own app (original design, inspired by "notch" apps, no code or assets reused).
  Shared with friends for free; selling it someday was discussed (would need: no Riot visuals or
  Riot's agreement, lyrics licensing, code signing).
- Electron version dropped on 2026-11-20: Tauri + a small C# helper (≈ 215 MB RAM total, < 1 % CPU idle).
- GPU acceleration of the webview is **off by default** (`gpuAcceleration`): ~85 MB less RAM and
  the graphics card stays idle.
- Animations that would run continuously (equalizer, sleeping face) are driven at ~15 fps from JS:
  as CSS animations they made the screen redraw at its refresh rate (+2 % CPU).
- PC stats (CPU/GPU…) are only collected while shown (PC page open, or pinned to the closed bar).
- The Twitch live ticker rolls one stat every 3 s; continuous scrolling was avoided for CPU.
- Long song names in the closed bar (0.18.0, testers' feedback; replaces the 0.14.1 "scroll once"):
  no "…", the name loops (rest ~2.6 s at its start, slide at 30 px/s until a copy of it takes its
  place) while the music plays. Moved from JS at ~30 fps in whole pixels (crisp text, ~30 redraws a
  second only while moving, none during the rests), not a CSS animation; stopped while open, pop-up,
  music paused, fullscreen or focus mode. Lyric lines keep their "…" and don't move: scrolling them
  and widening the bar once per song for the longest line were both tried and dropped by the user.
- Music progress colour: half-pixel steps (~2 a second). 8 a second on its own layer (0.14.3) looked the
  same to the user: back to the lighter one (0.14.4).

- Appearance (0.8.0): the light theme is a set of CSS tokens redefined on `body[data-theme="light"]`
  (`--bg`, `--fg` as "r, g, b" for `rgba(var(--fg), a)` overlays, `--eye`, `--good`…): use the
  tokens, never `#fff` / `rgba(255, 255, 255, …)`, for anything drawn on the island. "Comme Windows"
  follows the **Windows** mode (taskbar, `SystemUsesLightTheme`), not the apps mode: the bar sits with
  the shell. Windows' colours are read from the registry every 2 s (no WinRT event in Rust).
- Halos and OLED care are **off by default** (performance first). Halos are moved from JS at ~15 fps
  only while visible (open card with music, closed bar while music plays), never as a CSS animation.
  OLED care moves the closed bar's content by 1 px every 90 s (no transition: a 1 px jump is
  invisible, a transition would blur the text).

- Settings (0.9.0, testers' batch 3): osu!-like big card (720×420), one scrolling list, 6
  categories that light up. The window is now a fixed 800×456 instead of being resized when the
  settings open: resizing a WebView2 window can flash a frame, and the bigger transparent area is
  click-through (its extra cost was not measured; check RAM if it ever matters). Module on/off switches exist twice (Modules list and
  each Connexions block) on purpose: people look for them in both places. Tab order = `tabOrder`.
  Welcome screen only on a real first launch (no older settings file).

## Games and Vanguard

- Lagon never touches a game's process (no injection, no memory reading, no simulated input):
  everything goes through Windows APIs, local apps' official APIs (Discord RPC, OBS WebSocket) or
  web APIs. Keep it that way. An in-game FPS counter is only acceptable through Windows' own
  measurements (ETW / PresentMon-style, needs admin), never by hooking the game.
- While a game hides the pointer (aiming), the closed bar ignores the mouse (no opening, click-through):
  `win32::cursor_shown()` — except while Lagon itself has the keyboard (Windows hides it while typing).
- FPS counter (0.10.0): DXGI `Present_Start` events through ETW, read by the helper (PresentMon's way).
  The user chose "once and for all": the account joins **Performance Log Users** after one UAC "Oui"
  (then a new Windows session), rather than running Lagon or a task as admin at every start. Only
  measured while shown (PC page or pinned) and not paused; off by default. Lagon is hidden over a
  fullscreen game on its own screen, so in practice it is seen on a 2nd screen or with
  `hideInFullscreen` off.
- `hideInFullscreen`: Lagon hides and pauses its loops while a fullscreen app is in front. Exclusive
  fullscreen games always cover it anyway; borderless works.

## Mini-game

- "Saut de gravité" (0.10.0, the user's pick): original one-key endless game, the little face flips
  between floor and ceiling over spikes. Off by default (`widgetGame`), drawn only while played on
  screen. Spikes on the other side always leave the time to switch (`spawn`).

- La Roue (0.11.0, the user's idea): roulette-like double or nothing with **play chips only** (no
  money, nothing to buy). Red / black ×2, green ×14 on 15 cases. Tarot was also suggested: not done yet.

## Notes (0.12.0)

- The user's request: note something in game without Alt+Tab, and put things on a date so they
  aren't forgotten. A shortcut (Ctrl+Alt+N) shows the island over the game, takes the keyboard,
  Entrée saves and gives the focus back to the game (`SetForegroundWindow` on the remembered window,
  nothing touches the game's process). Works with borderless (« plein écran fenêtré »); an
  **exclusive** fullscreen game may minimise when Lagon takes the focus: Windows' rule, not fixable
  without hooking the game (forbidden).
- Dates are read from the text the user types (no date picker to click in game); the preview line
  under the field says what was understood. The text is kept as typed.
- Reminders are page-side timers (no polling), date-only notes at midnight of their day, held while
  Lagon is hidden over a fullscreen game (shown when it leaves).

- Delivery tracking (0.13.0): Uber Eats & co. have no API for customers (only merchants / Uber
  Direct); using the user's Uber session against their private API was ruled out (terms, fragile,
  a secret to keep). The user types the arrival time from their app instead: a bike timer.

- Seniority rank (0.14.0, the user's idea after GTA 6's « profil criminel » icons): the badges are
  **Lagon's own drawings** (Rockstar's icons can't be shipped in a public app), names of our own
  (a growing « casier »), thresholds fast at first (1 day, 1 week) because Lagon is new, then
  Nitro-like. Age = creation date of `%APPDATA%\Lagon` for older installs.
- 0.16.2: the ranks became card "rarities" (the user's idea after trading-card rarity stamps): Basique,
  X, Méga X, Turbo, Ultra, MAX, Secrète. Common words and our own drawings; "VMAX" was left out (a
  trademark), no card game's logo copied.
- 0.16.4: testers found the seven drawings didn't share one look. One art direction now, the user's pick
  (the metal X): a thick letter (B, X, MX, T, U, MAX, S), a light-to-dark gradient, a dark outline and a
  glint; only the colours change (stone, metal, violet, gold, ice blue, red, holographic).
- 0.17.0: replaced by the user's next idea: one badge that evolves like a star (sun -> white -> blue ->
  violet pulsar (renamed from "supergiant", too close to the blue giant) -> supernova -> black hole), minimalist and premium after a reference picture (flat
  shapes, an orbit ring, four-point sparkles), colours richer at each step.
- 0.17.2: the badge no longer replaces the little face (the user: a bad idea); it sits top left of the
  open card instead.

- Render progress of editing apps (2026-11-26, set aside): After Effects 2025 exposes nothing from outside
  during a render (custom-drawn render queue invisible to UI Automation, fixed title, output file and
  per-frame log written only at the end — tested on the user's PC). Possible: aerender launched by Lagon
  (stdout PROGRESS), or a "finished" pop-up. DaVinci Resolve: external scripting is Studio-only (free
  21.1 removed scripting). AME logs give outcomes only. Taskbar progress of other apps can't be read.

- **Voice commands removed (0.20.0, 2026-11-29, the user's choice)**: the voice clip (0.15.0, « Lagoune
  clip moi ça ») and the voice assistant (0.19.0, « Lagoune t'es là ? ») are gone, with the helper's
  System.Speech listener, its sounds and their settings (old saved values are dropped at load). Don't
  bring them back without the user asking. What stays: the Clips tab (newest NVIDIA clip, Regarder /
  Dossier) and its "Tester le clip" button, which presses **only** the user's NVIDIA save shortcut (read
  from NVIDIA's registry settings), 4 s cooldown: the one exception to "no simulated input", chosen by
  the user on 2026-11-26 (NVIDIA has no API to save the instant replay; Stream Deck plugins also simulate
  the shortcut).
- **No Windows user name in the published program (0.20.0)**: Rust writes source paths into the .exe;
  `build.ps1` sets `CARGO_ENCODED_RUSTFLAGS=--remap-path-prefix=<user folder>=~`, so `C:\Users\<name>\…`
  becomes `~\…`. Up to 0.19.2 the published Lagon.exe contained it. Docs write paths with
  `%USERPROFILE%`, never the user's name.

## Gages (0.21.0)

- The user's and their friend's idea: a room with the people in the same Valorant game, a wheel for the
  condition and one for the gage, counted until the end of the game. **One rule for everyone** (user's
  choice, 2026-12-05), not one per player. Max 4 rules, max 10 players.
- Counting is done by people (+1 by anyone for anyone): nothing listens to the micro (removed in 0.20.0)
  and nothing touches the game (Vanguard). Some conditions are counted automatically **after** the game
  from each player's own HenrikDev key (their own last match only), never during the game.
- The room lives on the user's Cloudflare relay (Durable Objects, free plan) and is forgotten 12 h after
  the last change. The WebSocket is in the page, not in Rust (no TLS WebSocket in Rust, simpler code).
- Mockup first (2026-12-05), validated before coding; everyone is expected to have Lagon (« la
  domination de Lagon »), so no web page for people without it.

## Valorant tip (0.22.0)

- The user's request: after a game, one short thing to try next game, from the stats. Fixed rules in the
  page, no AI (free, offline, instant, predictable). One tip only, the most important. Ranked games only
  (the loop only sees those). Thresholds for the user's level (Immortal), not a beginner's. Texts short
  enough never to be cut by « … ».
- Ranks of the players **during** a game: not done and not planned (the official API and HenrikDev don't
  have it; the local Riot client API way is a grey zone Riot forbids for hidden info). After the game the
  10 players' ranks are in the match data: set aside by the user (2026-12-05).

## Stretched screen (0.23.0)

- The user plays stretched (1280×960) and wanted one click instead of Windows' Display settings. Lagon
  changes the **desktop** resolution only, like Windows' settings do: nothing touches the game
  (Vanguard). The stretched mode is not saved, so a restart always brings the normal one back.
- Default shortcut Ctrl+Alt+S, not Ctrl+Alt+E: on a French keyboard AltGr = Ctrl+Alt and AltGr+E types €.
- The black bars vs stretched image is the GPU's scaling setting (NVIDIA / AMD panel, "Plein écran"),
  not something Lagon sets.
- 0.23.1: the choices come from the user's own screen (every size it offers), not a fixed list, so each
  friend picks what fits their monitor. Lagon can't create a size (ChangeDisplaySettings only takes
  existing modes): a custom one is made first in the NVIDIA / AMD panel, then it shows up in the list.

## Accounts and keys

- **Twitch**: Lagon's own public Client ID (device-code flow), same for everyone; the "own Client ID"
  field was removed (0.5.6). Tokens DPAPI-encrypted in `twitch.dat`.
- **Valorant (HenrikDev)**: each person uses their **own** free key, typed in Lagon (`valorant.dat`,
  DPAPI). The user decided **not** to embed or share a key (exposure, shared 30 req/min limit,
  HenrikDev rules). A relay holding a production key is the way if this changes.
- **Discord**: local RPC pipe; only the app owner + up to 50 testers (Discord dev portal "App
  Testers") can authorize while Discord hasn't approved the app. The client secret lives only in the
  Cloudflare relay (set by the user with `wrangler secret put`). All scopes are asked in **one**
  authorization; adding a scope later forces existing users to re-authorize once (the "Autoriser"
  banner) — group new Discord permissions in one release. Only the DM **sender name** is shown, never
  the text; reading DMs with a user token (self-bot) is forbidden.
- Discord RPC voice states carry only `mute`, `deaf`, `self_mute`, `self_deaf`, `suppress` (+ `nick`,
  `volume`, `pan`, `user`): **no** `self_stream` / `self_video` (tested live on 2026-11-23 while the
  user streamed). "Who is streaming" can't be shown; starting a stream or watching one isn't possible
  either (approved-apps-only commands, no video in any API).
- Reading Windows notifications (UserNotificationListener) does not work for an unpackaged app:
  tested, the list comes back empty.
- **OBS**: obs-websocket v5 on 127.0.0.1:4455, password typed in Lagon (`obs.dat`, DPAPI).
- Updates: signed with the user's own key (`%USERPROFILE%\.tauri\lagon-updater.key`). Losing it
  means installed copies can't update any more.

## Bugs worth remembering

- At logon Lagon could start **without the APPDATA variable**: settings, Twitch and Valorant looked
  lost. `settings::data_dir()` now asks Windows (`SHGetKnownFolderPath`) — never go back to env vars.
- Screen choice buttons were bound before being inserted in the page: `bindChoice` looks the group up
  at click time.
- Keyboard layout changes inside one language (FRA (US) ↔ FRA (FR)) need the whole HKL compared.
- The hover scale grew from the right corner because `transform: translateX(-50%)` was combined with
  `scale`: the island is centred with the `translate` property instead.
- Tiles need `min-width: 0` or a long text widens the grid past the card (Valorant leaderboard line).
- Discord mute/deafen icons: thin broken outlines looked "half hidden" at 14 px; they are solid shapes
  now, and the deafen icon has no dark gap (it carved the earcup).
- Pop-ups in the closed bar keep the bar's width (text centred) and only grow, softly, if the text
  doesn't fit; resizing to every message was disturbing. They never cut text with "…" (it hurt
  understanding): wider first, then several lines (0.7.7). The needed width is measured on the hidden
  `.o-measure` copy on one line, never on the shown text: once that text ends with "…" it measures
  only its visible part (long Discord names stayed cut, 0.8.0).
- Pinned stats measured while the bar was open (strip hidden) gave a width of 0: the music then
  covered them once closed (0.10.2). `renderBarStats` shows the strip invisibly for the measure.
- app.js is a classic (non-strict) script: a `function name()` inside a bare `{ }` block leaks to the
  whole file. La Roue's `render()` replaced the music `render()` and the bar never showed music
  (0.11.0). Self-contained sections (the mini-games) are `(() => { … })();` functions.
- Focusing a field while the island is still growing (quick note, 0.12.0) made the browser scroll
  `#island` (overflow hidden is still scrollable): the whole bar stayed shifted, no clock, no face, a bit
  of the next tab showing. Use `focus({ preventScroll: true })`; `#island` and `.full` reset any scroll
  (0.12.1).
- Windows' "hide pointer while typing" (on for the user) made `cursor_shown()` false at every key:
  Lagon took it for a game aiming and closed the bar while typing a note (0.12.2). While Lagon has the
  keyboard (`island.keyboard`), a hidden pointer counts as shown.
- PC tab, FPS counter off (the default): `.fps-tile { display: none }` lost to the later
  `.tile { display: flex }`, the empty FPS tile took a place and pushed Ping onto a third row outside
  the card (a tester saw only some tiles, the user — counter on, 4 columns — saw all). The rule is now
  `.pc:not(.with-fps) .fps-tile`, and `.pc` scrolls if the tiles ever don't fit (0.19.2).
- Windows "Text size" above 100 %: WebView2 scales the page by it, but the window and the hover zone
  only follow the screen scale. `place_window` sets the webview zoom to island size / text size
  (`text_scale()`, re-read every 2 s), so Lagon keeps its size whatever the text size (0.19.2).
- `let` variables used before their declaration line throw (TDZ) during the first `render()`: declare
  shared state at the top of app.js.

## Backlog

The testers' batches (1–4) and the other ideas, with their status, live in
[`SUIVI-LOTS.md`](../SUIVI-LOTS.md) at the project root (in French, for the user). Keep only the
*why* of decisions here.
