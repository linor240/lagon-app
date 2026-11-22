# The C# helper (`helper\LagonHelper.cs`)

A small .NET Framework 4 console process started by Lagon (`src-tauri\src\helper.rs`). It does the
Windows work that is easier from .NET / WinRT: now playing, per-app volume, PC stats, foreground app,
fullscreen detection, closed-bar pop-ups. Compiled by `build.ps1` with the `csc.exe` that ships with
Windows (references the WinRT `.winmd` files), only when the `.cs` is newer than the `.exe`.

Protocol: **one command per line on stdin**, **one JSON object per line on stdout**. Stdin closed
(Lagon gone) → the helper exits.

## Commands (stdin)

| Command | Meaning |
|---|---|
| `master <0..1>` / `mute <0\|1>` | system volume / mute |
| `app <key> <0..1>` / `appmute <key> <0\|1>` | per-app volume / mute (key = exe name, may contain spaces; the value is the last token) |
| `stats <0\|1>` | PC stats every 1 s |
| `pinghost <host>` | ping target |
| `idle <1..60>` | minutes without input before "not active" (screen time) |
| `faceidle <5..3600>` | seconds before the little face falls asleep |
| `audio <0\|1>` / `fg <0\|1>` / `media <0\|1>` | sound watcher / foreground watcher / now playing |
| `mtoggle` `mnext` `mprev` `mseek <ms>` | media controls (on the session picked, see below) |
| `mprio <0\|1>` | music players win over browsers |
| `hud <caps\|lang\|battery\|net\|bright\|bt> <0\|1>` | closed-bar pop-up watchers |
| `fullscreen <0\|1>` / `fsmonitor <primary\|\\.\DISPLAYn>` | fullscreen check, and on which screen |
| `pause <0\|1>` | fullscreen game: only the fullscreen check (500 ms) and a 5 s foreground check keep running |
| `icon <exe path>` | answers with the app's icon as a PNG data URL |

`main.rs` sends the whole command set from the settings (`helper_commands`) at start and when a
related setting changes.

## Messages (stdout)

- `{"t":"media", active, app (AUMID), title, artist, album, playing, positionMs, durationMs, hasArt, updatedAtMs, art?}` — only when something changed (timestamp excluded); `art` only for a new track.
- `{"t":"audio", master, muted, apps:[{key,name,exe,vol,muted,active}]}`
- `{"t":"stats", cpu, ramUsed, ramTotal, gpu, gpuTemp, vramUsed, vramTotal, ping, pingHost}` — `-1` = unavailable (GPU through NVIDIA NVML only, CPU through PDH; no CPU temperature).
- `{"t":"hud","kind":…}`: `caps {on}`, `lang {code,name,layout,layoutName}`, `battery {event: plug|unplug|low|full, pct, charging}`, `net {state: none|wifi|ethernet, name, bars}`, `bright {value}`, `bt {name, connected}`. The first reading is a baseline (no pop-up).
- `{"t":"fg", key, name, exe, active, awake}` — foreground app for screen time and the face.
- `{"t":"fullscreen","on":bool}` — a captionless window covers the monitor, or exclusive D3D.
- `{"t":"icon", exe, data}` and `{"t":"error", m}`.

## Timing

Main loop 80–250 ms (250 ms paused). Audio device reopened every 2 s, sessions every 1 s; stats 1 s;
foreground 1 s (5 s paused); media 400 ms; fullscreen 500 ms; caps each tick, keyboard layout 300 ms,
battery 2 s; network by event; brightness by WMI event (internal screens only); Bluetooth by
DeviceWatcher (audio devices). Ping thread: every 1.5 s while stats are on.

## Details worth knowing

- **Music priority** (`PickSession`): with `mprio 1`, the first non-browser session that is playing,
  else a paused non-browser one (preferring the current app), else Windows' choice. Browsers are
  recognised by substrings of their AUMID (`Browsers` array; Firefox's AUMID is a hash).
- **Keyboard layout**: the whole HKL of the foreground thread is compared (language *and* layout), the
  layout name comes from the registry (`Layout Display Name` via `SHLoadIndirectString`).
- `ApplicationFrameHost` (UWP apps) is resolved to the real child process.
- The helper is stopped before an update installs (it would lock its exe).
