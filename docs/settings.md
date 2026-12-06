# Settings keys

Defined in `src-tauri\src\settings.rs` (`defaults()` + `valid()`), saved in
`%APPDATA%\Lagon\settings.json`. Unknown keys or invalid values are dropped at load.
`openAtLogin` is virtual (the HKCU Run key), `gpuActive` is added by `public_settings`.

| Key | Default | Allowed |
|---|---|---|
| openMode | hover | hover, click |
| position | center | left, center, right |
| islandScale | 100 | 85, 100, 115, 130 |
| islandAttach | attached | attached, floating |
| islandStyle | opaque | opaque, glass |
| glassOpacity | 60 | 30, 45, 60, 75, 90 |
| theme | dark | dark, light, auto (Windows' mode, `SystemUsesLightTheme`) |
| accentColor | cover | cover (album art), windows (Windows' accent colour) |
| halos | false | bool (colour glows drift slowly, ~15 fps, only while shown) |
| oledShift | false | bool (closed bar content moves 1 px every 90 s) |
| faceStyle | classic | classic, cat, robot, cute ("rank" existed in 0.14–0.17.1: dropped at load, back to classic) |
| display | primary | primary or `\\.\DISPLAYn` |
| focusMode | false | bool |
| lastPage | music | music, sound, pc, time, notes, twitch, obs, valorant, discord, game, clips |
| tabOrder | music, sound, pc, time, notes, twitch, obs, valorant, discord, game, clips | array with each of these 11 pages exactly once (dragged in Réglages › Modules); `load()` appends pages missing from an older saved order |
| welcomeDone | false | bool; `load()` sets it to true when a settings file from an older version exists (no welcome screen for them) |
| widgetMusic / widgetLyrics / widgetSound / widgetPc / widgetTime | true | bool |
| peekOnTrack, compactLyrics, volumeOsd, idleFace | true | bool |
| musicPriority | true | bool (music players before browsers) |
| musicProgress | true | bool (the closed bar fills with the music's colour as the song goes on) |
| lyricsSize | 16 | 14, 16, 19, 22 |
| lyricsFont | segoe | segoe, bahnschrift, georgia, consolas, print |
| faceSleepSeconds | 120 | 20, 60, 120, 300 |
| idleMinutes | 5 | 2, 5, 10, 15 |
| pingHost | 1.1.1.1 | host name / IP characters |
| hudBrightness, hudCaps, hudLang, hudBattery, hudWifi, hudBluetooth | true | bool |
| hideInFullscreen | true | bool |
| gpuAcceleration | false | bool (applied at next start) |
| widgetTwitch | false | bool |
| twitchTicker | true | bool |
| widgetValorant | false | bool |
| valoRiotId | "" | "" or Name#TAG (1–16 + 1–5 chars) |
| valoRegion | eu | eu, na, ap, kr, br, latam |
| valoPlatform | pc | pc, console |
| widgetDiscord | false | bool |
| discordBadge, discordDmPopup, discordVoicePopup | true | bool |
| widgetObs | false | bool |
| obsAlerts, obsMicBadge | true | bool |
| focusHotkey | ctrl+alt+f | `hotkey_ok`: "off" or ctrl/alt/shift (1–3, distinct) + a–z, 0–9, f1–f12 |
| discordMuteHotkey | ctrl+alt+m | same |
| discordDeafHotkey | ctrl+alt+d | same |
| reloadHotkey | ctrl+alt+r | same |
| widgetClips | false | bool (the Clips tab: newest NVIDIA clip + a test button) |
| valoTips | true | bool (a tip for the next game under the last ranked game + a pop-up once per game) |
| widgetGages | true | bool (the Gages tab: a room with friends, wheels, +1 counts) |
| gagesName | "" | string ≤ 24 chars, no control chars (name shown in a Gages room; "" = the Riot ID's name, else « Joueur ») |
| noteHotkey | ctrl+alt+n | same (quick note, shows the island even over a fullscreen game) |
| barCpu, barGpu, barTemp, barPing, barFollowers, barFps | false | bool (stats pinned to the closed bar; barFps only counts with fpsCounter on; the FPS chip turns fpsCounter on too) |
| widgetGame | false | bool (the mini-game tab) |
| widgetNotes | true | bool (notes + calendar tab; the quick note shortcut does nothing while off) |
| since | 0 | first launch in ms (0 or 2020–2100); `load()` fills a 0 from the creation date of `%APPDATA%\Lagon` (else now). Gives the seniority rank |
| rankSeen | 0 | 0–6: last rank announced with a pop-up |
| notesReminders | true | bool (pop-up on a note's day / at its time) |
| delivery | null | null or `{start, end, told}` (ms; end − start ≤ 5 h; `told` = arrival pop-up shown): the delivery timer, set by the page |
| gameBest | 0 | integer 0–100 000 000 (mini-game record) |
| gameMode | jump | jump (Saut de gravité), wheel (la Roue) |
| wheelCoins / wheelBest | 100 | integer 0–10¹² (la Roue: play chips in the bank / best bank) |
| stretchRes | 1280x960 | any "WxH" (320–7680 × 200–4320); the page offers the primary screen's own sizes (`res_state.sizes`); a size the screen lacks falls back to the closest one of the same shape (the "Écran" tile of the PC tab) |
| resHotkey | ctrl+alt+s | same as the other shortcuts (normal ↔ stretched resolution, even in game) |
| fpsCounter | false | bool (FPS of the app in front: PC tile + bar chip; needs the Performance Log Users group, see helper.md) |

Keys, passwords and tokens are **not** settings: they live in the DPAPI `.dat` files.
