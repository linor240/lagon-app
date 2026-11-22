# History and decisions

Why things are the way they are. Read before "simplifying" something.

## Product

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

## Games and Vanguard

- Lagon never touches a game's process (no injection, no memory reading, no simulated input):
  everything goes through Windows APIs, local apps' official APIs (Discord RPC, OBS WebSocket) or
  web APIs. Keep it that way. An in-game FPS counter is only acceptable through Windows' own
  measurements (ETW / PresentMon-style, needs admin), never by hooking the game.
- While a game hides the pointer (aiming), the closed bar ignores the mouse (no opening, click-through):
  `win32::cursor_shown()`.
- `hideInFullscreen`: Lagon hides and pauses its loops while a fullscreen app is in front. Exclusive
  fullscreen games always cover it anyway; borderless works.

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
  doesn't fit; resizing to every message was disturbing.
- `let` variables used before their declaration line throw (TDZ) during the first `render()`: declare
  shared state at the top of app.js.

## Backlog (from the user's testers, 2026-11-22)

Done in 0.7.6 (batch 1): last tab remembered, Shortcuts tab (record / defaults / reset / reload),
pop-ups sized to the bar, stats pinned in the closed bar. Open question: "remove the name in the
Windows tray arrow" — tooltip or the "Lagon" title of the tray menu? Ask the user.

- Batch 2 (look): follow Windows light/dark + accent colour; OLED care (very slow pixel shift of
  static white elements, slowly moving colour halos); 4 styles for the little face; new logo (needs
  the user's input).
- Batch 3 (structure): osu!-style settings (big panel, endless scrolling list on the right,
  categories lighting up on the left) and fewer, regrouped categories; widget order by drag and
  drop; first-launch setup screen to pick modules.
- Batch 4: an original one-key endless mini-game (toggle); in-game FPS (ETW, admin).
- Other ideas offered: Twitch alerts (follow/sub/raid), clip button, stream marker, OBS start/stop
  and replay buffer, last 5 Valorant games, daily goal, session stats, Windows mic mute, timer /
  Pomodoro, weather, weekly screen-time report.
