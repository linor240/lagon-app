# Architecture

Lagon is a "notch" at the top of a Windows screen: a closed pill (song / lyrics, clock, little face,
pop-ups, pinned stats) that opens into a 540×228 card with tabs (music, sound, PC, screen time,
Twitch, OBS, Valorant, Discord) and settings.

```
┌───────────────────────── Lagon.exe (Tauri 2, Rust) ─────────────────────────┐
│ main.rs  window · hover · settings · loops · commands · events · tray       │
│  ├ settings.rs  defaults / validation / %APPDATA%\Lagon\settings.json       │
│  ├ win32.rs     cursor, known folders, global shortcuts, DPAPI               │
│  ├ helper.rs ───── stdin/stdout JSON lines ──▶ LagonHelper.exe (C#, WinRT)   │
│  ├ lyrics.rs    LRCLIB              ├ usage.rs   screen time (usage.json)    │
│  ├ twitch.rs    Twitch Helix        ├ valorant.rs HenrikDev API              │
│  ├ discord.rs   local Discord RPC pipe + relay (Cloudflare) for sign-in      │
│  ├ obs.rs       OBS WebSocket v5 (127.0.0.1:4455)                            │
│  └ updater      tauri-plugin-updater → GitHub latest.json (signed)           │
│                                                                               │
│  WebView2 window "main"  ◀── bridge.js defines window.lagon ──▶ renderer/   │
│     invoke(command)  /  listen(event)          index.html · app.js · style.css │
└───────────────────────────────────────────────────────────────────────────────┘
```

## How the pieces talk

- **Page → app**: `window.lagon.someCall()` (bridge.js) → `invoke('some_command')` → a
  `#[tauri::command]` in main.rs.
- **App → page**: `emit(app, "feature:event", json)` → `window.lagon.onSomething(fn)`. On load the
  page calls `page_ready`, and the app re-sends the current state of every feature.
- **App ↔ helper**: text commands on the helper's stdin (`media 1`, `stats 1`, `pause 1`…), JSON lines
  back (`{"t":"media",…}`), dispatched by `on_helper_line` in main.rs. See helper.md.
- Each feature has its own state struct behind a `Mutex` in the managed `Lagon` struct and, for
  network features, its own background thread (loop) started in `.setup()`.

## The window

- One transparent, undecorated, always-on-top, non-focusable, taskbar-less window of 800×456 (room for
  the big 720×420 card of the settings / welcome screen) at the
  top of the chosen screen (`place_window`, re-checked every 2 s). The page is zoomed by the island
  size setting divided by the Windows "Text size" (Accessibility, registry `TextScaleFactor`):
  WebView2 multiplies the page by that text size on top of the screen scale, so without the division
  the card overflowed the window and the hover zone was off (0.19.2).
- **Click-through** except over the island: a 30 ms cursor poll (`hover_tick`, no mouse hook) compares
  the cursor with the island's shape (sizes sent by the page with `set_sizes`) and toggles
  `set_ignore_cursor_events`; it emits `island:hover`. When a game hides the pointer, the island
  ignores the mouse.
- It never takes the keyboard focus (games keep it), except while typing in a settings field or
  recording a shortcut (`keyboard(true)`).
- All window changes go through Tauri (it re-applies its own idea of the styles).

## Rules that keep it working

- **Never hold a state lock while emitting or calling a window method** (window calls run on the main
  thread, which may be waiting for that lock). Compute in a block, drop the guard, then emit.
- Fullscreen app in front + `hideInFullscreen`: the window hides and `paused` stops the loops
  (helper `pause 1`); only the fullscreen check and a slow foreground check keep running.
- Secrets (tokens, keys, passwords) are DPAPI-encrypted `.dat` files in `%APPDATA%\Lagon`, never
  sent back to the page, never logged.
- The page has a strict CSP (`img-src 'self' data:`, no inline scripts/styles): remote images
  (Discord avatars, agent portraits) are downloaded by Rust and sent as `data:` URLs.
- Network text goes into the page with `textContent`, never `innerHTML` (innerHTML only for the
  app's own SVG constants).

## Data on disk

`%APPDATA%\Lagon\` (resolved with `SHGetKnownFolderPath`, see decisions.md): `settings.json`,
`usage.json` (30 days of screen time), `notes.json` (Notes tab), `twitch.dat`, `valorant.dat`, `discord.dat`, `obs.dat`.
Installed app: `%LOCALAPPDATA%\Lagon\Lagon.exe` + `LagonHelper.exe`, started at logon by the HKCU Run
key "Lagon".
