//! Settings: same keys, rules and file (%APPDATA%\Lagon\settings.json) as the Electron version.

use serde_json::{json, Map, Value};
use std::{fs, io, path::PathBuf};

pub type Settings = Map<String, Value>;

pub fn defaults() -> Settings {
    let v = json!({
        "openMode": "hover",          // "hover" | "click"
        "position": "center",         // "left" | "center" | "right"
        "peekOnTrack": true,
        "compactLyrics": true,
        "volumeOsd": true,
        // widgets: unticked ones are hidden and their background work is stopped
        "widgetMusic": true,
        "widgetLyrics": true,
        "widgetSound": true,
        "widgetPc": true,
        "widgetTime": true,
        "idleFace": true,
        // look of the island
        "islandAttach": "attached",  // "attached" | "floating"
        "islandStyle": "opaque",     // "opaque" | "glass"
        "glassOpacity": 60,
        "theme": "dark",             // "dark" | "light" | "auto" (follows Windows' mode)
        "accentColor": "cover",      // "cover" (album art) | "windows" (Windows' accent colour)
        "halos": false,              // colour glows drift slowly (open card / music playing)
        "oledShift": false,          // closed bar content moves 1-2 px every 90 s (OLED burn-in)
        "faceStyle": "classic",      // "classic" | "cat" | "robot" | "cute"
        "since": 0,                  // first launch (ms); 0 = not known yet, filled by load()
        "rankSeen": 0,               // last seniority rank announced with a pop-up (0-6)
        // pop-ups in the closed island (volume is volumeOsd)
        "hudBrightness": true,
        "hudCaps": true,
        "hudLang": true,
        "hudBattery": true,
        "hudWifi": true,
        "hudBluetooth": true,
        "hideInFullscreen": true,
        "gpuAcceleration": false,    // applied at the next start
        "faceSleepSeconds": 120,
        "lyricsSize": 16,
        "lyricsFont": "segoe",
        "pingHost": "1.1.1.1",
        "idleMinutes": 5,
        "islandScale": 100,          // % size of the whole island
        "widgetTwitch": false,       // needs a sign-in (Lagon's own Twitch app is built in)
        "twitchTicker": true,        // stats rolling under the closed island while live
        "widgetValorant": false,     // needs the player's own HenrikDev API key
        "valoRiotId": "",            // "Name#TAG"
        "valoRegion": "eu",
        "valoPlatform": "pc",
        "musicPriority": true,       // a music player (Spotify…) wins over a browser's sound
        "musicProgress": true,       // the closed bar fills with the music's colour as the song goes on
        "focusMode": false,          // the bar shrinks to a thin line (games…)
        "widgetDiscord": false,      // voice channel, mute / deafen, DM pop-up (Discord app on this PC)
        "discordBadge": true,        // mute / deafen icon in the closed bar
        "discordDmPopup": true,      // pop-up with the name of who sent a DM
        "discordVoicePopup": true,   // pop-up when someone joins / leaves your voice channel
        "widgetObs": false,          // OBS: live / recording, bitrate, dropped frames, mic, scenes
        "obsAlerts": true,           // pop-ups: live started / ended, frames dropped
        "obsMicBadge": true,         // icon in the closed bar while live with OBS's mic muted
        "widgetGame": false,         // the one-key mini-game tab
        "widgetNotes": true,         // notes + calendar tab, quick note shortcut
        "widgetClips": false,        // "Clips" tab: last NVIDIA clip + a test button
        "widgetGages": true,         // "Gages" tab: a room with friends, wheels of conditions and gages
        "valoTips": true,            // a tip for the next game, from the last ranked game's stats
        "gagesName": "",             // the name shown to the others in a Gages room ("" = the Riot ID's name)
        "notesReminders": true,      // pop-up on a note's day / at its time
        "delivery": null,            // delivery timer: {start, end (ms), told} or null
        "gameBest": 0,               // best score of the mini-game
        "gameMode": "jump",          // "jump" (Saut de gravité) | "wheel" (la Roue)
        "wheelCoins": 100,           // la Roue: chips in the bank (play money, nothing real)
        "wheelBest": 100,            // la Roue: biggest bank ever
        "fpsCounter": false,         // FPS of the app in front (Windows' DXGI events, needs the
                                     // "Performance Log Users" group, see Fps in the helper)
        // shortcuts ("ctrl+alt+f"…, "off": none), changed in Settings > Shortcuts
        "focusHotkey": "ctrl+alt+f",
        "discordMuteHotkey": "ctrl+alt+m",
        "discordDeafHotkey": "ctrl+alt+d",
        "reloadHotkey": "ctrl+alt+r",
        "noteHotkey": "ctrl+alt+n",   // quick note, even in game
        "resHotkey": "ctrl+alt+s",    // normal <-> stretched screen resolution
        "stretchRes": "1280x960",     // the stretched resolution (PC tab, "Écran" tile)
        "lastPage": "music",         // the tab Lagon opens on, kept across restarts
        // order of the tabs (dragged in Settings > Modules): every page once
        "tabOrder": ["music", "sound", "pc", "time", "notes", "twitch", "obs", "valorant", "discord", "game", "clips", "gages"],
        "welcomeDone": false,        // the first-launch screen (pick your modules) was closed
        // stats always shown in the closed bar
        "barCpu": false,
        "barGpu": false,
        "barTemp": false,
        "barPing": false,
        "barFollowers": false,
        "barFps": false,
        "display": "primary"         // "primary" or a screen's device name (\\.\DISPLAY2)
    });
    v.as_object().cloned().unwrap_or_default()
}

/// A shortcut: "off", or 1 to 3 different modifiers (ctrl, alt, shift) then a letter, a digit or F1–F12.
pub fn hotkey_ok(s: &str) -> bool {
    if s == "off" {
        return true;
    }
    let parts: Vec<&str> = s.split('+').collect();
    let Some((key, mods)) = parts.split_last() else { return false };
    let mods_ok = !mods.is_empty()
        && mods.len() <= 3
        && mods.iter().all(|m| ["ctrl", "alt", "shift"].contains(m))
        && (0..mods.len()).all(|i| !mods[i + 1..].contains(&mods[i]));
    let key_ok = (key.len() == 1 && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
        || key.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=12).contains(&n));
    mods_ok && key_ok
}

fn one_of_str(v: &Value, options: &[&str]) -> bool {
    v.as_str().is_some_and(|s| options.contains(&s))
}

fn one_of_num(v: &Value, options: &[i64]) -> bool {
    v.as_i64().is_some_and(|n| options.contains(&n))
}

/// The tabs of the open card (settings excluded).
const PAGES: [&str; 12] = ["music", "sound", "pc", "time", "notes", "twitch", "obs", "valorant", "discord", "game", "clips", "gages"];

/// Only these keys and values are accepted from the page.
pub fn valid(key: &str, v: &Value) -> bool {
    match key {
        "openAtLogin" | "peekOnTrack" | "compactLyrics" | "volumeOsd" | "idleFace" | "widgetMusic"
        | "widgetLyrics" | "widgetSound" | "widgetPc" | "widgetTime" | "hudBrightness" | "hudCaps"
        | "hudLang" | "hudBattery" | "hudWifi" | "hudBluetooth" | "hideInFullscreen"
        | "gpuAcceleration" | "widgetTwitch" | "twitchTicker" | "widgetValorant" | "musicPriority" | "musicProgress"
        | "focusMode" | "widgetDiscord" | "discordBadge" | "discordDmPopup"
        | "discordVoicePopup" | "widgetObs" | "obsAlerts" | "obsMicBadge" | "barCpu" | "barGpu" | "barTemp"
        | "barPing" | "barFollowers" | "halos" | "oledShift" | "welcomeDone" | "widgetGame" | "fpsCounter"
        | "barFps" | "widgetNotes" | "notesReminders" | "widgetClips" | "widgetGages" | "valoTips" => v.is_boolean(),
        "gagesName" => v.as_str().is_some_and(|t| t.chars().count() <= 24 && !t.chars().any(char::is_control)),
        "gameBest" => v.as_i64().is_some_and(|n| (0..=100_000_000).contains(&n)),
        "wheelCoins" | "wheelBest" => v.as_i64().is_some_and(|n| (0..=1_000_000_000_000).contains(&n)),
        "gameMode" => one_of_str(v, &["jump", "wheel"]),
        // "WxH", any size: the page offers the screen's own modes (a missing one falls back to the closest)
        "stretchRes" => v.as_str().is_some_and(|s| {
            s.split_once('x').is_some_and(|(w, h)| match (w.parse::<u32>(), h.parse::<u32>()) {
                (Ok(w2), Ok(h2)) => (320..=7680).contains(&w2) && (200..=4320).contains(&h2) && format!("{w2}x{h2}") == s,
                _ => false,
            })
        }),
        "tabOrder" => v.as_array().is_some_and(|a| {
            a.len() == PAGES.len() && PAGES.iter().all(|p| a.iter().filter(|x| x.as_str() == Some(p)).count() == 1)
        }),
        "focusHotkey" | "discordMuteHotkey" | "discordDeafHotkey" | "reloadHotkey" | "noteHotkey" | "resHotkey" => {
            v.as_str().is_some_and(hotkey_ok)
        }
        "lastPage" => one_of_str(v, &PAGES),
        // delivery timer (Notes): at most 4 h, `told` = the arrival pop-up was shown
        "delivery" => {
            v.is_null()
                || matches!((v["start"].as_f64(), v["end"].as_f64()), (Some(s), Some(e)) if s > 0.0 && e > s && e - s <= 4.0 * 3600e3 + 3600e3)
                    && v["told"].is_boolean()
                    && v.as_object().is_some_and(|o| o.len() == 3)
        }
        "valoRiotId" => v.as_str().is_some_and(|s| {
            s.is_empty()
                || s.split_once('#').is_some_and(|(n, t)| {
                    let (n, t) = (n.trim(), t.trim());
                    (1..=16).contains(&n.chars().count())
                        && (1..=5).contains(&t.chars().count())
                        && !t.contains('#')
                        && !s.chars().any(char::is_control)
                })
        }),
        "valoRegion" => one_of_str(v, &["eu", "na", "ap", "kr", "br", "latam"]),
        "valoPlatform" => one_of_str(v, &["pc", "console"]),
        "islandAttach" => one_of_str(v, &["attached", "floating"]),
        "islandStyle" => one_of_str(v, &["opaque", "glass"]),
        "glassOpacity" => one_of_num(v, &[30, 45, 60, 75, 90]),
        "theme" => one_of_str(v, &["dark", "light", "auto"]),
        "accentColor" => one_of_str(v, &["cover", "windows"]),
        "faceStyle" => one_of_str(v, &["classic", "cat", "robot", "cute"]),
        // first launch: 2020-01-01 .. 2100 (ms)
        "since" => v.as_i64().is_some_and(|n| n == 0 || (1_577_836_800_000..4_102_444_800_000).contains(&n)),
        "rankSeen" => v.as_i64().is_some_and(|n| (0..=6).contains(&n)),
        "faceSleepSeconds" => one_of_num(v, &[20, 60, 120, 300]),
        "idleMinutes" => one_of_num(v, &[2, 5, 10, 15]),
        "lyricsSize" => one_of_num(v, &[14, 16, 19, 22]),
        "islandScale" => one_of_num(v, &[85, 100, 115, 130]),
        "display" => v.as_str().is_some_and(|s| {
            s == "primary" || (s.len() <= 32 && s.starts_with(r"\\.\DISPLAY") && s[11..].chars().all(|c| c.is_ascii_digit()))
        }),
        "openMode" => one_of_str(v, &["hover", "click"]),
        "position" => one_of_str(v, &["left", "center", "right"]),
        "lyricsFont" => one_of_str(v, &["segoe", "bahnschrift", "georgia", "consolas", "print"]),
        "pingHost" => v.as_str().is_some_and(|s| {
            !s.is_empty() && s.len() <= 253 && s.chars().all(|c| c.is_ascii_alphanumeric() || ".:-".contains(c))
        }),
        _ => false,
    }
}

/// %APPDATA%\Lagon: shared with the Electron version, so settings and screen time carry over.
/// %APPDATA%\Lagon. Asked to Windows first: at logon Lagon may start without the APPDATA
/// variable, and the old fallback (".", i.e. C:\Windows\System32) silently lost the settings,
/// the Twitch sign-in and the Valorant key.
pub fn data_dir() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let base = crate::win32::roaming_app_data()
            .or_else(|| std::env::var_os("APPDATA").filter(|v| !v.is_empty()).map(PathBuf::from))
            .or_else(|| std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("AppData").join("Roaming")))
            .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public\AppData\Roaming"));
        base.join("Lagon")
    })
    .clone()
}

pub fn load() -> Settings {
    let mut s = defaults();
    let saved: Value = fs::read_to_string(data_dir().join("settings.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null);
    if let Some(saved) = saved.as_object() {
        let mut saved = saved.clone();
        // a tab order saved before a page existed: keep it, the new pages go at the end
        if let Some(order) = saved.get_mut("tabOrder").and_then(Value::as_array_mut) {
            for p in PAGES {
                if !order.iter().any(|x| x.as_str() == Some(p)) {
                    order.push(json!(p));
                }
            }
        }
        for (k, v) in &saved {
            if s.contains_key(k) && valid(k, v) {
                s.insert(k.clone(), v.clone());
            }
        }
        // settings saved by an older version: not a first launch, no welcome screen
        if !saved.contains_key("welcomeDone") {
            s.insert("welcomeDone".into(), Value::Bool(true));
        }
    }
    // seniority: first launch = when Lagon's data folder was created (older installs keep their
    // real age); a new install gets "now". Saved with the next settings change.
    if s.get("since").and_then(Value::as_i64).unwrap_or(0) == 0 {
        let now = std::time::SystemTime::now();
        let created = fs::metadata(data_dir()).and_then(|m| m.created()).unwrap_or(now);
        let ms = created.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
        if valid("since", &json!(ms)) {
            s.insert("since".into(), json!(ms));
        }
    }
    s
}

pub fn save(s: &Settings) -> io::Result<()> {
    let dir = data_dir();
    fs::create_dir_all(&dir)?;
    let tmp = dir.join("settings.json.tmp");
    fs::write(&tmp, serde_json::to_string_pretty(s).unwrap_or_default())?;
    fs::rename(tmp, dir.join("settings.json"))
}

pub fn flag(s: &Settings, key: &str) -> bool {
    s.get(key).and_then(Value::as_bool).unwrap_or(false)
}

pub fn text<'a>(s: &'a Settings, key: &str) -> &'a str {
    s.get(key).and_then(Value::as_str).unwrap_or("")
}

pub fn num(s: &Settings, key: &str) -> i64 {
    s.get(key).and_then(Value::as_i64).unwrap_or(0)
}
