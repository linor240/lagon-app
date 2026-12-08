# Lagon

A notch at the top of the Windows screen: what's playing (with synced lyrics), volume per app,
PC stats, screen time, pop-ups (volume, brightness, Caps Lock, keyboard language, battery, network,
Bluetooth headset) and a little face when nothing plays. Built with Tauri (Rust + the WebView2
engine that ships with Windows) and a small native C# helper.

## Build and run

Needs Rust (`rustup`, MSVC toolchain) and Visual Studio C++ Build Tools. The C# helper is compiled
with the compiler built into Windows (.NET Framework 4), nothing to install for it.

```powershell
.\build.ps1              # -> Lagon.exe (and helper\LagonHelper.exe)
.\Lagon.exe
.\build.ps1 -Installer   # also an installer to share (needs: cargo install tauri-cli)
```

Rust's build files go to `%LOCALAPPDATA%\lagon-build`: the project path is too long for
Microsoft's linker (260-character limit). Set `$env:LAGON_TARGET_DIR` to use another folder.

The installer (`Lagon_<version>_x64-setup.exe`) installs for the current user, no admin needed,
with the helper next to `Lagon.exe`. It isn't code-signed, so Windows SmartScreen asks to confirm on
first launch ("More info" → "Run anyway").

## Website

`site/` is the presentation page (static, for GitHub Pages): `index.html`, `site.css`, `site.js`,
screenshots in `site/img/`, and `site/demo/`, a copy of the real interface running on made-up data
(`site/demo/stub.js`) so visitors can try it by hovering. After changing `renderer/`, run
`site\update-demo.ps1` to refresh the demo. Set `GITHUB_REPO` at the top of `site/site.js`: the
download buttons then always point to the newest installer of that repository's releases.

Online: https://linor240.github.io/lagon/ (public repo `linor240/lagon` = the `site/` folder only, which
is its own git repository; the app's source stays here, unpublished). To publish a new version:

```powershell
# 1) raise "version" in src-tauri\tauri.conf.json and src-tauri\Cargo.toml (e.g. 0.7.1)
.\build.ps1 -Installer
gh release create v0.7.1 dist\Lagon_0.7.1_x64-setup.exe dist\Lagon_0.7.1_x64-setup.exe.sig dist\latest.json --repo linor240/lagon --title "Lagon 0.7.1" --notes "…"
```

`latest.json` must be in every release: installed copies (0.7.0 and later) read it from the latest
release to offer the update. The installer is signed with `%USERPROFILE%\.tauri\lagon-updater.key`
(never published, keep a backup: without it, installed copies can't be updated any more); the
matching public key is in `tauri.conf.json` (`plugins.updater.pubkey`).

The site picks it up by itself. After changing the site: `git -C site commit -am "…"` then `git -C site push`.

## Layout

- `renderer/` — the notch interface (HTML, CSS, JS). Talks to the app only through `window.lagon`.
- `src-tauri/src/` — the app:
  - `main.rs`: window, hover detection, settings, widgets, pop-ups, fullscreen hide/pause, tray, commands
  - `bridge.js`: defines `window.lagon` on top of Tauri's IPC (injected before the page runs)
  - `helper.rs`: starts the helper, feeds it commands, reads its JSON lines; rebuilds it if the .cs is newer
  - `settings.rs`, `usage.rs` (screen time), `lyrics.rs` (LRCLIB), `twitch.rs` (sign-in, channel
    numbers), `valorant.rs` (rank, RR, last match from HenrikDev), `discord.rs` (local Discord RPC:
    voice channel, mute/deafen, DM sender), `obs.rs` (OBS WebSocket), `win32.rs` (cursor, focus,
    known folders, global shortcuts, DPAPI encryption)
- `helper/LagonHelper.cs` — one native process for what Windows provides: now playing (media
  session), volume (Core Audio), PC stats (PDH, NVIDIA NVML, ping), foreground app and idle time,
  pop-up watchers, fullscreen detection, app icons. Commands on stdin, JSON lines on stdout
  (protocol at the top of the file).
- `relay/` — Cloudflare Worker that keeps the Discord app's secret (token exchange for sign-in).
- `site/` — the public website (its own git repository), `dist/` — built installers.
- `docs/` — detailed documentation (for AI agents; index in `CLAUDE.md`).

Settings and screen time: `%APPDATA%\Lagon\settings.json` and `usage.json` (30 days kept).

## Features

- Hover (or click, see settings) to open; it also opens for a few seconds when a new song starts.
- Pages: Music (controls, seekable progress, synced lyrics), Sound (master + per-app volume, wheel
  over a slider, click an icon to mute), PC (CPU, GPU, GPU temperature, RAM, VRAM, ping; collected
  only while the page is open), Screen time (today, last 7 days, top 5 apps).
- Screen time counts while you use the PC: no input for the chosen delay = away, unless the app in
  front plays sound; locked/asleep never counts.
- Little face when nothing plays: blinks, winks, glances, follows the mouse, smiles; after the
  chosen delay it slides to the centre and sleeps, then wakes up surprised.
- Settings (gear, top right, only when open), by category: Bar (hover/click, position, size, screen,
  attached/floating, opaque/glass + opacity, focus mode, stats pinned to the closed bar, start with
  Windows, update), Music, Sound, PC, Screen time, Twitch, OBS, Valorant, Discord, Little face,
  HUD & popups (one switch each), Shortcuts, Performance (hide and pause in fullscreen, GPU).
  Each widget's on/off switch sits at the top of its own category; off = tab hidden and its background
  work stopped, and the category's options are greyed out.
- Size (S / M / L / XL = 85–130 %): the window is resized and the page zoomed by the same factor.
- Screen: any connected screen (the main one is stored as "primary"); the fullscreen check follows it.
- Twitch tab (widget off by default): total followers, new followers since midnight, subs (affiliates
  and partners), live status, viewers, stream duration; refreshed every minute while live, 5 min
  otherwise, never while hidden for a fullscreen app. Sign-in with Twitch's device code flow (the user
  types a code on twitch.tv/activate; Lagon never sees the password); tokens encrypted with Windows
  DPAPI in `%APPDATA%\Lagon\twitch.dat`. Lagon's own Twitch application (type "Public") is built in
  (`twitch::BUILTIN_CLIENT_ID`), the same for everyone. Scopes:
  moderator:read:followers, channel:read:subscriptions.
- Live ticker (settings > Twitch, on by default): while live, a second row under the closed island
  rolls through the stats (viewers, followers, today, subs, live duration), one every 3 s with a short
  slide; the island's usual content and the open card are unchanged. It rolls item by item instead of
  scrolling continuously so the screen isn't redrawn at its refresh rate the whole time.
- Valorant tab (widget off by default): current rank with its icon, RR (Immortal/Radiant: RR and
  leaderboard place), last game's RR change, today's wins – losses and W/L ratio (ranked games since
  local midnight), best rank. Data from the unofficial HenrikDev API (api.henrikdev.xyz): each person
  makes their own free key on the HenrikDev dashboard and pastes it in settings > Valorant, with their
  Riot ID (Name#TAG), region and platform. The key is encrypted with DPAPI in
  `%APPDATA%\Lagon\valorant.dat` and never goes back to the page. One request every 3 minutes
  (v3/mmr); the match history (v2/mmr-history) only when a new game appears. Nothing while the widget is
  off or a game is fullscreen. Rank icons ship in `renderer/ranks/<tier id>.png` (no download).
- Valorant last match: agent, map, score, K/D/A, headshot %, ACS (one more request per new game).
- Discord tab (testers of the Discord app only): voice channel members with pictures and who speaks,
  join/leave pop-ups, DM sender pop-up (name only), mute/deafen badge and buttons, shortcuts.
- OBS tab: live/recording time, bitrate, dropped frames (alert), OBS mic (click to mute), scenes.
- Focus mode: the bar shrinks to a thin line (shortcut, switch or tray).
- Shortcuts (Settings > Shortcuts): recorded freely, defaults, reset; global (they work in games).
- Updates: checked on GitHub 30 s after start then every 6 h, signed; red dot on the gear,
  Settings > Bar > Installer.
- Tray icon: focus mode, start with Windows, reload, quit.

Not possible as things stand: CPU temperature (needs a kernel driver as admin) and mirroring
Windows notifications (Windows only gives them to packaged/Store apps).

## Design notes

- Window state (shown, focusable, click-through) only goes through Tauri: it re-applies its own idea
  of the window styles on every change, so a style set behind its back gets undone.
- Hover: the cursor is polled every 30 ms (one Win32 call, the window position is cached and
  refreshed every 2 s); click-through only changes on enter/leave. No global mouse hook: one made
  the animation stutter and can add input lag.
- The window never takes focus (games keep it), except while typing in the ping field.
- The equalizer and the sleeping face are animated from JS at ~15 fps: as CSS animations they made
  the screen redraw at its refresh rate (240 Hz) the whole time.
- GPU acceleration is off by default (`--disable-gpu` for WebView2): less memory, same smoothness.
- While hidden for a fullscreen app, the page timers and the helper's watchers pause; only the
  fullscreen check and a 5 s foreground check (screen time) keep running.

Measured on an i5-12450H (12 threads), at rest, everything included (WebView2 + helper): about
215 MB private memory, 0.1–0.6 % CPU, 8.6 MB on disk. The page itself is ~100 MB of that.

## Licence

Open source under the MIT licence (see `LICENSE`). The Valorant rank icons in `renderer/ranks/` belong to Riot Games and aren't covered by it. Lagon isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games and all associated properties are trademarks or registered trademarks of Riot Games, Inc.
