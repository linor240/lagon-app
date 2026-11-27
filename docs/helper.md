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
| `fps <0\|1>` | FPS counter (ETW session "LagonFps", only while on and not paused) |
| `fpscheck` | answers `{"t":"fpsaccess","ok"}`: does the token hold Performance Log Users (S-1-5-32-559) or real admin |
| `voice <0\|1>` | offline voice commands (`Voice` class, System.Speech, fr-FR preferred, wildcard garbage grammar). Grammars (0.19.0): `wake` « Lagoune t'es là », `c:<cmd>` the command alone, `d:<cmd>` « Lagoune <command> » (`d:clip` = « Lagoune clip moi ça »); commands in `FrCommands`: clip play pause next prev up down cancel. Non-French recognizer: only « Lagoon clip me that ». Idempotent (settings are re-sent often). **Keeps listening while paused** (in game is when it's used). `Voice.Check` (main loop, every 3 s while wanted, paused too) starts it again when recognition ended (`RecognizeCompleted` of the current engine), when Windows' default capture device id changed, or every 15 s after a failed start (0.19.1) |
| `mplay` / `mpause` | music play / pause (the media manager is fetched on demand if the music widget is off) |
| `vol <up\|down>` | system volume ±10 % (rounded to tens; up also unmutes); opens the audio device on demand |
| `chime <wake\|ok\|bye\|no>` | the assistant's sounds: sine "bubbles" built once in memory (`Chime`, 22 kHz WAV in unmanaged memory) and played with winmm `PlaySound` (async) |
| `fpsgrant` | re-launches itself elevated (UAC) as `LagonHelper.exe grantfps <user SID>`, which adds that SID to the group (`NetLocalGroupAddMembers`); answers `{"t":"fpsgrant","result":ok\|already\|cancelled\|error}` |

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
- `{"t":"voice","state":"on"|"off"|"nomic"|"norecognizer"|"error","lang"}` and `{"t":"voice","cmd":"wake"|"clip"|"play"|…,"direct":bool,"conf":0..1}` (the app decides what is taken, see backend.md), and `{"t":"voice","restart":"ended"|"mic"|"retry"}` before a new `state` when `Voice.Check` restarted the listener.
- `{"t":"fps","state":"ok","fps":N,"app"}` each second while on (`fps` -1 / `app` "": the app in front draws nothing), or `{"state":"denied"}` / `{"state":"error","code"}` (start retried every 30 s).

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
- **FPS** (`Fps` class, its own thread): a real-time ETW session enables Microsoft-Windows-DXGI and counts
  `Present_Start` (id 42) per process id with raw QPC timestamps; FPS = presents in the last second of
  the foreground window's process. Like PresentMon: only Windows' event tracing, the game is never
  opened or hooked. Struct offsets are written by hand (x64: EVENT_TRACE_PROPERTIES 120 bytes,
  EVENT_TRACE_LOGFILEW 448, EVENT_HEADER ProcessId 12 / TimeStamp 16 / ProviderId 24 / Id 40). A session
  left by a crash is stopped and restarted; the session is stopped on exit. DX9, OpenGL and most Vulkan
  games don't raise DXGI events (no number). Group membership counts after the next Windows sign-in.
  `ProcInfo` (cached, main thread only) vs `ReadProc` (no cache, any thread).
