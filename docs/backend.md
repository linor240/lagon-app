# The Rust app (`src-tauri\`)

Line numbers are approximate (2026-11-22, v0.7.6); search for the section comments
`// ---------------- name ----------------` in `main.rs`.

## Files

| File | Role |
|---|---|
| `main.rs` (~2450 l.) | everything that isn't a self-contained module: window, hover, settings commands, helper messages, each feature's state + loop + commands, tray, setup |
| `settings.rs` | `defaults()` (one `json!`), `valid(key, value)` whitelist, `load()` / `save()` (atomic rename), `data_dir()`, `hotkey_ok()` |
| `win32.rs` | `cursor()`, `cursor_shown()`, `roaming_app_data()`, `focus()`, global shortcuts thread, DPAPI `protect` / `unprotect` |
| `helper.rs` | starts / restarts `LagonHelper.exe` (rebuilds it with `csc.exe` if the .cs is newer), `send(cmd)` |
| `lyrics.rs` | LRCLIB (`https://lrclib.net/api/…`), exact match then search, synced preferred, memory cache |
| `usage.rs` | screen time per app per local day, 30 days, gaps > 30 s not counted, `usage.json` |
| `twitch.rs` | device-code sign-in, Helix stats, `twitch.dat`; built-in public `BUILTIN_CLIENT_ID` |
| `valorant.rs` | HenrikDev `v3/mmr`, `v2/mmr-history`, `v4/match`, agent portraits (valorant-api.com), `valorant.dat` |
| `discord.rs` | named pipe `\\.\pipe\discord-ipc-0..9` (non-blocking via `PeekNamedPipe`), scopes, relay exchange/refresh, avatars (cdn.discordapp.com only), `discord.dat` |
| `obs.rs` | obs-websocket v5 client (tungstenite, sha2 auth), `obs.dat` |
| `notes.rs` | `notes.json` (the Notes tab): `load()`, `save()` keep only well-formed notes (id, text ≤ 300 chars, date `YYYY-MM-DD`, time `HH:MM`, done, rem, at), 500 max |
| `bridge.js` | injected before the page: builds `window.lagon` on `__TAURI__` (invoke / listen), then calls `page_ready` |

`tauri.conf.json`: window created in code (`windows: []`), `frontendDist: ../renderer`, bundle NSIS
per-user (fr/en), resource `../helper/LagonHelper.exe`, `createUpdaterArtifacts: true`, updater
endpoint `https://github.com/linor240/lagon/releases/latest/download/latest.json`, passive install.
`capabilities/default.json`: `core:default` only (the page uses our commands, no plugin from JS).

## main.rs sections

| ~Line | Section |
|---|---|
| 1 | constants: `WIN_W 800`, `WIN_H 456` (fits the big settings card), `EDGE 16`, `HUD_WATCHERS` (setting → helper watcher) |
| 122 | start with Windows (HKCU Run) |
| 150 | settings → helper commands (`helper_commands`), `helper_needed` |
| 198 | helper start / restart (2 s), `apply_widgets` |
| 297 | now playing: `on_helper_line` dispatch, lyrics thread, `media_command` |
| 352 | sound, app icons, `sys_command` (only well-formed commands), `get_usage` |
| 434 | window, hover, visibility: `place_window`, `hover_tick`, `set_hovered`, `set_keyboard`, `set_paused`, `apply_visibility` |
| 641 | page commands; shortcuts (`hotkey_spec`, `HOTKEYS`, `apply_hotkey`, `on_hotkey`, `hotkeys_pause`); `change_setting` (side effects of each setting); `get_displays`; `page_ready` |
| 908 | Discord |
| 1358 | OBS |
| 1686 | updates |
| 1803 | Twitch |
| 2031 | Valorant |
| 2205 | setup: `create_window`, `create_tray`, usage timers, `main()` |

### State

`Lagon` (managed): `state: Mutex<State>` (settings, last media/audio, icons, usage, `island`,
fullscreen, paused, quitting), `twitch`, `valo`, `discord`, `obs`, `update` (one `Mutex` each),
`helper`, `gpu_on`, tray items (`login_item`, `focus_item`), `hotkey_thread`. `lagon(app)` gets it,
`lock(&l)` locks `state` (poison-tolerant).

### Background threads

| Loop | Period | Notes |
|---|---|---|
| `watch_hover` | 30 ms (+ `place_window` every 2 s) | hover, click-through, face eyes; every 2 s (not paused) reads Windows' mode + accent colour (`windows_theme_value`, registry) and emits `theme:windows` on change |
| hotkey thread | messages | `RegisterHotKey` ids 1–6 (focus, Discord mic, Discord deafen, reload, quick note, stretched screen) |
| `twitch_loop` | 5 s tick; fetch every 60 s | offline: light "live?" check, full numbers every ~5 min; token validated hourly |
| `valorant_loop` | 5 s tick; MMR every 180 s | history + match details only for a new game |
| `discord_loop` | retries every 10 s | `discord_sign_in` then `discord_session` (events, 5 s channel re-check) |
| `obs_loop` | retries every ~10 s | `obs_session`; stream status every 2 s while live/recording |
| `update_loop` | 30 s after start, then 6 h | `update_check_now` |
| usage timers | 10 s credit, 60 s save | |

All loops idle while their widget is off or Lagon is paused (fullscreen).

### Commands (page → app)

media/sys: `media_command`, `sys_command` (whitelist `SYS_COMMANDS`: master, mute, app, appmute, stats, fps, fpscheck, fpsgrant), `get_usage` · window: `set_sizes`, `set_open`, `keyboard`,
`face_active`, `get_displays`, `windows_theme`, `page_ready`, `relaunch` · settings: `get_settings`, `set_setting` ·
shortcuts: `hotkeys_state`, `hotkeys_pause` · Twitch: `twitch_status`, `twitch_connect`,
`twitch_disconnect` · Valorant: `valorant_state`, `valorant_set_key`, `valorant_clear_key`,
`valorant_open_dashboard` · Discord: `discord_state`, `discord_connect`, `discord_disconnect`,
`discord_toggle_cmd`, `discord_reauthorize` · OBS: `obs_state`, `obs_set_password`,
`obs_clear_password`, `obs_scene`, `obs_toggle_mic` · updates: `update_state`, `update_check`,
`update_install` · notes: `notes_get`, `notes_save`, `note_quick_end(restore)` · screen: `res_state`, `res_toggle` · clips: `clip_keys`, `clip_test`, `clip_last`, `clip_open("play"|"folder")` (the path never comes from the page).

**Clips** (section `// ---- clips ----`): "Tester le clip" (Clips tab) → `clip_test` → `clip_now` (4 s
cooldown, `LAST_CLIP`) presses NVIDIA's "save instant replay" keys read from
`HKCU\Software\NVIDIA Corporation\Global\ShadowPlay\NVSPCAPS` (`DVRHKeyCount` + `DVRHKey0..n`, 4-byte LE
virtual-key codes; Alt+F10 if missing) with `win32::press_keys` (keybd_event). Event `clip:sent`, then
`watch_clip` polls NVIDIA's folder (`DefaultPathW` in the same key, else Videos\NVIDIA; the folder and one
level of game folders) every 0.7 s for 15 s: a newer .mp4 whose size stopped growing → `clip:saved {game,
name, at, size}`, else `clip:failed`. `clip_keys` → `{keys, nvidia}` for the tab. The voice commands
(voice clip 0.15.0, voice assistant 0.19.0) were removed in 0.20.0.

**Quick note** (`quick_note`, shortcut id 5, section `// ---- notes ----`): remembers the window in
front (`win32::foreground`), sets `note_mode` (`apply_visibility` then shows the island even over a
fullscreen app), `set_keyboard(true)`, emits `notes:quick` true. Pressed again: `note_end` + `notes:quick`
false. `note_end(restore)`: keyboard off, focus back to the remembered window if `restore`, visibility
re-applied (hidden again over the game).

**Gages** (`gages_match`, next to the Valorant commands, 0.21.0): the player's very last game, any mode
(`valorant::gages_match`, `/valorant/v4/matches/{region}/{platform}/{name}/{tag}?size=1`, blocking call in
`spawn_blocking`, no lock held) → `{ok, match: {matchId, endMs, mode, map, kills, deaths, won, draw,
firstDeaths}}` or `{ok: false, error: noid|nokey|badkey|notfound|limited|net}`. Only called by the page when a
Gages game ends (retried every minute, 8 times max, while the API doesn't have the game yet). The room
itself is not in Rust: the page holds the WebSocket (see renderer.md, site-and-relay.md).

Every command needs: the function, an entry in `generate_handler!`, a wrapper in `bridge.js`.

### Events (app → page)

`media:state`, `media:lyrics`, `sys:audio`, `sys:stats`, `sys:fps` (helper's fps / fpsaccess / fpsgrant lines), `sys:hud`, `face:away`, `face:look`,
`island:hover`, `island:paused`, `theme:windows`, `settings:changed`, `hotkeys:state`, `twitch:status`, `twitch:stats`,
`valorant:state`, `discord:state`, `discord:dm`, `discord:voice`, `discord:voiceset`,
`discord:avatar`, `obs:state`, `obs:alert`, `update:state`, `update:available`, `notes:quick`, `clip:sent`, `clip:saved`, `clip:failed`, `res:state`.

**Screen resolution** (section `// ---- screen resolution ----`, 0.23.0): the "Écran" tile (PC tab) and
shortcut id 6 (`resHotkey`) call `res_toggle_now` (blocking, `spawn_blocking` / own thread, `RES_BUSY`
try-lock so two presses don't overlap). Primary screen only (`win32::screen_res` / `saved_res` /
`screen_modes` / `set_screen_res` / `reset_screen_res`, raw `EnumDisplaySettingsW` /
`ChangeDisplaySettingsExW` with our own 220-byte `DevMode`, size checked by a unit test). To stretched
(`res_target`: `stretchRes` if the screen has that size, else `res_pick` = the closest size of the same
shape, then the closest shape; 0.23.1): same Hz if the mode exists, else the highest; **not saved** (flags 0, gone after a
restart). Back: `ChangeDisplaySettingsExW(NULL, NULL)` = Windows' saved mode, unless that saved mode is
the stretched one (the user had set it in Windows' settings), then the mode from before the switch
(`RES_BEFORE`), else the biggest mode, is set and saved. A rotated primary screen lists no mode (filter
orientation 0): the tile says « indispo ».
Then `place_window` and `res:state {w, h, hz, target, chosen, stretched, supported, sizes, native, changed, fromKey, error?}`
(`sizes`: every size of the screen but its biggest/native one, biggest first: the choices of the settings)
(error: read | unsupported | failed). `cargo test list_modes -- --ignored --nocapture` prints the PC's
modes (read only).

## Features in short

- **Twitch**: scopes `moderator:read:followers channel:read:subscriptions`; stats = live, viewers,
  startedAt, title, game, followers, today, subs.
- **Valorant**: `summary()` = rank, RR, last change, peak, today's W/L; `match_details()` = map,
  agent, score, K/D/A, HS %, ACS, legs %, ADR, firstDeaths / firstBloods (`first_kills`, shared with
  `gages_match`), abilities, teamDamage (one request per new game); agent portrait fetched once, cached.
- **Discord**: `DiscordState` (status off|noclient|signedout|authorizing|connected, members, mute,
  deaf, dms, control…). The page asks via flags (`want_auth`, `want_toggle`, `sign_out`) that the
  session loop picks up. Scopes `rpc rpc.voice.read rpc.voice.write rpc.notifications.read identify`
  (fallback without notifications). Avatars: memory only, max 150, sent once (`discord:avatar`).
- **OBS**: `ObsState` (status off|noobs|needpass|badpass|connected, live/rec durations, kbps, dropped %,
  mic, scenes). Dropped-frame alert > 5 % at most once a minute.
- **Updates**: `UpdateState` (idle|checking|uptodate|available|downloading|error); install stops the
  helper first; signature checked by the plugin.
- **Shortcuts**: spec `"ctrl+alt+f"` (ctrl/alt/shift + a–z, 0–9, F1–F12), `HOTKEY_STATE` reports
  ok / taken (another app) / off.

## Adding a setting

1. `settings.rs`: default in `defaults()` + rule in `valid()` (unknown or invalid saved values are
   dropped at load).
2. Side effects (if any) in `change_setting` (main.rs), e.g. `apply_helper_settings`, `place_window`.
3. The page: a control with `data-setting="key"` (see renderer.md) and its use in app.js.
