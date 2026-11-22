# Build, install, publish

## Build

```powershell
.\build.ps1            # Lagon.exe only (quick check that everything compiles)
.\build.ps1 -Installer # + signed NSIS installer, its .sig and latest.json in dist\
```

- Rust builds into `%LOCALAPPDATA%\lagon-build` (`CARGO_TARGET_DIR`): the project path is long and
  `link.exe` breaks past 260 characters. Never build into `src-tauri\target`.
- The C# helper (`helper\LagonHelper.exe`) is rebuilt only when `LagonHelper.cs` is newer.
- A quick compile check without the installer:
  ```powershell
  Set-Location src-tauri; $env:Path="$env:USERPROFILE\.cargo\bin;$env:Path"; $env:CARGO_TARGET_DIR="$env:LOCALAPPDATA\lagon-build"; cargo check --release
  ```
- `-Installer` signs with `%USERPROFILE%\.tauri\lagon-updater.key` (updater key, **never** in the
  project, never published, never printed). Without it the build stops. The matching public key is
  `plugins.updater.pubkey` in `src-tauri\tauri.conf.json`.

## Logo / icon

`src-tauri\icons\icon.ico` (app, tray, installer) and `site\favicon.ico` are drawn by
`src-tauri\icons\logo.ps1` (the little face, logo chosen on 2026-11-22; `logo-256.png` = big
version). Sizes 16–256 as PNG entries; eyes snapped to whole pixels at ≤ 24 px, no cheeks under 24 px.
After changing `icon.ico`, **touch `src-tauri\build.rs`** (or `tauri.conf.json`) before building:
cargo does not notice an icon change and keeps the old one in the exe. Check with
`[System.Drawing.Icon]::ExtractAssociatedIcon(exe)`.

## Version number

Raise it in **both** `src-tauri\tauri.conf.json` (`"version"`) and `src-tauri\Cargo.toml`
(`version =`) before `-Installer`. Patch (0.7.x) for fixes and small features, minor (0.x.0) for a
batch of features. `tauri.conf.json` must stay UTF-8 **without BOM**
(`Set-Content -Encoding utf8NoBOM`).

## Install on the user's PC (local test)

```powershell
Get-Process Lagon,LagonHelper -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 1
Start-Process "dist\Lagon_X.Y.Z_x64-setup.exe" -ArgumentList '/S' -Wait
Start-Process "$env:LOCALAPPDATA\Lagon\Lagon.exe"
(Get-Item "$env:LOCALAPPDATA\Lagon\Lagon.exe").VersionInfo.ProductVersion
```

Both processes must be stopped first (the helper locks its exe). Settings and keys in
`%APPDATA%\Lagon` are kept.

Alternative once a version is published: don't install locally, let the user's Lagon update itself
(restart it, it checks 30 s after start; red dot on the gear; Réglages › Général › Installer).

## Publish (only with the user's go-ahead)

```powershell
$gh = "$env:LOCALAPPDATA\Microsoft\WinGet\Links\gh.exe"
& $gh release create vX.Y.Z "dist\Lagon_X.Y.Z_x64-setup.exe" "dist\Lagon_X.Y.Z_x64-setup.exe.sig" "dist\latest.json" --repo linor240/lagon --title "Lagon X.Y.Z" --notes $notes
(Invoke-RestMethod "https://github.com/linor240/lagon/releases/latest/download/latest.json").version  # must say X.Y.Z
```

- **All three files** every time: installed copies (0.7.0+) read `latest.json` of the *latest*
  release; a release without it breaks updates for everyone.
- Release notes in French, for players (what changes for them), not for developers.
- `gh` is signed in as `linor240`.

Then the site:

```powershell
& "site\update-demo.ps1"                       # copies renderer\ into site\demo\ (keeps stub.js)
# replace "Version A.B.C" by the new one in site\index.html (UTF-8)
git -C site add -A; git -C site commit -m "Version X.Y.Z"; git -C site push
```

Check the Pages build and the live page:

```powershell
& $gh api repos/linor240/lagon/pages/builds/latest --jq '.status + " " + .commit'   # "built <sha>"
(Invoke-WebRequest "https://linor240.github.io/lagon/?x=$(Get-Random)").Content -match 'Version X.Y.Z'
```

The download buttons need no change: `site.js` asks GitHub for the latest release and picks the
asset ending in `setup.exe`.

## Site screenshots (Aperçu section)

Headless Chrome on the local demo (`python -m http.server 8766` in `site\`, run in the background):

```powershell
& 'C:\Program Files\Google\Chrome\Application\chrome.exe' --headless=new --disable-gpu --hide-scrollbars "--user-data-dir=$prof" --force-device-scale-factor=2 --default-background-color=00000000 "--window-size=620,260" --virtual-time-budget=6000 "--screenshot=$tmp" "http://127.0.0.1:8766/demo/index.html?open=valorant"
```

- Use a fresh `--user-data-dir` each time (cache) and write to `%TEMP%` then move (paths with spaces).
- A shot of the *closed* bar is ~20 KB, an open card ~250–320 KB: retry until > 80 KB.
- Pages: `?open=music|sound|pc|time|twitch|obs|valorant|discord`, settings: `?open=settings&cat=general` (general, look, modules, accounts, popups, keys; use
  `--window-size=800,456`), welcome screen: `?welcome=1`.
- Look at every image before pushing.
