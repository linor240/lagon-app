# Testing a change

There are no automated tests. A change is checked in three places, cheapest first.

## 1. Compile

- Rust: `cargo check --release` with `CARGO_TARGET_DIR=%LOCALAPPDATA%\lagon-build` (see release.md).
  A big `json!{}` may need `#![recursion_limit = "256"]` (already in main.rs).
- JavaScript syntax: `node -e "new Function(require('fs').readFileSync('renderer/app.js','utf8'))"`.
- C#: `build.ps1` compiles the helper with the .NET Framework `csc.exe`.

## 2. The browser preview (the site's demo)

The interface runs in a normal browser with fake data: `site\demo\` = a copy of `renderer\` plus
`stub.js`, which replaces `window.lagon` (a Proxy: unknown methods return `Promise.resolve(null)`).

```powershell
& "site\update-demo.ps1"                                 # copy renderer\ -> site\demo\
python -m http.server 8766 --bind 127.0.0.1               # in site\, run_in_background
```

Then the built-in browser: `http://127.0.0.1:8766/demo/index.html?open=valorant`.

- The pane caches files: `fetch(url, {cache:'reload'})` for app.js / style.css / index.html, then
  `location.reload()` if the new markup isn't there.
- The pane often runs **in the background**: CSS transitions stay frozen mid-way. Before measuring,
  finish them: `document.getAnimations().forEach(a => a.finish())`.
- `resize_window` 800×456 (or 900×200 for the closed bar) to see the island; reset to `desktop` after.
  `?welcome=1` shows the first-launch screen.
- If every rect measures 0×0, the pane may be hidden (`tabs_context`); open a new tab with
  `preview_start` and check `getComputedStyle(island).display` before blaming the pane.
- Inject state from the console: the page's top-level `let` variables are reachable
  (`vl = {...}; renderValorant()`, `dc = {...}; renderDiscord()`, `setObs({...})`,
  `setUpdate({...})`, `barSys = {...}; renderBarStats()`, `showHud({...})`).
- Test with **real-looking extremes**, not only the happy path: long names, Immortal/Radiant
  (leaderboard text), 3-digit stats, empty lists. Measure text with a `Range`
  (`r.selectNodeContents(el); r.getBoundingClientRect().width`), not `scrollWidth`.
- Stop the server task when done.

## 3. The real app on the user's PC

Install (release.md) and check what can be checked without touching the user's mouse:

- version: `(Get-Item "$env:LOCALAPPDATA\Lagon\Lagon.exe").VersionInfo.ProductVersion`
- processes: `Get-Process Lagon,LagonHelper`
- files in `%APPDATA%\Lagon` (dates, existence — never print the content of `*.dat`)
- global shortcuts: try `RegisterHotKey` on the same combo from PowerShell; "taken" = Lagon holds it.
- the helper alone: start `LagonHelper.exe` with redirected stdin/stdout, send commands
  (`media 1`, `mprio 1`…) and read the JSON lines.

Seeing the real bar needs computer use (`request_access` for `lagon.exe` **and**
`msedgewebview2.exe`, the webview draws the page). Opening the bar means moving the user's mouse:
**ask first**, then click the bar (open mode "click"), screenshot/zoom, move the mouse away.
`zoom` images are small: enlarge them with System.Drawing (nearest-neighbour) to inspect pixels.

The user tests what needs their accounts (Discord authorization, OBS password, Twitch sign-in,
HenrikDev key) and tells you; never type their secrets.
