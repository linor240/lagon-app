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
| hotkey thread | messages | `RegisterHotKey` ids 1–5 (focus, Discord mic, Discord deafen, reload, quick note) |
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
`update_install` · notes: `notes_get`, `notes_save`, `note_quick_end(restore)` · voice clip: `voice_state`, `clip_test`, `clip_last`, `clip_open("play"|"folder")` (the path never comes from the page).

**Voice clip** (section `// ---- voice clip ----`, 0.15.0): the helper's `voice` messages → `on_voice`; a
phrase heard with confidence ≥ 0.75 while `voiceClip` is on → `clip_now` (4 s cooldown) presses NVIDIA's
"save instant replay" keys read from `HKCU\Software\NVIDIA Corporation\Global\ShadowPlay\NVSPCAPS`
(`DVRHKeyCount` + `DVRHKey0..n`, 4-byte LE virtual-key codes; Alt+F10 if missing) with `win32::press_keys`
(keybd_event). Events `voice:state`, `voice:heard`, `clip:sent`. Then `watch_clip` (0.15.2) polls NVIDIA's
folder (`DefaultPathW` in the same registry key, else Videos\NVIDIA; the folder and one level of game
folders) every 0.7 s for 15 s: a newer .mp4 whose size stopped growing -> `clip:saved {game, name, at, size}`,
else `clip:failed`: the pop-up only says "Clip enregistré" once the file is really there.

**Voice assistant** (same section, 0.19.0, setting `voiceAssistant`): `wake` ≥ 0.78 (0.82 in 0.19.0) → `listen_open`
(`chime wake`, `voice:listen {on:true}`, a 6 s timer that only acts if `listen_gen` is unchanged →
`chime bye`, `voice:listen {on:false}`). A command alone (`direct:false`) counts only inside the window
and ≥ 0.70; « Lagoune <command> » (`direct:true`) any time, ≥ 0.75. `clip` needs `voiceClip`, the others
`voiceAssistant`; refused inside the window → `chime no` + `voice:listen {on:false, cmd, ok:false}`
(said directly while the window is closed: ignored silently). A clip within 4 s of the last one does
nothing (no sound). Turning `voiceAssistant` off closes the window (`listen_stop`).
Diagnostics (0.19.1): `note_heard` keeps the last phrase `{cmd, direct, conf, why: ok|low|closed|off,
min, at}` (scores under 0.5 skipped, "closed" under 0.70 skipped) and the helper's last `restart` in
`VoiceState`; both go out in `voice_value()` (`voice:state`), shown under Réglages › Assistant vocal. Done → helper `mplay`
`mpause` `mnext` `mprev` `vol up|down` or `clip_now`, then `listen_close` (`chime ok`, `bye` for cancel)
and `voice:listen {on:false, cmd, ok:true}`. Sounds only with `voiceChime`.

**Quick note** (`quick_note`, shortcut id 5, section `// ---- notes ----`): remembers the window in
front (`win32::foreground`), sets `note_mode` (`apply_visibility` then shows the island even over a
fullscreen app), `set_keyboard(true)`, emits `notes:quick` true. Pressed again: `note_end` + `notes:quick`
false. `note_end(restore)`: keyboard off, focus back to the remembered window if `restore`, visibility
re-applied (hidden again over the game).

Every command needs: the function, an entry in `generate_handler!`, a wrapper in `bridge.js`.

### Events (app → page)

`media:state`, `media:lyrics`, `sys:audio`, `sys:stats`, `sys:fps` (helper's fps / fpsaccess / fpsgrant lines), `sys:hud`, `face:away`, `face:look`,
`island:hover`, `island:paused`, `theme:windows`, `settings:changed`, `hotkeys:state`, `twitch:status`, `twitch:stats`,
`valorant:state`, `discord:state`, `discord:dm`, `discord:voice`, `discord:voiceset`,
`discord:avatar`, `obs:state`, `obs:alert`, `update:state`, `update:available`, `notes:quick`, `voice:state`, `voice:heard`, `voice:listen`, `clip:sent`, `clip:saved`, `clip:failed`.

## Features in short

- **Twitch**: scopes `moderator:read:followers channel:read:subscriptions`; stats = live, viewers,
  startedAt, title, game, followers, today, subs.
- **Valorant**: `summary()` = rank, RR, last change, peak, today's W/L; `match_details()` = map,
  agent, score, K/D/A, HS %, ACS (one request per new game); agent portrait fetched once, cached.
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
