//! Lagon, Tauri version: the same page (renderer/) and the same helper (helper/LagonHelper.cs)
//! as the Electron version; this file replaces main.js.
//!
//! Rule used throughout: the state lock is never held while calling a window method or emitting
//! (window calls go through the main thread, which may itself be waiting for the lock).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![recursion_limit = "256"] // the default settings list is one big json! macro

mod discord;
mod helper;
mod lyrics;
mod notes;
mod obs;
mod settings;
mod twitch;
mod usage;
mod valorant;
mod win32;

use regex::Regex;
use serde_json::{json, Value};
use settings::{flag, num, text, Settings};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Wry,
};
use winreg::{enums::*, RegKey};

// The window is a fixed transparent canvas; the island inside it grows and shrinks. Sized for the
// biggest card (settings / welcome, 720x420 in style.css) + room for its shadow; it is
// click-through everywhere except over the island, so the empty part never blocks anything.
const WIN_W: f64 = 800.0;
const WIN_H: f64 = 456.0;
// Gap between the island and the screen side when it sits left or right (matches style.css).
const EDGE: f64 = 16.0;
const LOGIN_NAME: &str = "Lagon";
const BRIDGE: &str = include_str!("bridge.js");
// pop-up setting -> helper watcher
const HUD_WATCHERS: [(&str, &str); 6] = [
    ("hudCaps", "caps"),
    ("hudLang", "lang"),
    ("hudBattery", "battery"),
    ("hudWifi", "net"),
    ("hudBrightness", "bright"),
    ("hudBluetooth", "bt"),
];

struct Island {
    compact: (f64, f64), // CSS px, told by the page
    open_size: (f64, f64),
    open: bool,
    hovered: bool,
    outside_since: Option<Instant>,
    visible: bool,
    keyboard: bool,
    face_active: bool,
    look: (f64, f64),
    look_at: Instant,
    look_px: (f64, f64),
    // window position (physical px) and scale, kept here so the 30 ms hover check doesn't have
    // to ask Tauri (each request goes through the main thread); refreshed by place_window
    win_pos: (f64, f64),
    scale: f64,
    zoom: f64,      // island size setting (1.0 = 100 %)
    page_zoom: f64, // zoom given to the webview: island size / Windows text size (see place_window)
}

struct State {
    settings: Settings,
    last_state: Option<Value>,
    last_track_key: Option<String>,
    last_audio: Option<Value>,
    icons: HashMap<String, Option<String>>, // exe -> data URL (None while requested)
    usage: usage::Usage,
    island: Island,
    fullscreen: bool,
    paused: bool,
    quitting: bool,
    // quick note (shortcut): the island shows and takes the keyboard even over a fullscreen game,
    // then gives the focus back to the window that had it
    note_mode: bool,
    note_prev: isize,
}

struct Lagon {
    state: Mutex<State>,
    twitch: Mutex<TwitchState>,
    valo: Mutex<ValoState>,
    discord: Mutex<DiscordState>,
    obs: Mutex<ObsState>,
    update: Mutex<UpdateState>,
    helper: helper::Helper,
    gpu_on: bool,
    login_item: Mutex<Option<CheckMenuItem<Wry>>>,
    focus_item: Mutex<Option<CheckMenuItem<Wry>>>,
    hotkey_thread: Mutex<u32>,
}

fn lagon(app: &AppHandle) -> tauri::State<'_, Lagon> {
    app.state::<Lagon>()
}

fn lock<'a>(l: &'a Lagon) -> MutexGuard<'a, State> {
    l.state.lock().unwrap_or_else(|e| e.into_inner())
}

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main")
}

fn hwnd(w: &WebviewWindow) -> Option<isize> {
    w.hwnd().ok().map(|h| h.0 as isize)
}

fn emit(app: &AppHandle, event: &str, payload: Value) {
    let _ = app.emit(event, payload);
}

fn send_helper(app: &AppHandle, cmd: &str) {
    lagon(app).helper.send(cmd);
}

// ---------------- start with Windows (HKCU\...\Run) ----------------

fn run_key() -> Option<RegKey> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Run", KEY_READ | KEY_WRITE)
        .ok()
}

fn login_command() -> String {
    format!("\"{}\"", std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default())
}

fn login_enabled() -> bool {
    run_key()
        .and_then(|k| k.get_value::<String, _>(LOGIN_NAME).ok())
        .is_some_and(|v| v.eq_ignore_ascii_case(&login_command()))
}

fn set_login(on: bool) {
    if let Some(k) = run_key() {
        if on {
            let _ = k.set_value(LOGIN_NAME, &login_command());
        } else if login_enabled() {
            let _ = k.delete_value(LOGIN_NAME);
        }
    }
}

// ---------------- settings ----------------

fn public_settings(app: &AppHandle) -> Value {
    let l = lagon(app);
    let mut s = lock(&l).settings.clone();
    s.insert("openAtLogin".into(), json!(login_enabled()));
    s.insert("gpuActive".into(), json!(l.gpu_on));
    Value::Object(s)
}

/// The page asked for the FPS counter ("fps 1"): sent again to a restarted helper.
static FPS_WANTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn helper_needed(s: &Settings) -> bool {
    ["hideInFullscreen", "widgetMusic", "widgetSound", "widgetPc", "widgetTime", "idleFace", "volumeOsd", "fpsCounter"]
        .iter()
        .chain(HUD_WATCHERS.iter().map(|(k, _)| k))
        .any(|k| flag(s, k))
}

fn helper_commands(s: &Settings, paused: bool) -> Vec<String> {
    let b = |k: &str| if flag(s, k) { 1 } else { 0 };
    let mut c = vec![
        format!("media {}", b("widgetMusic")),
        format!("mprio {}", b("musicPriority")),
        format!("audio {}", if flag(s, "widgetSound") || flag(s, "volumeOsd") { 1 } else { 0 }), // the volume pop-up needs it too
    ];
    for (key, watcher) in HUD_WATCHERS {
        c.push(format!("hud {watcher} {}", b(key)));
    }
    c.push(format!("fullscreen {}", b("hideInFullscreen")));
    c.push(format!("fsmonitor {}", text(s, "display")));
    c.push(format!("pause {}", if paused { 1 } else { 0 }));
    c.push(format!("fg {}", if flag(s, "widgetTime") || flag(s, "idleFace") { 1 } else { 0 }));
    c.push(format!("pinghost {}", text(s, "pingHost")));
    c.push(format!("idle {}", num(s, "idleMinutes")));
    c.push(format!("faceidle {}", num(s, "faceSleepSeconds")));
    let fps = FPS_WANTED.load(std::sync::atomic::Ordering::Relaxed) && flag(s, "fpsCounter");
    c.push(format!("fps {}", if fps { 1 } else { 0 }));
    c
}

fn apply_helper_settings(app: &AppHandle) {
    let l = lagon(app);
    let cmds = {
        let s = lock(&l);
        helper_commands(&s.settings, s.paused)
    };
    for c in cmds {
        l.helper.send(&c);
    }
}

// ---------------- helper ----------------

fn start_helper(app: &AppHandle) {
    let (a1, a2) = (app.clone(), app.clone());
    match lagon(app).helper.start(move |line| on_helper_line(&a1, line), move |g| on_helper_exit(&a2, g)) {
        Ok(_) => apply_helper_settings(app),
        Err(e) => eprintln!("[helper] {e}"),
    }
}

fn on_helper_exit(app: &AppHandle, generation: u64) {
    let l = lagon(app);
    if !l.helper.is_current(generation) {
        return; // stopped on purpose
    }
    l.helper.forget();
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(2));
        let l = lagon(&app);
        let (quitting, needed) = {
            let s = lock(&l);
            (s.quitting, helper_needed(&s.settings))
        };
        if !quitting && needed && !l.helper.running() {
            start_helper(&app);
        }
    });
}

/// Start / stop the background work to match the ticked widgets.
fn apply_widgets(app: &AppHandle) {
    let l = lagon(app);
    let (needed, music, time, media_shown) = {
        let s = lock(&l);
        let shown = s.last_state.as_ref().is_some_and(|m| m["active"].as_bool() == Some(true));
        (helper_needed(&s.settings), flag(&s.settings, "widgetMusic"), flag(&s.settings, "widgetTime"), shown)
    };
    if !music && media_shown {
        clear_media(app);
    }
    let running = l.helper.running();
    if needed && !running {
        start_helper(app); // sends its settings on start
    } else if !needed && running {
        l.helper.stop();
    } else {
        apply_helper_settings(app);
    }
    if !time {
        lock(&l).usage.stop(); // stop counting now
    }
}

fn on_helper_line(app: &AppHandle, line: &str) {
    let Ok(mut msg) = serde_json::from_str::<Value>(line) else { return };
    let l = lagon(app);
    match msg["t"].as_str().unwrap_or("") {
        "media" => {
            // (a freshly started helper may report once before it receives "media 0")
            if flag(&lock(&l).settings, "widgetMusic") {
                msg["type"] = json!("state");
                on_media_state(app, msg);
            }
        }
        "audio" => on_audio(app, msg),
        "stats" => emit(app, "sys:stats", msg),
        "fps" | "fpsaccess" | "fpsgrant" => emit(app, "sys:fps", msg),
        "hud" => emit(app, "sys:hud", msg),
        "icon" => {
            let exe = msg["exe"].as_str().unwrap_or("").to_string();
            let data = msg["data"].as_str().unwrap_or("").to_string();
            let audio = {
                let mut s = lock(&l);
                s.icons.insert(exe, Some(data));
                s.last_audio.clone()
            };
            if let Some(a) = audio {
                on_audio(app, a);
            }
        }
        "fullscreen" => {
            lock(&l).fullscreen = msg["on"].as_bool().unwrap_or(false);
            apply_visibility(app);
        }
        "fg" => {
            {
                let mut s = lock(&l);
                if flag(&s.settings, "widgetTime") {
                    s.usage.on_foreground(&msg);
                }
            }
            // the face sleeps after its own (short) delay
            emit(app, "face:away", json!(!msg["awake"].as_bool().unwrap_or(true)));
        }
        "error" => eprintln!("[helper] {}", msg["m"]),
        _ => {}
    }
}

// ---------------- now playing ----------------

fn clear_media(app: &AppHandle) {
    lock(&lagon(app)).last_track_key = None;
    on_media_state(app, json!({ "type": "state", "active": false }));
}

fn on_media_state(app: &AppHandle, mut st: Value) {
    let l = lagon(app);
    let fetch_key = {
        let mut s = lock(&l);
        let active = st["active"].as_bool() == Some(true);
        // keep the artwork between updates (the helper only sends it on track change)
        if active && st.get("art").is_none() {
            if let Some(last) = &s.last_state {
                let same = ["title", "artist", "app"].iter().all(|k| last[k] == st[k]);
                if same && last["art"].is_string() {
                    st["art"] = last["art"].clone();
                }
            }
        }
        s.last_state = Some(st.clone());
        let key = active.then(|| format!("{}|{}", st["artist"].as_str().unwrap_or(""), st["title"].as_str().unwrap_or("")));
        if key.is_some() && key != s.last_track_key && flag(&s.settings, "widgetLyrics") {
            s.last_track_key = key.clone();
            key
        } else {
            None
        }
    };
    emit(app, "media:state", st.clone());
    if let Some(key) = fetch_key {
        let app = app.clone();
        thread::spawn(move || match lyrics::get(&st) {
            Ok(mut ly) => {
                if lock(&lagon(&app)).last_track_key.as_deref() == Some(key.as_str()) {
                    ly["key"] = json!(key);
                    emit(&app, "media:lyrics", ly);
                }
            }
            Err(e) => eprintln!("[lyrics] {e}"),
        });
    }
}

// play/pause, next, previous, seek: forwarded to the helper as mtoggle / mnext / mprev / mseek <ms>
static SEEK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^seek \d+$").unwrap());

#[tauri::command]
async fn media_command(app: AppHandle, cmd: String) {
    if matches!(cmd.as_str(), "toggle" | "next" | "prev") || SEEK.is_match(&cmd) {
        send_helper(&app, &format!("m{cmd}"));
    }
}

// ---------------- sound and icons ----------------

/// Adds each app's icon (asked once from the helper) and drops the paths before sending.
fn with_icons(s: &mut State, apps: &mut [Value], requests: &mut Vec<String>) {
    for item in apps.iter_mut() {
        let exe = item["exe"].as_str().unwrap_or("").to_string();
        let icon = match s.icons.get(&exe) {
            Some(Some(d)) => d.clone(),
            Some(None) => String::new(),
            None => {
                if !exe.is_empty() {
                    s.icons.insert(exe.clone(), None);
                    requests.push(exe.clone());
                }
                String::new()
            }
        };
        item["icon"] = json!(icon);
        if let Some(o) = item.as_object_mut() {
            o.remove("exe");
        }
    }
}

fn on_audio(app: &AppHandle, raw: Value) {
    let l = lagon(app);
    let mut requests = Vec::new();
    let mut page = raw.clone();
    {
        let mut s = lock(&l);
        s.last_audio = Some(raw);
        if let Some(apps) = page["apps"].as_array_mut() {
            with_icons(&mut s, apps, &mut requests);
        }
    }
    for exe in requests {
        l.helper.send(&format!("icon {exe}"));
    }
    emit(app, "sys:audio", page);
}

// only well-formed commands reach the helper
static SYS_COMMANDS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    let num = r"(0(\.\d+)?|1(\.0+)?)";
    let key = r"[^\r\n]{1,120}";
    [
        format!("^master {num}$"),
        "^mute [01]$".to_string(),
        format!("^app {key} {num}$"),
        format!("^appmute {key} [01]$"),
        "^stats [01]$".to_string(),
        "^fps [01]$".to_string(),
        "^fpscheck$".to_string(),
        "^fpsgrant$".to_string(),
    ]
    .iter()
    .map(|r| Regex::new(r).unwrap())
    .collect()
});

#[tauri::command]
async fn sys_command(app: AppHandle, cmd: String) {
    if SYS_COMMANDS.iter().any(|r| r.is_match(&cmd)) {
        if let Some(v) = cmd.strip_prefix("fps ") {
            FPS_WANTED.store(v == "1", std::sync::atomic::Ordering::Relaxed);
        }
        send_helper(&app, &cmd);
    }
}

#[tauri::command]
async fn get_usage(app: AppHandle) -> Value {
    let l = lagon(&app);
    let mut requests = Vec::new();
    let summary = {
        let mut s = lock(&l);
        let mut sum = s.usage.summary();
        if let Some(apps) = sum["apps"].as_array_mut() {
            with_icons(&mut s, apps, &mut requests);
        }
        sum
    };
    for exe in requests {
        l.helper.send(&format!("icon {exe}"));
    }
    summary
}

// ---------------- window, hover, visibility ----------------

/// The screen chosen in the settings (by device name), or the main one if it isn't connected.
fn target_monitor(app: &AppHandle, w: &WebviewWindow) -> Option<tauri::Monitor> {
    let want = text(&lock(&lagon(app)).settings, "display").to_string();
    if want != "primary" {
        if let Ok(all) = w.available_monitors() {
            if let Some(m) = all.into_iter().find(|m| m.name().map(String::as_str) == Some(want.as_str())) {
                return Some(m);
            }
        }
    }
    w.primary_monitor().ok().flatten()
}

/// The transparent window hugs the top edge of the chosen screen: centred, or in the left / right
/// corner; its size follows the island size setting (the page is zoomed by the same factor).
fn place_window(app: &AppHandle) {
    let Some(w) = main_window(app) else { return };
    let Some(m) = target_monitor(app, &w) else { return };
    let (pos, zoom) = {
        let l = lagon(app);
        let s = lock(&l);
        (text(&s.settings, "position").to_string(), num(&s.settings, "islandScale").max(50) as f64 / 100.0)
    };
    let scale = m.scale_factor();
    let (mx, my, mw) = (m.position().x as f64, m.position().y, m.size().width as f64);
    let ww = (WIN_W * zoom * scale).round();
    let wh = (WIN_H * zoom * scale).round();
    if w.outer_size().ok().map(|z| (z.width as f64, z.height as f64)) != Some((ww, wh)) {
        let _ = w.set_size(tauri::PhysicalSize::new(ww as u32, wh as u32));
    }
    // WebView2 multiplies the page by the Windows "Text size" (Accessibility) on top of the screen
    // scale: at 125 % the card no longer fit the window (Settings cut) and the hover zone (computed
    // with the screen scale only) no longer matched the island. Dividing it out keeps the page at
    // exactly island size x screen scale, whatever the text size.
    let page_zoom = zoom / text_scale();
    let cur_zoom = lock(&lagon(app)).island.page_zoom;
    if (cur_zoom - page_zoom).abs() > 1e-6 || !ZOOM_SET.swap(true, std::sync::atomic::Ordering::SeqCst) {
        let _ = w.set_zoom(page_zoom);
    }
    let x = match pos.as_str() {
        "left" => mx,
        "right" => mx + mw - ww,
        _ => mx + (mw - ww) / 2.0,
    };
    let target = PhysicalPosition::new(x.round() as i32, my);
    if w.outer_position().ok() != Some(target) {
        let _ = w.set_position(target);
    }
    let l = lagon(app);
    let mut s = lock(&l);
    s.island.win_pos = (target.x as f64, target.y as f64);
    s.island.scale = scale;
    s.island.zoom = zoom;
    s.island.page_zoom = page_zoom;
}

/// Windows "Text size" (Settings > Accessibility), 1.0 to 2.25; 1.0 when never changed.
fn text_scale() -> f64 {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Accessibility")
        .and_then(|k| k.get_value::<u32, _>("TextScaleFactor"))
        .map(|v| (v as f64 / 100.0).clamp(1.0, 2.25))
        .unwrap_or(1.0)
}

static ZOOM_SET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn set_hovered(app: &AppHandle, on: bool) {
    {
        let l = lagon(app);
        let mut s = lock(&l);
        s.island.hovered = on;
        s.island.outside_since = None;
    }
    if !on {
        set_keyboard(app, false);
    }
    if let Some(w) = main_window(app) {
        let _ = w.set_ignore_cursor_events(!on);
    }
    emit(app, "island:hover", json!(on));
}

/// The cursor is polled (cheap) instead of a global mouse hook; the window's click-through
/// state only changes on enter and leave. Also follows the cursor for the little face's eyes.
fn hover_tick(app: &AppHandle) {
    let Some((px, py)) = win32::cursor() else { return };
    let pointer = win32::cursor_shown();
    let l = lagon(app);
    let mut change = None;
    let mut look = None;
    {
        let mut s = lock(&l);
        if !s.island.visible {
            return;
        }
        // Windows hides the pointer while you type ("hide pointer while typing"): while Lagon has the
        // keyboard that is not a game aiming, the bar must stay open (it closed at every key, 0.12.2)
        let shown = pointer || s.island.keyboard;
        let position = text(&s.settings, "position").to_string();
        let isl = &mut s.island;
        let (pos, screen) = (isl.win_pos, isl.scale);
        let scale = screen * isl.zoom; // CSS px -> physical px (screen scale x island size)
        // only the visible island counts: a closed one must not swallow clicks around it
        let (iw, ih) = if isl.open { isl.open_size } else { isl.compact };
        let pad = if isl.hovered { 10.0 } else { 2.0 } * scale;
        let (bx, by, bw, iw, edge) = (pos.0, pos.1, WIN_W * scale, iw * scale, EDGE * scale);
        let _ = screen;
        let (left, right) = match position.as_str() {
            "left" => (bx + edge, bx + edge + iw),
            "right" => (bx + bw - edge - iw, bx + bw - edge),
            _ => (bx + bw / 2.0 - iw / 2.0, bx + bw / 2.0 + iw / 2.0),
        };
        // a hidden pointer means a game is using the mouse (aiming): the island stays shut and
        // click-through, so the pointer never shows up over it and clicks stay in the game
        let inside = shown && py >= by && py <= by + ih * scale + pad && px >= left - pad && px <= right + pad;

        if isl.face_active && (px, py) != isl.look_px {
            isl.look_px = (px, py);
            let x = ((px - (left + right) / 2.0) / scale / 450.0).clamp(-1.0, 1.0);
            let y = ((py - (by + 18.0 * scale)) / scale / 300.0).clamp(-1.0, 1.0);
            let moved = (x - isl.look.0).abs() + (y - isl.look.1).abs() >= 0.04;
            if moved && isl.look_at.elapsed() >= Duration::from_millis(50) {
                isl.look = (x, y);
                isl.look_at = Instant::now();
                look = Some((x, y));
            }
        }

        if inside {
            isl.outside_since = None;
            if !isl.hovered {
                change = Some(true);
            }
        } else if isl.hovered {
            match isl.outside_since {
                None => isl.outside_since = Some(Instant::now()),
                Some(t) if t.elapsed() > Duration::from_millis(180) => change = Some(false),
                _ => {}
            }
        }
    }
    if let Some((x, y)) = look {
        emit(app, "face:look", json!({ "x": x, "y": y }));
    }
    if let Some(on) = change {
        set_hovered(app, on);
    }
}

fn watch_hover(app: AppHandle) {
    thread::spawn(move || {
        let mut last_place = Instant::now();
        let mut last_theme = windows_theme_value();
        loop {
            thread::sleep(Duration::from_millis(30));
            hover_tick(&app);
            // follow resolution / primary-monitor changes
            if last_place.elapsed() > Duration::from_secs(2) {
                last_place = Instant::now();
                place_window(&app);
                // Windows light / dark mode or accent colour changed (two registry reads)
                let paused = lock(&lagon(&app)).paused;
                if !paused {
                    let theme = windows_theme_value();
                    if theme != last_theme {
                        last_theme = theme.clone();
                        emit(&app, "theme:windows", theme);
                    }
                }
            }
        }
    });
}

/// Windows' mode (light / dark, as used by the taskbar) and accent colour ("#rrggbb"), for the
/// "follow Windows" appearance options.
fn windows_theme_value() -> Value {
    let cu = RegKey::predef(HKEY_CURRENT_USER);
    let light = cu
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("SystemUsesLightTheme"))
        .map(|v| v != 0)
        .unwrap_or(false);
    // DWORD 0xAABBGGRR
    let accent = cu
        .open_subkey(r"Software\Microsoft\Windows\DWM")
        .and_then(|k| k.get_value::<u32, _>("AccentColor"))
        .ok()
        .map(|c| format!("#{:02x}{:02x}{:02x}", c & 0xff, (c >> 8) & 0xff, (c >> 16) & 0xff));
    json!({ "light": light, "accent": accent })
}

#[tauri::command]
fn windows_theme() -> Value {
    windows_theme_value()
}

/// The window never takes focus (so games keep it), except while typing in a settings field.
fn set_keyboard(app: &AppHandle, on: bool) {
    {
        let l = lagon(app);
        let mut s = lock(&l);
        if s.island.keyboard == on {
            return;
        }
        s.island.keyboard = on;
    }
    let Some(w) = main_window(app) else { return };
    let _ = w.set_focusable(on);
    if on {
        if let Some(h) = hwnd(&w) {
            win32::focus(h);
        }
        let _ = w.set_focus();
    }
}

/// While hidden for a fullscreen app (a game…), everything stops except the fullscreen check;
/// the app in front is still looked at every 5 s so the screen time keeps counting.
fn set_paused(app: &AppHandle, on: bool) {
    {
        let l = lagon(app);
        let mut s = lock(&l);
        if s.paused == on {
            return;
        }
        s.paused = on;
    }
    send_helper(app, &format!("pause {}", if on { 1 } else { 0 }));
    emit(app, "island:paused", json!(on));
}

/// Fullscreen app in front (game, video, F11 browser): hide the island until it leaves.
fn apply_visibility(app: &AppHandle) {
    let l = lagon(app);
    let (hide, visible, hovered) = {
        let s = lock(&l);
        (flag(&s.settings, "hideInFullscreen") && s.fullscreen && !s.note_mode, s.island.visible, s.island.hovered)
    };
    let Some(w) = main_window(app) else { return };
    if hide && visible {
        if hovered {
            set_hovered(app, false);
        }
        let _ = w.hide();
        lock(&l).island.visible = false;
        set_paused(app, true);
    } else if !hide && !visible {
        set_paused(app, false);
        let _ = w.show(); // the window is not focusable: showing it doesn't take the focus
        let _ = w.set_always_on_top(true);
        lock(&l).island.visible = true;
    }
}

// ---------------- page commands ----------------

#[tauri::command]
async fn set_sizes(app: AppHandle, sizes: Value) {
    let size = |v: &Value| (v["w"].as_f64(), v["h"].as_f64());
    if let ((Some(cw), Some(ch)), (Some(ow), Some(oh))) = (size(&sizes["compact"]), size(&sizes["open"])) {
        let l = lagon(&app);
        let mut s = lock(&l);
        s.island.compact = (cw, ch);
        s.island.open_size = (ow, oh);
    }
}

#[tauri::command]
async fn set_open(app: AppHandle, open: bool) {
    lock(&lagon(&app)).island.open = open;
}

#[tauri::command]
async fn keyboard(app: AppHandle, on: bool) {
    set_keyboard(&app, on);
}

#[tauri::command]
async fn face_active(app: AppHandle, on: bool) {
    lock(&lagon(&app)).island.face_active = on;
}

#[tauri::command]
async fn get_settings(app: AppHandle) -> Value {
    public_settings(&app)
}

#[tauri::command]
async fn set_setting(app: AppHandle, key: String, value: Value) -> Value {
    change_setting(&app, key, value)
}

/// Focus mode on / off (shortcut, tray menu): same path as a click in the settings.
fn toggle_focus(app: &AppHandle) {
    let on = flag(&lock(&lagon(app)).settings, "focusMode");
    change_setting(app, "focusMode".into(), json!(!on));
}

/// "ctrl+alt+f" -> (modifiers, virtual key); anything else: no shortcut.
fn hotkey_spec(spec: &str) -> (u32, u32) {
    let mut mods = 0;
    let mut vk = 0;
    for part in spec.split('+') {
        match part {
            "ctrl" => mods |= 2,
            "alt" => mods |= 1,
            "shift" => mods |= 4,
            k if k.len() == 1 && k.as_bytes()[0].is_ascii_lowercase() => vk = k.as_bytes()[0].to_ascii_uppercase() as u32,
            k if k.len() == 1 && k.as_bytes()[0].is_ascii_digit() => vk = k.as_bytes()[0] as u32, // VK_0..VK_9
            k if k.starts_with('f') && k[1..].parse::<u32>().is_ok_and(|n| (1..=12).contains(&n)) => {
                vk = 0x70 + k[1..].parse::<u32>().unwrap_or(1) - 1 // VK_F1..VK_F12
            }
            _ => return (0, 0),
        }
    }
    if mods == 0 || vk == 0 { (0, 0) } else { (mods, vk) }
}

const HOTKEYS: [(u32, &str); 6] = [
    (1, "focusHotkey"),
    (2, "discordMuteHotkey"),
    (3, "discordDeafHotkey"),
    (4, "reloadHotkey"),
    (5, "noteHotkey"),
    (6, "resHotkey"),
];

/// Registers the shortcuts chosen in the settings (focus mode, Discord mic, Discord deafen).
fn apply_hotkey(app: &AppHandle) {
    let l = lagon(app);
    let tid = *l.hotkey_thread.lock().unwrap();
    for (id, key) in HOTKEYS {
        let (mods, vk) = hotkey_spec(text(&lock(&l).settings, key));
        win32::set_hotkey(tid, id, mods, vk);
    }
    // tell the page which ones Windows refused (already taken by another app)
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        emit(&app, "hotkeys:state", hotkeys_value());
    });
}

/// {"focusHotkey": "ok" | "taken" | "off", …}
fn hotkeys_value() -> Value {
    let mut v = serde_json::Map::new();
    for (id, key) in HOTKEYS {
        let s = match win32::hotkey_state(id) {
            1 => "ok",
            2 => "taken",
            _ => "off",
        };
        v.insert(key.to_string(), json!(s));
    }
    Value::Object(v)
}

#[tauri::command]
async fn hotkeys_state() -> Value {
    hotkeys_value()
}

/// While a new shortcut is being typed in the settings, Lagon's own shortcuts are released, so the
/// keys reach the page instead of triggering them.
#[tauri::command]
async fn hotkeys_pause(app: AppHandle, on: bool) {
    if on {
        let tid = *lagon(&app).hotkey_thread.lock().unwrap();
        for (id, _) in HOTKEYS {
            win32::set_hotkey(tid, id, 0, 0);
        }
    } else {
        apply_hotkey(&app);
    }
}

fn reload_page(app: &AppHandle) {
    if let Some(w) = main_window(app) {
        let _ = w.eval("location.reload()");
    }
}

fn on_hotkey(app: &AppHandle, id: i32) {
    match id {
        1 => toggle_focus(app),
        2 => discord_toggle(app, false),
        3 => discord_toggle(app, true),
        4 => reload_page(app),
        5 => quick_note(app),
        6 => {
            let app = app.clone();
            thread::spawn(move || res_toggle_now(&app, true));
        }
        _ => {}
    }
}

// ---------------- clips (NVIDIA instant replay) ----------------
// "Tester le clip" in the Clips tab presses the user's NVIDIA "save instant replay" shortcut, read from
// NVIDIA's own settings (a simulated key, like a Stream Deck; nothing touches the game), then waits for
// the file. One clip at most every 4 s. (The voice commands were removed in 0.20.0.)

static LAST_CLIP: Mutex<Option<Instant>> = Mutex::new(None);

/// NVIDIA's "save instant replay" keys (virtual-key codes), from HKCU\...\ShadowPlay\NVSPCAPS
/// (DVRHKeyCount + DVRHKey0..n, 4-byte little-endian values); NVIDIA's default Alt+F10 otherwise.
fn nvidia_clip_keys() -> (Vec<u8>, bool) {
    let read = || -> Option<Vec<u8>> {
        let k = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\NVIDIA Corporation\Global\ShadowPlay\NVSPCAPS").ok()?;
        let num = |name: &str| -> Option<u32> {
            let b = k.get_raw_value(name).ok()?.bytes;
            (b.len() >= 4).then(|| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        };
        let count = num("DVRHKeyCount")?;
        if count == 0 || count > 4 {
            return None;
        }
        let keys: Option<Vec<u8>> = (0..count).map(|i| num(&format!("DVRHKey{i}")).filter(|v| (1..=0xFE).contains(v)).map(|v| v as u8)).collect();
        keys.filter(|k| k.iter().any(|&v| !matches!(v, 0x10 | 0x11 | 0x12)))
    };
    match read() {
        Some(k) => (k, true),
        None => (vec![0x12, 0x79], false), // Alt + F10
    }
}

fn keys_label(keys: &[u8]) -> String {
    keys.iter()
        .map(|&v| match v {
            0x10 => "Maj".to_string(),
            0x11 => "Ctrl".to_string(),
            0x12 => "Alt".to_string(),
            0x30..=0x39 | 0x41..=0x5A => (v as char).to_string(),
            0x70..=0x87 => format!("F{}", v - 0x6F),
            _ => format!("touche {v:#04x}"),
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

/// Presses NVIDIA's save-replay shortcut (at most once every 4 s) and tells the page.
fn clip_now(app: &AppHandle) {
    {
        let mut last = LAST_CLIP.lock().unwrap_or_else(|e| e.into_inner());
        if last.is_some_and(|t| t.elapsed() < Duration::from_secs(4)) {
            return;
        }
        *last = Some(Instant::now());
    }
    let (keys, _) = nvidia_clip_keys();
    let label = keys_label(&keys);
    let before = newest_clip().map(|c| c.1); // the clip that was already there
    thread::spawn(move || win32::press_keys(&keys));
    emit(app, "clip:sent", json!({ "keys": label }));
    watch_clip(app.clone(), before);
}

/// Where NVIDIA saves its clips: DefaultPathW in its settings (UTF-16), else Videos\NVIDIA.
fn nvidia_clip_dir() -> Option<std::path::PathBuf> {
    let from_reg = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\NVIDIA Corporation\Global\ShadowPlay\NVSPCAPS")
        .ok()
        .and_then(|k| k.get_raw_value("DefaultPathW").ok())
        .map(|v| {
            let w: Vec<u16> = v.bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
            String::from_utf16_lossy(&w)
        })
        .filter(|s| !s.is_empty())
        .map(std::path::PathBuf::from);
    from_reg
        .or_else(|| std::env::var_os("USERPROFILE").map(|h| std::path::PathBuf::from(h).join("Videos").join("NVIDIA")))
        .filter(|d| d.is_dir())
}

/// The newest .mp4 in NVIDIA's folder or one level below (one folder per game): (path, modified, size).
fn newest_clip() -> Option<(std::path::PathBuf, std::time::SystemTime, u64)> {
    let dir = nvidia_clip_dir()?;
    let mut best: Option<(std::path::PathBuf, std::time::SystemTime, u64)> = None;
    let mut look = |d: &std::path::Path| {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            let is_mp4 = p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mp4"));
            if !is_mp4 {
                continue;
            }
            if let Ok(m) = e.metadata() {
                let t = m.modified().unwrap_or(std::time::UNIX_EPOCH);
                if best.as_ref().map_or(true, |b| t > b.1) {
                    best = Some((p, t, m.len()));
                }
            }
        }
    };
    look(&dir);
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            look(&e.path());
        }
    }
    best
}

/// What the page shows of a clip (the path stays here: the page asks to open "the last clip").
fn clip_value(c: &(std::path::PathBuf, std::time::SystemTime, u64)) -> Value {
    let at = c.1.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let game = c.0.parent().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let name = c.0.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    json!({ "game": game, "name": name, "at": at, "size": c.2 })
}

/// After the keys: waits (up to 15 s) for NVIDIA's new file, then "clip:saved", else "clip:failed".
fn watch_clip(app: AppHandle, before: Option<std::time::SystemTime>) {
    thread::spawn(move || {
        let start = Instant::now();
        let mut last_size: Option<u64> = None;
        while start.elapsed() < Duration::from_secs(15) {
            thread::sleep(Duration::from_millis(700));
            let Some(c) = newest_clip() else { continue };
            if before.is_some_and(|b| c.1 <= b) {
                continue; // still the previous clip
            }
            if c.2 > 0 && last_size == Some(c.2) {
                emit(&app, "clip:saved", clip_value(&c)); // written and no longer growing
                return;
            }
            last_size = Some(c.2);
        }
        emit(&app, "clip:failed", json!({ "folder": nvidia_clip_dir().is_some() }));
    });
}

#[tauri::command]
async fn clip_last() -> Value {
    newest_clip().map(|c| clip_value(&c)).unwrap_or(Value::Null)
}

/// "Regarder" plays the last clip with the default player, "Dossier" shows it in the Explorer.
#[tauri::command]
async fn clip_open(what: String) {
    let Some((path, ..)) = newest_clip() else { return };
    let mut cmd = std::process::Command::new("explorer.exe");
    if what == "folder" {
        cmd.arg(format!("/select,{}", path.display()));
    } else {
        cmd.arg(&path);
    }
    let _ = cmd.spawn();
}

/// The NVIDIA shortcut shown in the Clips tab.
#[tauri::command]
async fn clip_keys() -> Value {
    let (keys, found) = nvidia_clip_keys();
    json!({ "keys": keys_label(&keys), "nvidia": found })
}

/// "Tester le clip" in the Clips tab.
#[tauri::command]
async fn clip_test(app: AppHandle) {
    clip_now(&app);
}

// ---------------- screen resolution ----------------
// The "Écran" tile in the PC tab (and its shortcut): switches the primary screen between its normal
// resolution and the stretched one chosen in the settings (1280×960 by default), keeping the refresh
// rate. The stretched one is temporary (gone after a restart); Windows' own settings are left alone,
// unless they already were the stretched resolution (then the normal one is saved back).

static RES_BUSY: Mutex<()> = Mutex::new(());
/// The resolution before the last switch to stretched (the way back if Windows' saved one is stretched).
static RES_BEFORE: Mutex<Option<win32::Res>> = Mutex::new(None);

/// The stretched resolution chosen in the settings ("1280x960").
fn res_chosen(app: &AppHandle) -> (u32, u32) {
    let spec = text(&lock(&lagon(app)).settings, "stretchRes").to_string();
    let mut it = spec.split('x').map(|n| n.parse::<u32>().unwrap_or(0));
    match (it.next(), it.next()) {
        (Some(w), Some(h)) if w > 0 && h > 0 => (w, h),
        _ => (1280, 960),
    }
}

/// The screen's normal size: its biggest mode.
fn res_native(modes: &[win32::Res]) -> Option<(u32, u32)> {
    modes.iter().map(|m| (m.0, m.1)).max_by_key(|&(w, h)| (w as u64 * h as u64, w))
}

/// The sizes the screen offers, its normal one excepted, biggest first (the choices in the settings).
fn res_sizes(modes: &[win32::Res]) -> Vec<(u32, u32)> {
    let native = res_native(modes);
    let mut out: Vec<(u32, u32)> = Vec::new();
    for m in modes {
        if Some((m.0, m.1)) != native && !out.contains(&(m.0, m.1)) {
            out.push((m.0, m.1));
        }
    }
    out.sort_by_key(|&(w, h)| std::cmp::Reverse((w, h)));
    out
}

/// The chosen size if the screen has it, else the closest one of the same shape (4:3…), else the
/// closest shape. None: the screen has a single size.
fn res_pick(modes: &[win32::Res], (cw, ch): (u32, u32)) -> Option<(u32, u32)> {
    let sizes = res_sizes(modes);
    if sizes.contains(&(cw, ch)) {
        return Some((cw, ch));
    }
    let ratio = |w: u32, h: u32| w as f64 / h.max(1) as f64;
    let area = |w: u32, h: u32| w as f64 * h as f64;
    sizes.into_iter().min_by(|a, b| {
        let key = |&(w, h): &(u32, u32)| {
            ((ratio(w, h) - ratio(cw, ch)).abs() * 100.0).round() as i64 * 1_000_000_000_000 + (area(w, h) - area(cw, ch)).abs() as i64
        };
        key(a).cmp(&key(b))
    })
}

/// The resolution the tile switches to (see res_pick).
fn res_target(app: &AppHandle, modes: &[win32::Res]) -> (u32, u32) {
    let chosen = res_chosen(app);
    res_pick(modes, chosen).unwrap_or(chosen)
}

/// {w, h, hz, target: "1280x960", chosen: "1280x960", stretched, supported, sizes: [[w, h]…], native: [w, h]}
fn res_value(app: &AppHandle) -> Value {
    let modes = win32::screen_modes();
    let (cw, ch) = res_chosen(app);
    let (tw, th) = res_target(app, &modes);
    let Some((w, h, hz)) = win32::screen_res() else { return json!({ "error": "read" }) };
    let supported = modes.iter().any(|m| m.0 == tw && m.1 == th);
    let sizes: Vec<[u32; 2]> = res_sizes(&modes).into_iter().map(|(a, b)| [a, b]).collect();
    let native = res_native(&modes).map(|(a, b)| [a, b]);
    json!({ "w": w, "h": h, "hz": hz, "target": format!("{tw}x{th}"), "chosen": format!("{cw}x{ch}"),
            "stretched": w == tw && h == th, "supported": supported, "sizes": sizes, "native": native })
}

/// The best refresh rate for `w`×`h`: the current one if possible, else the highest.
fn res_hz(modes: &[win32::Res], w: u32, h: u32, now: u32) -> Option<u32> {
    let hz: Vec<u32> = modes.iter().filter(|m| m.0 == w && m.1 == h).map(|m| m.2).collect();
    if hz.contains(&now) { Some(now) } else { hz.into_iter().max() }
}

/// Normal <-> stretched. Blocking (Windows takes a second or two): never called with a lock held.
fn res_toggle_now(app: &AppHandle, from_key: bool) {
    let Ok(_busy) = RES_BUSY.try_lock() else { return };
    let modes = win32::screen_modes();
    let (tw, th) = res_target(app, &modes);
    let mut error = None;
    match win32::screen_res() {
        None => error = Some("read"),
        Some((w, h, hz)) if w == tw && h == th => {
            // back to normal: Windows' saved mode, or (if that one is stretched too) the one before
            // the switch, else the biggest real mode
            let before = RES_BEFORE.lock().ok().and_then(|b| *b).filter(|b| (b.0, b.1) != (tw, th));
            match win32::saved_res() {
                Some((sw, sh, _)) if (sw, sh) != (tw, th) => {
                    if win32::reset_screen_res() != 0 {
                        error = Some("failed");
                    }
                }
                _ if before.is_some_and(|b| modes.contains(&b)) => {
                    let b = before.unwrap_or((0, 0, 0));
                    if win32::set_screen_res(b.0, b.1, b.2, true) != 0 {
                        error = Some("failed");
                    }
                }
                _ => {
                    let big = modes.iter().filter(|m| (m.0, m.1) != (tw, th)).max_by_key(|m| (m.0 as u64 * m.1 as u64, m.2));
                    match big.and_then(|b| res_hz(&modes, b.0, b.1, hz).map(|z| (b.0, b.1, z))) {
                        Some((bw, bh, bz)) if win32::set_screen_res(bw, bh, bz, true) == 0 => {}
                        _ => error = Some("failed"),
                    }
                }
            }
        }
        Some((w, h, hz)) => match res_hz(&modes, tw, th, hz) {
            None => error = Some("unsupported"),
            Some(z) => {
                if win32::set_screen_res(tw, th, z, false) != 0 {
                    error = Some("failed");
                } else if let Ok(mut b) = RES_BEFORE.lock() {
                    *b = Some((w, h, hz));
                }
            }
        },
    }
    place_window(app);
    let mut v = res_value(app);
    v["changed"] = json!(error.is_none());
    v["fromKey"] = json!(from_key);
    if let Some(e) = error {
        v["error"] = json!(e);
    }
    emit(app, "res:state", v);
}

#[tauri::command]
async fn res_state(app: AppHandle) -> Value {
    res_value(&app)
}

/// The "Écran" tile in the PC tab; the answer comes as a `res:state` event.
#[tauri::command]
async fn res_toggle(app: AppHandle) {
    let _ = tauri::async_runtime::spawn_blocking(move || res_toggle_now(&app, false)).await;
}

// ---------------- notes ----------------

/// Quick note shortcut: shows the island (even over a fullscreen game), takes the keyboard and
/// opens the note field; pressed again, it closes. The window that had the focus gets it back.
fn quick_note(app: &AppHandle) {
    let me = main_window(app).and_then(|w| hwnd(&w)).unwrap_or(0);
    let prev = win32::foreground();
    let start = {
        let l = lagon(app);
        let mut s = lock(&l);
        if !flag(&s.settings, "widgetNotes") {
            return;
        }
        if s.note_mode {
            false
        } else {
            s.note_mode = true;
            s.note_prev = if prev == me { 0 } else { prev };
            true
        }
    };
    if start {
        apply_visibility(app);
        set_keyboard(app, true);
        // set_keyboard does nothing if a settings field already had the keyboard: take the focus anyway
        if me != 0 {
            win32::focus(me);
        }
        emit(app, "notes:quick", json!(true));
    } else {
        note_end(app, true);
        emit(app, "notes:quick", json!(false));
    }
}

/// End of a quick note: keyboard released, focus back to the game (`restore`), hidden again if a
/// fullscreen app is in front.
fn note_end(app: &AppHandle, restore: bool) {
    let prev = {
        let l = lagon(app);
        let mut s = lock(&l);
        if !s.note_mode {
            return;
        }
        s.note_mode = false;
        std::mem::take(&mut s.note_prev)
    };
    set_keyboard(app, false);
    if restore && prev != 0 {
        win32::focus(prev);
    }
    apply_visibility(app);
}

#[tauri::command]
async fn note_quick_end(app: AppHandle, restore: bool) {
    note_end(&app, restore);
}

#[tauri::command]
async fn notes_get() -> Value {
    notes::load()
}

#[tauri::command]
async fn notes_save(notes: Value) -> bool {
    notes::save(&notes)
}

fn change_setting(app: &AppHandle, key: String, value: Value) -> Value {
    let app = app.clone();
    if !settings::valid(&key, &value) {
        return public_settings(&app);
    }
    let l = lagon(&app);
    if key == "openAtLogin" {
        let on = value.as_bool() == Some(true);
        set_login(on);
        if let Some(item) = l.login_item.lock().unwrap().as_ref() {
            let _ = item.set_checked(on);
        }
    } else {
        {
            let mut s = lock(&l);
            s.settings.insert(key.clone(), value.clone());
            if let Err(e) = settings::save(&s.settings) {
                eprintln!("[settings] {e}");
            }
        }
        if matches!(key.as_str(), "pingHost" | "idleMinutes" | "faceSleepSeconds" | "musicPriority") {
            apply_helper_settings(&app);
        }
        if matches!(key.as_str(), "position" | "islandScale" | "display") {
            place_window(&app);
        }
        if key == "display" {
            apply_helper_settings(&app); // fullscreen check follows the screen
        }
        if key.starts_with("widget") || key.starts_with("hud") || key == "idleFace" || key == "volumeOsd" || key == "hideInFullscreen" {
            apply_widgets(&app);
        }
        if key == "hideInFullscreen" && value == json!(false) {
            lock(&l).fullscreen = false;
            apply_visibility(&app);
        }
        if key.starts_with("valo") || key == "widgetValorant" {
            {
                let mut v = l.valo.lock().unwrap();
                v.next_fetch = Instant::now();
                if key != "widgetValorant" {
                    // another player or region: forget what was shown
                    v.stats = None;
                    v.raw = None;
                    v.games.clear();
                    v.last_match = None;
                    v.details = None;
                    v.error = None;
                }
            }
            valo_emit(&app);
        }
        if key.ends_with("Hotkey") {
            apply_hotkey(&app);
        }
        if key == "focusMode" {
            if let Some(item) = l.focus_item.lock().unwrap().as_ref() {
                let _ = item.set_checked(value == json!(true));
            }
        }
        if key == "widgetTwitch" {
            l.twitch.lock().unwrap().next_fetch = Instant::now();
            twitch_emit_status(&app);
        }
        if key == "widgetLyrics" && value == json!(true) {
            let last = {
                let mut s = lock(&l);
                s.last_track_key = None;
                s.last_state.clone()
            };
            if let Some(st) = last {
                on_media_state(&app, st);
            }
        }
    }
    let p = public_settings(&app);
    emit(&app, "settings:changed", p.clone());
    p
}

/// Screens for the settings: [{ id, label, primary }], in left-to-right order.
#[tauri::command]
async fn get_displays(app: AppHandle) -> Value {
    let Some(w) = main_window(&app) else { return json!([]) };
    let primary = w.primary_monitor().ok().flatten().and_then(|m| m.name().cloned());
    let mut list = w.available_monitors().unwrap_or_default();
    list.sort_by_key(|m| m.position().x);
    Value::Array(
        list.iter()
            .enumerate()
            .map(|(i, m)| {
                let name = m.name().cloned().unwrap_or_default();
                let is_primary = Some(&name) == primary.as_ref();
                json!({
                    "id": name,
                    "label": format!("Écran {}", i + 1),
                    "size": format!("{}×{}", m.size().width, m.size().height),
                    "primary": is_primary,
                })
            })
            .collect(),
    )
}

#[tauri::command]
async fn relaunch(app: AppHandle) {
    app.restart();
}

/// The page registered its listeners: send it what it missed (like Electron's did-finish-load).
#[tauri::command]
async fn page_ready(app: AppHandle) {
    note_end(&app, false); // reloaded in the middle of a quick note: don't stay shown over the game
    let (state, audio) = {
        let l = lagon(&app);
        let s = lock(&l);
        (s.last_state.clone(), s.last_audio.clone())
    };
    if let Some(st) = state {
        emit(&app, "media:state", st);
    }
    if let Some(a) = audio {
        on_audio(&app, a);
    }
    send_helper(&app, "stats 0"); // the page starts closed
    FPS_WANTED.store(false, std::sync::atomic::Ordering::Relaxed);
    send_helper(&app, "fps 0");
    twitch_emit_status(&app);
    let stats = lagon(&app).twitch.lock().unwrap().stats.clone();
    if let Some(st) = stats {
        emit(&app, "twitch:stats", st);
    }
    valo_emit(&app);
    discord_emit(&app);
    discord_send_avatars(&app);
    emit(&app, "obs:state", obs_value(&app));
    emit(&app, "update:state", update_value(&app));
}

// ---------------- Discord ----------------

struct DiscordState {
    tokens: Option<discord::Tokens>,
    status: &'static str, // off | noclient | signedout | authorizing | connected
    error: Option<String>,
    user: Option<String>,
    channel: Option<String>,
    members: Vec<Value>,
    mute: bool,
    deaf: bool,
    dms: bool, // Discord granted the notifications (DM pop-up)
    want_auth: bool,
    sign_out: bool,
    control: bool,            // Discord allowed Lagon to mute / deafen you
    want_toggle: Option<bool>, // asked: Some(false) mic, Some(true) deafen
    announce: bool,           // Lagon toggled: say the new state in a pop-up
    avatars: HashMap<String, String>, // picture address -> data: URL ("" while downloading)
}

fn discord_value(app: &AppHandle) -> Value {
    let l = lagon(app);
    let d = l.discord.lock().unwrap();
    json!({
        "status": d.status,
        "error": d.error,
        "user": d.user,
        "channel": d.channel,
        "members": d.members,
        "mute": d.mute,
        "deaf": d.deaf,
        "dms": d.dms,
        "control": d.control,
    })
}

fn discord_emit(app: &AppHandle) {
    emit(app, "discord:state", discord_value(app));
}

/// Changes what the page shows, then tells it (only if something changed).
fn discord_set(app: &AppHandle, f: impl FnOnce(&mut DiscordState)) {
    let before = discord_value(app);
    {
        let l = lagon(app);
        let mut d = l.discord.lock().unwrap();
        f(&mut d);
    }
    if discord_value(app) != before {
        discord_emit(app);
    }
}

fn discord_on(app: &AppHandle) -> bool {
    flag(&lock(&lagon(app)).settings, "widgetDiscord")
}

#[tauri::command]
async fn discord_state(app: AppHandle) -> Value {
    discord_value(&app)
}

/// "Se connecter": the loop asks Discord to show its "Authorize" window.
#[tauri::command]
async fn discord_connect(app: AppHandle) -> Value {
    discord_set(&app, |d| {
        d.want_auth = true;
        d.error = None;
    });
    discord_value(&app)
}

/// Mute / unmute (deafen: false) or deafen / undeafen (true) yourself in Discord.
fn discord_toggle(app: &AppHandle, deafen: bool) {
    discord_set(app, |d| {
        if d.status == "connected" && d.control {
            d.want_toggle = Some(deafen);
        }
    });
}

#[tauri::command]
async fn discord_toggle_cmd(app: AppHandle, deafen: bool) {
    discord_toggle(&app, deafen);
}

/// Signs in again to give Lagon the new permission (mute / deafen), keeping the widget on.
#[tauri::command]
async fn discord_reauthorize(app: AppHandle) -> Value {
    discord::delete_tokens();
    discord_set(&app, |d| {
        d.tokens = None;
        d.sign_out = true;
        d.want_auth = true;
        d.error = None;
    });
    discord_value(&app)
}

#[tauri::command]
async fn discord_disconnect(app: AppHandle) -> Value {
    discord::delete_tokens();
    discord_set(&app, |d| {
        d.tokens = None;
        d.sign_out = true;
        d.want_auth = false;
        d.error = None;
    });
    discord_value(&app)
}

/// Connects to the Discord app on this PC (retries every 10 s while it isn't open), signs in,
/// then follows the voice channel, mute / deafen and notifications until Discord closes.
fn discord_loop(app: AppHandle) {
    thread::spawn(move || loop {
        if !discord_on(&app) {
            discord_set(&app, |d| {
                d.status = "off";
                d.channel = None;
                d.members.clear();
            });
            thread::sleep(Duration::from_secs(2));
            continue;
        }
        let Some(mut pipe) = discord::Pipe::connect() else {
            discord_set(&app, |d| d.status = "noclient");
            thread::sleep(Duration::from_secs(10));
            continue;
        };
        if !pipe.hello() {
            discord_set(&app, |d| d.status = "noclient");
            thread::sleep(Duration::from_secs(10));
            continue;
        }
        discord_session(&app, &mut pipe);
        discord_set(&app, |d| {
            d.channel = None;
            d.members.clear();
            d.mute = false;
            d.deaf = false;
            d.sign_out = false;
            if d.status == "connected" || d.status == "authorizing" {
                d.status = "noclient";
            }
        });
        thread::sleep(Duration::from_secs(3));
    });
}

/// Signs in on this connection; None when the pipe closed or the widget was turned off.
fn discord_sign_in(app: &AppHandle, pipe: &mut discord::Pipe) -> Option<Value> {
    let l = lagon(app);
    loop {
        if !discord_on(app) {
            return None;
        }
        let tokens = l.discord.lock().unwrap().tokens.clone();
        if let Some(mut t) = tokens {
            if t.expiring() {
                match discord::refresh(&t) {
                    Ok(n) => {
                        discord::save_tokens(&n);
                        l.discord.lock().unwrap().tokens = Some(n.clone());
                        t = n;
                    }
                    Err(e) if e.contains(" 400") || e.contains(" 401") => {
                        discord::delete_tokens();
                        l.discord.lock().unwrap().tokens = None;
                        continue;
                    }
                    Err(e) => discord_set(app, |d| d.error = Some(e)), // try the old token anyway
                }
            }
            let n = pipe.command("AUTHENTICATE", json!({ "access_token": t.access }), None);
            match pipe.wait_for(&n, Duration::from_secs(10), &mut |_| {}) {
                Err(()) | Ok(None) => return None,
                Ok(Some(v)) if v["evt"] != "ERROR" => return Some(v["data"].clone()),
                Ok(Some(_)) => {
                    // token refused: one refresh, else sign in again
                    match discord::refresh(&t) {
                        Ok(n) => {
                            discord::save_tokens(&n);
                            l.discord.lock().unwrap().tokens = Some(n);
                        }
                        Err(_) => {
                            discord::delete_tokens();
                            l.discord.lock().unwrap().tokens = None;
                        }
                    }
                    continue;
                }
            }
        }

        // not signed in: wait for "Se connecter"
        discord_set(app, |d| {
            d.status = "signedout";
            d.sign_out = false;
        });
        loop {
            if !discord_on(app) {
                return None;
            }
            match pipe.poll() {
                Err(()) => return None,
                Ok(Some(_)) => continue,
                Ok(None) => {}
            }
            if l.discord.lock().unwrap().want_auth {
                break;
            }
            thread::sleep(Duration::from_millis(200));
        }
        discord_set(app, |d| {
            d.want_auth = false;
            d.status = "authorizing";
            d.error = None;
        });
        let mut scopes = discord::SCOPES_FULL;
        let code = loop {
            let n = pipe.command("AUTHORIZE", json!({ "client_id": discord::CLIENT_ID, "scopes": scopes }), None);
            match pipe.wait_for(&n, Duration::from_secs(180), &mut |_| {}) {
                Err(()) => return None,
                Ok(None) => break Err("Pas de réponse dans Discord (délai dépassé).".to_string()),
                Ok(Some(v)) if v["evt"] == "ERROR" => {
                    let msg = v["data"]["message"].as_str().unwrap_or("refusé").to_string();
                    let low = msg.to_lowercase();
                    let refused = low.contains("denied") || low.contains("cancel") || low.contains("closed");
                    if scopes.len() == discord::SCOPES_FULL.len() && !refused {
                        scopes = discord::SCOPES_VOICE; // notifications not allowed: voice only
                        continue;
                    }
                    break Err(if refused { "Autorisation annulée dans Discord.".to_string() } else { format!("Discord a refusé : {msg}") });
                }
                Ok(Some(v)) => match v["data"]["code"].as_str() {
                    Some(c) => break Ok(c.to_string()),
                    None => break Err("Réponse inattendue de Discord.".to_string()),
                },
            }
        };
        match code.and_then(|c| discord::exchange(&c)) {
            Ok(t) => {
                discord::save_tokens(&t);
                l.discord.lock().unwrap().tokens = Some(t);
            }
            Err(e) => discord_set(app, |d| {
                d.status = "signedout";
                d.error = Some(e);
            }),
        }
    }
}

const VOICE_EVENTS: [&str; 5] = ["VOICE_STATE_CREATE", "VOICE_STATE_UPDATE", "VOICE_STATE_DELETE", "SPEAKING_START", "SPEAKING_STOP"];

/// Starts downloading the pictures of the people in the channel that Lagon doesn't have yet. Each
/// one is a 64 px image (a few KB), fetched once, kept in memory only (never on disk), and sent
/// to the page once ("discord:avatar"). Past 150 pictures, the memory is emptied and the current
/// ones are fetched again.
fn discord_fill_avatars(app: &AppHandle, d: &mut DiscordState) {
    if d.avatars.len() > 150 {
        d.avatars.clear();
    }
    for m in d.members.iter() {
        let url = m["avatar_url"].as_str().unwrap_or("").to_string();
        if url.is_empty() || d.avatars.contains_key(&url) {
            continue;
        }
        d.avatars.insert(url.clone(), String::new()); // "" while downloading or if it failed
        let app = app.clone();
        thread::spawn(move || {
            let Some(data) = discord::fetch_avatar(&url) else { return };
            lagon(&app).discord.lock().unwrap().avatars.insert(url.clone(), data.clone());
            emit(&app, "discord:avatar", json!({ "url": url, "data": data }));
        });
    }
}

/// The page (re)loaded: give it the pictures already downloaded.
fn discord_send_avatars(app: &AppHandle) {
    let all: Vec<(String, String)> = {
        let l = lagon(app);
        let d = l.discord.lock().unwrap();
        d.avatars.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.clone(), v.clone())).collect()
    };
    for (url, data) in all {
        emit(app, "discord:avatar", json!({ "url": url, "data": data }));
    }
}

/// Replaces the member list. In the same channel, says who joined and who left (not yourself).
fn discord_members(app: &AppHandle, me: &str, mut list: Vec<Value>, same_channel: bool) {
    let mut moves: Vec<(&str, String)> = Vec::new();
    discord_set(app, |d| {
        for m in list.iter_mut() {
            if let Some(old) = d.members.iter().find(|o| o["id"] == m["id"]) {
                m["speaking"] = old["speaking"].clone();
            }
        }
        if same_channel {
            for m in &list {
                if m["id"] != json!(me) && !d.members.iter().any(|o| o["id"] == m["id"]) {
                    moves.push(("join", m["name"].as_str().unwrap_or("?").to_string()));
                }
            }
            for o in &d.members {
                if o["id"] != json!(me) && !list.iter().any(|m| m["id"] == o["id"]) {
                    moves.push(("leave", o["name"].as_str().unwrap_or("?").to_string()));
                }
            }
        }
        d.members = list;
        discord_fill_avatars(app, d);
    });
    if flag(&lock(&lagon(app)).settings, "discordVoicePopup") {
        for (kind, name) in moves.into_iter().take(3) {
            emit(app, "discord:voice", json!({ "kind": kind, "name": name }));
        }
    }
}

fn discord_session(app: &AppHandle, pipe: &mut discord::Pipe) {
    let Some(auth) = discord_sign_in(app, pipe) else { return };
    let user = &auth["user"];
    let me = user["id"].as_str().unwrap_or("").to_string();
    let name = user["global_name"].as_str().filter(|s| !s.is_empty()).or(user["username"].as_str()).map(String::from);
    let has = |scope: &str| auth["scopes"].as_array().is_some_and(|a| a.iter().any(|s| s == scope));
    let (dms, control) = (has("rpc.notifications.read"), has("rpc.voice.write"));
    discord_set(app, |d| {
        d.status = "connected";
        d.error = None;
        d.user = name;
        d.dms = dms;
        d.control = control;
        d.want_toggle = None;
    });

    pipe.subscribe("VOICE_SETTINGS_UPDATE", json!({}));
    pipe.subscribe("VOICE_CHANNEL_SELECT", json!({}));
    if dms {
        pipe.subscribe("NOTIFICATION_CREATE", json!({}));
    }
    let n_settings = pipe.command("GET_VOICE_SETTINGS", json!({}), None);
    let mut n_channel = pipe.command("GET_SELECTED_VOICE_CHANNEL", json!({}), None);
    let mut followed: Option<String> = None; // channel whose voice events we listen to
    let mut asked = Instant::now();

    loop {
        let out = lagon(app).discord.lock().unwrap().sign_out;
        if !discord_on(app) || out {
            return;
        }
        // mute / deafen asked by a click or a shortcut
        let toggle = {
            let l = lagon(app);
            let mut d = l.discord.lock().unwrap();
            d.want_toggle.take().map(|deafen| (deafen, d.mute, d.deaf))
        };
        if let Some((deafen, mute, deaf)) = toggle {
            let args = if deafen { json!({ "deaf": !deaf }) } else { json!({ "mute": !mute }) };
            pipe.command("SET_VOICE_SETTINGS", args, None);
            lagon(app).discord.lock().unwrap().announce = true;
        }
        // in a channel: look again every 5 s, in case Discord didn't send an event
        if followed.is_some() && asked.elapsed() > Duration::from_secs(5) {
            n_channel = pipe.command("GET_SELECTED_VOICE_CHANNEL", json!({}), None);
            asked = Instant::now();
        }
        let v = match pipe.poll() {
            Err(()) => return,
            Ok(None) => {
                thread::sleep(Duration::from_millis(60));
                continue;
            }
            Ok(Some((discord::OP_CLOSE, _))) => return,
            Ok(Some((_, v))) => v,
        };
        let evt = v["evt"].as_str().unwrap_or("");
        let data = &v["data"];
        let nonce = v["nonce"].as_str().unwrap_or("");

        if nonce == n_settings || evt == "VOICE_SETTINGS_UPDATE" {
            let (mute, deaf) = (data["mute"].as_bool() == Some(true), data["deaf"].as_bool() == Some(true));
            let mut announce = false;
            discord_set(app, |d| {
                announce = std::mem::take(&mut d.announce) && (d.mute != mute || d.deaf != deaf);
                d.mute = mute;
                d.deaf = deaf;
            });
            if announce {
                emit(app, "discord:voiceset", json!({ "mute": mute, "deaf": deaf }));
            }
        } else if nonce == n_channel && evt != "ERROR" {
            asked = Instant::now();
            let id = data["id"].as_str().map(String::from);
            let same = followed.is_some() && followed == id;
            if !same {
                if let Some(old) = &followed {
                    for e in VOICE_EVENTS {
                        pipe.unsubscribe(e, json!({ "channel_id": old }));
                    }
                }
                if let Some(new) = &id {
                    for e in VOICE_EVENTS {
                        pipe.subscribe(e, json!({ "channel_id": new }));
                    }
                }
                followed = id.clone();
            }
            let channel = id.as_ref().map(|_| data["name"].as_str().unwrap_or("Salon vocal").to_string());
            let members: Vec<Value> = data["voice_states"].as_array().map(|a| a.iter().filter_map(discord::member).collect()).unwrap_or_default();
            discord_set(app, |d| d.channel = channel);
            discord_members(app, &me, members, same);
        } else if evt == "VOICE_CHANNEL_SELECT" {
            n_channel = pipe.command("GET_SELECTED_VOICE_CHANNEL", json!({}), None);
            asked = Instant::now();
        } else if evt == "VOICE_STATE_CREATE" || evt == "VOICE_STATE_UPDATE" {
            if let Some(m) = discord::member(data) {
                let mut list = lagon(app).discord.lock().unwrap().members.clone();
                match list.iter_mut().find(|x| x["id"] == m["id"]) {
                    Some(x) => *x = m,
                    None => list.push(m),
                }
                discord_members(app, &me, list, true);
            }
        } else if evt == "VOICE_STATE_DELETE" {
            let id = data["user"]["id"].clone();
            let mut list = lagon(app).discord.lock().unwrap().members.clone();
            list.retain(|x| x["id"] != id);
            discord_members(app, &me, list, true);
        } else if evt == "SPEAKING_START" || evt == "SPEAKING_STOP" {
            let id = data["user_id"].clone();
            let on = evt == "SPEAKING_START";
            discord_set(app, |d| {
                if let Some(x) = d.members.iter_mut().find(|x| x["id"] == id) {
                    x["speaking"] = json!(on);
                }
            });
        } else if evt == "NOTIFICATION_CREATE" {
            // only who wrote: the message text is dropped here
            if let Some(from) = discord::dm_sender(data) {
                if flag(&lock(&lagon(app)).settings, "discordDmPopup") {
                    emit(app, "discord:dm", json!({ "from": from }));
                }
            }
        }
    }
}


// ---------------- OBS ----------------

struct ObsState {
    password: Option<String>,
    status: &'static str, // off | noobs | needpass | badpass | connected
    error: Option<String>,
    live: bool,
    live_ms: i64, // stream duration at the last check
    rec: bool,
    rec_ms: i64,
    kbps: Option<i64>,
    dropped: Option<f64>, // % of frames skipped since the stream started
    mic: Option<String>,  // OBS's first microphone input
    mic_muted: bool,
    scenes: Vec<String>,
    scene: Option<String>,
    // asked by the page, done by the loop
    want_scene: Option<String>,
    want_mic_toggle: bool,
    retry: bool, // the password changed: connect again now
}

fn obs_value(app: &AppHandle) -> Value {
    let l = lagon(app);
    let o = l.obs.lock().unwrap();
    json!({
        "status": o.status,
        "hasPassword": o.password.is_some(),
        "error": o.error,
        "live": o.live,
        "liveMs": o.live_ms,
        "rec": o.rec,
        "recMs": o.rec_ms,
        "kbps": o.kbps,
        "dropped": o.dropped,
        "mic": o.mic,
        "micMuted": o.mic_muted,
        "scenes": o.scenes,
        "scene": o.scene,
    })
}

fn obs_set(app: &AppHandle, f: impl FnOnce(&mut ObsState)) {
    let before = obs_value(app);
    {
        let l = lagon(app);
        let mut o = l.obs.lock().unwrap();
        f(&mut o);
    }
    let after = obs_value(app);
    if after != before {
        emit(app, "obs:state", after);
    }
}

fn obs_on(app: &AppHandle) -> bool {
    flag(&lock(&lagon(app)).settings, "widgetObs")
}

fn obs_alert(app: &AppHandle, kind: &str, text: &str) {
    if flag(&lock(&lagon(app)).settings, "obsAlerts") {
        emit(app, "obs:alert", json!({ "kind": kind, "text": text }));
    }
}

#[tauri::command]
async fn obs_state(app: AppHandle) -> Value {
    obs_value(&app)
}

/// The OBS WebSocket server's password, typed once in the settings (kept encrypted).
#[tauri::command]
async fn obs_set_password(app: AppHandle, password: String) -> Value {
    let p = password.trim().to_string();
    if p.is_empty() || p.len() > 200 || p.chars().any(|c| c.is_control()) {
        obs_set(&app, |o| o.error = Some("Mot de passe invalide.".into()));
    } else if obs::save_password(&p) {
        obs_set(&app, |o| {
            o.password = Some(p);
            o.error = None;
            o.retry = true;
        });
    } else {
        obs_set(&app, |o| o.error = Some("Impossible d'enregistrer le mot de passe.".into()));
    }
    obs_value(&app)
}

#[tauri::command]
async fn obs_clear_password(app: AppHandle) -> Value {
    obs::delete_password();
    obs_set(&app, |o| {
        o.password = None;
        o.retry = true;
    });
    obs_value(&app)
}

#[tauri::command]
async fn obs_scene(app: AppHandle, name: String) {
    obs_set(&app, |o| {
        if o.scenes.contains(&name) {
            o.want_scene = Some(name);
        }
    });
}

#[tauri::command]
async fn obs_toggle_mic(app: AppHandle) {
    obs_set(&app, |o| o.want_mic_toggle = true);
}

/// Connects to OBS on this PC (every 10 s while it isn't open), then follows the stream, the
/// recording, the microphone and the scenes until OBS closes.
fn obs_loop(app: AppHandle) {
    thread::spawn(move || loop {
        if !obs_on(&app) {
            obs_set(&app, |o| {
                o.status = "off";
                o.live = false;
                o.rec = false;
            });
            thread::sleep(Duration::from_secs(2));
            continue;
        }
        let password = {
            let l = lagon(&app);
            let mut o = l.obs.lock().unwrap();
            o.retry = false;
            o.password.clone()
        };
        match obs::Obs::connect(password.as_deref()) {
            Ok(mut c) => {
                obs_set(&app, |o| {
                    o.status = "connected";
                    o.error = None;
                });
                obs_session(&app, &mut c);
                obs_set(&app, |o| {
                    o.status = "noobs";
                    o.live = false;
                    o.rec = false;
                    o.kbps = None;
                    o.dropped = None;
                    o.scenes.clear();
                    o.scene = None;
                });
                thread::sleep(Duration::from_secs(3));
            }
            Err(e) => {
                let (status, why) = match e {
                    obs::Hello::NeedPassword => ("needpass", None),
                    obs::Hello::BadPassword => ("badpass", None),
                    obs::Hello::Failed(m) => ("noobs", (m != obs::NOT_OPEN).then_some(m)),
                };
                obs_set(&app, |o| {
                    o.status = status;
                    o.error = why;
                });
                // wait 10 s, or less if the password changes or the widget goes off
                for _ in 0..50 {
                    thread::sleep(Duration::from_millis(200));
                    let retry = lagon(&app).obs.lock().unwrap().retry;
                    if retry || !obs_on(&app) {
                        break;
                    }
                }
            }
        }
    });
}

fn obs_session(app: &AppHandle, c: &mut obs::Obs) {
    let mut r_stream = c.request("GetStreamStatus", json!({}));
    let mut r_record = c.request("GetRecordStatus", json!({}));
    let r_special = c.request("GetSpecialInputs", json!({}));
    let mut r_scenes = c.request("GetSceneList", json!({}));
    let mut r_mute = String::new();
    let mut asked = Instant::now();
    let mut prev: Option<(Instant, i64, i64, i64)> = None; // (when, bytes, skipped, total)
    let mut last_drop_alert: Option<Instant> = None;

    loop {
        let (retry, scene, toggle, mic, muted) = {
            let l = lagon(app);
            let mut o = l.obs.lock().unwrap();
            let t = (o.retry, o.want_scene.take(), o.want_mic_toggle, o.mic.clone(), o.mic_muted);
            o.want_mic_toggle = false;
            t
        };
        if retry || !obs_on(app) {
            return;
        }
        if let Some(name) = scene {
            c.request("SetCurrentProgramScene", json!({ "sceneName": name }));
        }
        if toggle {
            if let Some(m) = &mic {
                c.request("SetInputMute", json!({ "inputName": m, "inputMuted": !muted }));
            }
        }
        // live or recording: duration, bitrate and dropped frames every 2 s
        let (live, rec) = {
            let l = lagon(app);
            let o = l.obs.lock().unwrap();
            (o.live, o.rec)
        };
        if (live || rec) && asked.elapsed() > Duration::from_secs(2) {
            r_stream = c.request("GetStreamStatus", json!({}));
            r_record = c.request("GetRecordStatus", json!({}));
            asked = Instant::now();
        }

        let v = match c.poll() {
            Err(()) => return,
            Ok(None) => continue,
            Ok(Some(v)) => v,
        };
        let d = &v["d"];
        match v["op"].as_i64() {
            // answers to our requests
            Some(7) => {
                let id = d["requestId"].as_str().unwrap_or("");
                let r = &d["responseData"];
                if id == r_stream {
                    let active = r["outputActive"].as_bool() == Some(true);
                    let (bytes, skipped, total) = (
                        r["outputBytes"].as_i64().unwrap_or(0),
                        r["outputSkippedFrames"].as_i64().unwrap_or(0),
                        r["outputTotalFrames"].as_i64().unwrap_or(0),
                    );
                    let now = Instant::now();
                    let mut kbps = None;
                    if let (true, Some((t, b, s, tot))) = (active, prev) {
                        let secs = now.duration_since(t).as_secs_f64();
                        if secs > 0.5 && bytes >= b {
                            kbps = Some(((bytes - b) as f64 * 8.0 / 1000.0 / secs) as i64);
                        }
                        // more than 5 % of frames dropped in the last seconds: warn (once a minute)
                        let (ds, dt) = (skipped - s, total - tot);
                        if dt > 0 && ds * 20 > dt && last_drop_alert.is_none_or(|a| a.elapsed() > Duration::from_secs(60)) {
                            last_drop_alert = Some(now);
                            obs_alert(app, "drops", "Images perdues sur le live : vérifie ta connexion");
                        }
                    }
                    prev = active.then_some((now, bytes, skipped, total));
                    let dropped = (active && total > 0).then(|| (skipped as f64 * 1000.0 / total as f64).round() / 10.0);
                    let ms = r["outputDuration"].as_i64().unwrap_or(0);
                    obs_set(app, |o| {
                        o.live = active;
                        o.live_ms = ms;
                        o.dropped = dropped;
                        if kbps.is_some() || !active {
                            o.kbps = kbps;
                        }
                    });
                } else if id == r_record {
                    let active = r["outputActive"].as_bool() == Some(true);
                    let ms = r["outputDuration"].as_i64().unwrap_or(0);
                    obs_set(app, |o| {
                        o.rec = active;
                        o.rec_ms = ms;
                    });
                } else if id == r_special {
                    let mic = ["mic1", "mic2", "mic3", "mic4"].iter().find_map(|k| r[*k].as_str().filter(|s| !s.is_empty())).map(String::from);
                    if let Some(m) = &mic {
                        r_mute = c.request("GetInputMute", json!({ "inputName": m }));
                    }
                    obs_set(app, |o| o.mic = mic);
                } else if id == r_mute {
                    let m = r["inputMuted"].as_bool() == Some(true);
                    obs_set(app, |o| o.mic_muted = m);
                } else if id == r_scenes {
                    // OBS lists them bottom-up: show them in the order of its Scenes panel
                    let mut list: Vec<(i64, String)> = r["scenes"]
                        .as_array()
                        .map(|a| a.iter().filter_map(|s| Some((s["sceneIndex"].as_i64().unwrap_or(0), s["sceneName"].as_str()?.to_string()))).collect())
                        .unwrap_or_default();
                    list.sort_by(|a, b| b.0.cmp(&a.0));
                    let current = r["currentProgramSceneName"].as_str().map(String::from);
                    obs_set(app, |o| {
                        o.scenes = list.into_iter().map(|(_, n)| n).take(12).collect();
                        o.scene = current;
                    });
                }
            }
            // events
            Some(5) => {
                let data = &d["eventData"];
                match d["eventType"].as_str().unwrap_or("") {
                    "StreamStateChanged" => {
                        let state = data["outputState"].as_str().unwrap_or("");
                        if state == "OBS_WEBSOCKET_OUTPUT_STARTED" {
                            obs_alert(app, "live", "Live lancé dans OBS");
                        } else if state == "OBS_WEBSOCKET_OUTPUT_STOPPED" {
                            obs_alert(app, "end", "Live terminé");
                            prev = None;
                        }
                        r_stream = c.request("GetStreamStatus", json!({}));
                    }
                    "RecordStateChanged" => {
                        r_record = c.request("GetRecordStatus", json!({}));
                    }
                    "InputMuteStateChanged" => {
                        let name = data["inputName"].as_str().map(String::from);
                        let m = data["inputMuted"].as_bool() == Some(true);
                        obs_set(app, |o| {
                            if o.mic == name {
                                o.mic_muted = m;
                            }
                        });
                    }
                    "CurrentProgramSceneChanged" => {
                        let name = data["sceneName"].as_str().map(String::from);
                        obs_set(app, |o| o.scene = name);
                    }
                    "SceneListChanged" | "SceneNameChanged" | "SceneCreated" | "SceneRemoved" => {
                        r_scenes = c.request("GetSceneList", json!({}));
                    }
                    "ExitStarted" => return,
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

// ---------------- updates ----------------
// Lagon looks for a newer version on GitHub (latest.json of the latest release) 30 s after
// starting, then every 6 hours. Installing is the user's click: the installer is downloaded,
// its signature checked against the public key built into Lagon, then it runs and Lagon restarts.

struct UpdateState {
    status: &'static str, // idle | checking | uptodate | available | downloading | error
    available: Option<String>,
    error: Option<String>,
    told: Option<String>, // the version the pop-up already announced
}

fn update_value(app: &AppHandle) -> Value {
    let l = lagon(app);
    let u = l.update.lock().unwrap();
    json!({
        "current": app.package_info().version.to_string(),
        "status": u.status,
        "available": u.available,
        "error": u.error,
    })
}

fn update_set(app: &AppHandle, f: impl FnOnce(&mut UpdateState)) {
    {
        let l = lagon(app);
        let mut u = l.update.lock().unwrap();
        f(&mut u);
    }
    emit(app, "update:state", update_value(app));
}

async fn update_check_now(app: &AppHandle) {
    use tauri_plugin_updater::UpdaterExt;
    update_set(app, |u| u.status = "checking");
    let result = match app.updater() {
        Ok(up) => up.check().await.map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    };
    match result {
        Ok(Some(update)) => {
            let v = update.version.clone();
            let first = lagon(app).update.lock().unwrap().told.as_deref() != Some(v.as_str());
            update_set(app, |u| {
                u.status = "available";
                u.available = Some(v.clone());
                u.error = None;
                u.told = Some(v.clone());
            });
            if first {
                emit(app, "update:available", json!({ "version": v }));
            }
        }
        Ok(None) => update_set(app, |u| {
            u.status = "uptodate";
            u.available = None;
            u.error = None;
        }),
        Err(e) => update_set(app, |u| {
            u.status = "error";
            u.error = Some(e);
        }),
    }
}

#[tauri::command]
async fn update_state(app: AppHandle) -> Value {
    update_value(&app)
}

#[tauri::command]
async fn update_check(app: AppHandle) -> Value {
    update_check_now(&app).await;
    update_value(&app)
}

/// Downloads the new version, checks its signature, then installs it (Lagon closes and restarts).
#[tauri::command]
async fn update_install(app: AppHandle) -> Value {
    use tauri_plugin_updater::UpdaterExt;
    update_set(&app, |u| {
        u.status = "downloading";
        u.error = None;
    });
    let update = match app.updater() {
        Ok(up) => up.check().await.map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    };
    let result = match update {
        Ok(Some(update)) => {
            let a = app.clone();
            // the helper is stopped first so the installer can replace it
            update.download_and_install(|_, _| {}, move || lagon(&a).helper.stop()).await.map_err(|e| e.to_string())
        }
        Ok(None) => Err("Lagon est déjà à jour.".into()),
        Err(e) => Err(e),
    };
    if let Err(e) = result {
        apply_widgets(&app); // restarts the helper if it was stopped
        update_set(&app, |u| {
            u.status = "error";
            u.error = Some(e);
        });
    }
    update_value(&app)
}

fn update_loop(app: AppHandle) {
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(30));
        loop {
            tauri::async_runtime::block_on(update_check_now(&app));
            thread::sleep(Duration::from_secs(6 * 3600));
        }
    });
}

// ---------------- Twitch ----------------

struct TwitchState {
    tokens: Option<twitch::Tokens>,
    pending: Option<(String, String)>, // (code to type, address) while signing in
    flow: u64,                         // bumps on each sign-in attempt / sign-out
    error: Option<String>,
    stats: Option<Value>,
    next_fetch: Instant,
    full_at: Instant, // last full fetch (all the numbers)
    validated: Option<Instant>,
}

/// Offline, a quick "live?" check each minute (one request), the full numbers every 5 minutes or
/// as soon as the stream starts. Ok(Null): still offline, nothing new.
fn twitch_fetch(cid: &str, tok: &twitch::Tokens, light: bool) -> Result<Value, twitch::ApiError> {
    if light && !twitch::is_live(cid, tok)? {
        return Ok(Value::Null);
    }
    twitch::stats(cid, tok)
}

/// Lagon's own Twitch app (a public id, not a secret): everyone signs in through it.
fn twitch_client_id(_app: &AppHandle) -> String {
    twitch::BUILTIN_CLIENT_ID.to_string()
}

fn twitch_status_value(app: &AppHandle) -> Value {
    let client = !twitch_client_id(app).is_empty();
    let l = lagon(app);
    let t = l.twitch.lock().unwrap();
    json!({
        "clientId": client,
        "connected": t.tokens.is_some(),
        "login": t.tokens.as_ref().map(|x| x.login.clone()),
        "pending": t.pending.as_ref().map(|(code, uri)| json!({ "code": code, "uri": uri })),
        "error": t.error,
    })
}

fn twitch_emit_status(app: &AppHandle) {
    emit(app, "twitch:status", twitch_status_value(app));
}

#[tauri::command]
async fn twitch_status(app: AppHandle) -> Value {
    twitch_status_value(&app)
}

/// Starts the sign-in: shows a code, opens twitch.tv/activate, then waits for the user.
#[tauri::command]
async fn twitch_connect(app: AppHandle) -> Value {
    let cid = twitch_client_id(&app);
    let l = lagon(&app);
    if cid.is_empty() {
        l.twitch.lock().unwrap().error = Some("Ajoute d’abord le Client ID de ton appli Twitch.".into());
        twitch_emit_status(&app);
        return twitch_status_value(&app);
    }
    match twitch::start_device(&cid) {
        Ok(dev) => {
            let flow = {
                let mut t = l.twitch.lock().unwrap();
                t.flow += 1;
                t.error = None;
                t.pending = Some((dev.user_code.clone(), dev.uri.clone()));
                t.flow
            };
            twitch::open_in_browser(&dev.uri);
            let app2 = app.clone();
            thread::spawn(move || twitch_wait_for_code(app2, cid, dev, flow));
        }
        Err(e) => l.twitch.lock().unwrap().error = Some(e.to_string()),
    }
    twitch_emit_status(&app);
    twitch_status_value(&app)
}

fn twitch_wait_for_code(app: AppHandle, cid: String, dev: twitch::Device, flow: u64) {
    let started = Instant::now();
    loop {
        thread::sleep(Duration::from_secs(dev.interval));
        let l = lagon(&app);
        if l.twitch.lock().unwrap().flow != flow {
            return; // cancelled or replaced
        }
        if started.elapsed().as_secs() > dev.expires_in {
            let mut t = l.twitch.lock().unwrap();
            t.pending = None;
            t.error = Some("Code expiré : relance la connexion.".into());
            drop(t);
            twitch_emit_status(&app);
            return;
        }
        match twitch::poll_device(&cid, &dev.device_code) {
            Ok(None) => continue,
            Ok(Some((access, refresh))) => {
                let result = twitch::validate(&access).map(|(user_id, login)| twitch::Tokens { access, refresh, user_id, login });
                let mut t = l.twitch.lock().unwrap();
                t.pending = None;
                match result {
                    Ok(tokens) => {
                        twitch::save_tokens(&tokens);
                        t.tokens = Some(tokens);
                        t.error = None;
                        t.validated = Some(Instant::now());
                        t.next_fetch = Instant::now();
                    }
                    Err(e) => t.error = Some(e.to_string()),
                }
                drop(t);
                twitch_emit_status(&app);
                return;
            }
            Err(e) => {
                let mut t = l.twitch.lock().unwrap();
                t.pending = None;
                t.error = Some(format!("Connexion refusée ou impossible ({e})."));
                drop(t);
                twitch_emit_status(&app);
                return;
            }
        }
    }
}

#[tauri::command]
async fn twitch_disconnect(app: AppHandle) -> Value {
    let cid = twitch_client_id(&app);
    let old = {
        let l = lagon(&app);
        let mut t = l.twitch.lock().unwrap();
        t.flow += 1;
        t.pending = None;
        t.error = None;
        t.stats = None;
        t.tokens.take()
    };
    twitch::delete_tokens();
    if let Some(tok) = old {
        thread::spawn(move || twitch::revoke(&cid, &tok.access));
    }
    twitch_emit_status(&app);
    emit(&app, "twitch:stats", Value::Null);
    twitch_status_value(&app)
}

/// Every 5 s: fetch the numbers when due (every minute; offline, see twitch_fetch), check the
/// token every hour (Twitch asks for it), refresh it when it expires. Nothing while Lagon is hidden
/// for a fullscreen app or the widget is off.
fn twitch_loop(app: AppHandle) {
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(5));
        let l = lagon(&app);
        let (enabled, paused) = {
            let s = lock(&l);
            (flag(&s.settings, "widgetTwitch"), s.paused)
        };
        let cid = twitch_client_id(&app);
        if !enabled || cid.is_empty() || paused {
            continue;
        }
        let (tokens, due, check, light) = {
            let t = l.twitch.lock().unwrap();
            let check = t.validated.is_none_or(|v| v.elapsed() > Duration::from_secs(3600));
            let offline = t.stats.as_ref().is_some_and(|s| s["live"].as_bool() == Some(false));
            let light = offline && t.full_at.elapsed() < Duration::from_secs(295);
            (t.tokens.clone(), Instant::now() >= t.next_fetch, check, light)
        };
        let Some(mut tok) = tokens else { continue };
        if !due && !check {
            continue;
        }

        let mut result = if check { twitch::validate(&tok.access).map(|_| Value::Null) } else { Ok(Value::Null) };
        if result.is_ok() && due {
            result = twitch_fetch(&cid, &tok, light);
        }
        if let Err(twitch::ApiError::Unauthorized) = result {
            match twitch::refresh(&cid, &tok.refresh) {
                Ok((access, refresh)) => {
                    tok.access = access;
                    tok.refresh = refresh;
                    twitch::save_tokens(&tok);
                    result = if due { twitch_fetch(&cid, &tok, light) } else { Ok(Value::Null) };
                }
                Err(_) => {
                    twitch::delete_tokens();
                    let mut t = l.twitch.lock().unwrap();
                    t.tokens = None;
                    t.stats = None;
                    t.error = Some("Session Twitch expirée : reconnecte-toi.".into());
                    drop(t);
                    twitch_emit_status(&app);
                    continue;
                }
            }
        }

        let mut t = l.twitch.lock().unwrap();
        t.tokens = Some(tok);
        if check {
            t.validated = Some(Instant::now());
        }
        match result {
            Ok(v) if due && v.is_null() => {
                t.next_fetch = Instant::now() + Duration::from_secs(60); // still offline
                t.error = None;
            }
            Ok(v) if due => {
                t.next_fetch = Instant::now() + Duration::from_secs(60);
                t.full_at = Instant::now();
                t.stats = Some(v.clone());
                t.error = None;
                drop(t);
                emit(&app, "twitch:stats", v);
            }
            Ok(_) => {}
            Err(e) => {
                t.next_fetch = Instant::now() + Duration::from_secs(60);
                t.error = Some(e.to_string());
                drop(t);
                twitch_emit_status(&app);
            }
        }
    });
}

// ---------------- Valorant ----------------

struct ValoState {
    key: Option<String>,
    error: Option<String>,
    stats: Option<Value>,
    raw: Option<Value>,              // last MMR answer, to redo the day's count after midnight
    games: Vec<valorant::Game>,      // recent ranked games (from the history)
    last_match: Option<String>,      // latest game in the last MMR answer
    details: Option<Value>,          // that game in detail (map, agent, K/D/A…), with the agent's picture
    agent_icons: HashMap<String, String>, // agent id -> picture (data: URL), fetched once
    next_fetch: Instant,
    updated: Option<chrono::DateTime<chrono::Local>>,
}

fn valo_value(app: &AppHandle) -> Value {
    let riot_id = text(&lock(&lagon(app)).settings, "valoRiotId").to_string();
    let l = lagon(app);
    let v = l.valo.lock().unwrap();
    json!({
        "hasKey": v.key.is_some(),
        "riotId": riot_id,
        "error": v.error,
        "stats": v.stats,
        "lastMatch": v.details,
        "updated": v.updated.map(|d| d.format("%H:%M").to_string()),
    })
}

fn valo_emit(app: &AppHandle) {
    emit(app, "valorant:state", valo_value(app));
}

#[tauri::command]
async fn valorant_state(app: AppHandle) -> Value {
    valo_value(&app)
}

/// The key is typed by the user in the settings; it is never sent back to the page.
#[tauri::command]
async fn valorant_set_key(app: AppHandle, key: String) -> Value {
    let key = key.trim().to_string();
    {
        let l = lagon(&app);
        let mut v = l.valo.lock().unwrap();
        if !valorant::key_looks_valid(&key) {
            v.error = Some("Cette clé n’a pas le bon format (elle commence en général par HDEV-).".into());
        } else if !valorant::save_key(&key) {
            v.error = Some("Impossible d’enregistrer la clé.".into());
        } else {
            v.key = Some(key);
            v.error = None;
            v.next_fetch = Instant::now();
        }
    }
    valo_emit(&app);
    valo_value(&app)
}

#[tauri::command]
async fn valorant_clear_key(app: AppHandle) -> Value {
    valorant::delete_key();
    {
        let l = lagon(&app);
        let mut v = l.valo.lock().unwrap();
        v.key = None;
        v.stats = None;
        v.raw = None;
        v.error = None;
    }
    valo_emit(&app);
    valo_value(&app)
}

/// Gages tab: the player's last Valorant game (any mode) for the automatic conditions.
/// {ok: true, match} or {ok: false, error: "noid" | "nokey" | "badkey" | "notfound" | "limited" | "net"}
#[tauri::command]
async fn gages_match(app: AppHandle) -> Value {
    let (riot_id, region, platform, key) = {
        let l = lagon(&app);
        let s = lock(&l);
        let ids = (text(&s.settings, "valoRiotId").to_string(), text(&s.settings, "valoRegion").to_string(), text(&s.settings, "valoPlatform").to_string());
        drop(s);
        let key = l.valo.lock().unwrap().key.clone();
        (ids.0, ids.1, ids.2, key)
    };
    let Some(key) = key else { return json!({ "ok": false, "error": "nokey" }) };
    if valorant::split_riot_id(&riot_id).is_none() {
        return json!({ "ok": false, "error": "noid" });
    }
    let r = tauri::async_runtime::spawn_blocking(move || {
        let (name, tag) = valorant::split_riot_id(&riot_id).unwrap();
        let player = valorant::Player { region: &region, platform: &platform, name, tag };
        valorant::gages_match(&key, &player)
    })
    .await;
    match r {
        Ok(Ok(m)) => json!({ "ok": true, "match": m }),
        Ok(Err(valorant::ApiError::BadKey)) => json!({ "ok": false, "error": "badkey" }),
        Ok(Err(valorant::ApiError::NotFound)) => json!({ "ok": false, "error": "notfound" }),
        Ok(Err(valorant::ApiError::Limited(_))) => json!({ "ok": false, "error": "limited" }),
        _ => json!({ "ok": false, "error": "net" }),
    }
}

#[tauri::command]
async fn valorant_open_dashboard() {
    valorant::open_dashboard();
}

/// Every 5 s: refresh when due (every 3 minutes; the history only when a new game appeared).
/// Nothing while the widget is off, no key or Riot ID is set, or Lagon is hidden for a fullscreen
/// app (Valorant itself, most of the time: the numbers are fetched again when it comes back).
fn valorant_loop(app: AppHandle) {
    thread::spawn(move || {
        let mut day = chrono::Local::now().date_naive();
        loop {
            thread::sleep(Duration::from_secs(5));
            let l = lagon(&app);
            let (enabled, paused, riot_id, region, platform) = {
                let s = lock(&l);
                (
                    flag(&s.settings, "widgetValorant"),
                    s.paused,
                    text(&s.settings, "valoRiotId").to_string(),
                    text(&s.settings, "valoRegion").to_string(),
                    text(&s.settings, "valoPlatform").to_string(),
                )
            };
            // after midnight the day's count starts again, without asking the API
            let today = chrono::Local::now().date_naive();
            if today != day {
                day = today;
                let mut v = l.valo.lock().unwrap();
                if let Some(raw) = v.raw.clone() {
                    v.stats = Some(valorant::summary(&raw, &v.games));
                    drop(v);
                    valo_emit(&app);
                }
            }
            let Some((name, tag)) = valorant::split_riot_id(&riot_id) else { continue };
            let (key, due, last_match) = {
                let v = l.valo.lock().unwrap();
                (v.key.clone(), Instant::now() >= v.next_fetch, v.last_match.clone())
            };
            let Some(key) = key else { continue };
            if !enabled || paused || !due {
                continue;
            }
            let player = valorant::Player { region: &region, platform: &platform, name, tag };
            let result = valorant::mmr(&key, &player).and_then(|m| {
                let latest = valorant::latest_match(&m);
                let games = if latest.is_none() || latest != last_match { Some(valorant::history(&key, &player)?) } else { None };
                Ok((m, latest, games))
            });
            let mut v = l.valo.lock().unwrap();
            match result {
                Ok((m, latest, games)) => {
                    if let Some(g) = games {
                        v.games = g;
                    }
                    v.last_match = latest;
                    v.stats = Some(valorant::summary(&m, &v.games));
                    v.raw = Some(m);
                    v.error = None;
                    v.updated = Some(chrono::Local::now());
                    v.next_fetch = Instant::now() + Duration::from_secs(180);
                }
                Err(e) => {
                    let wait = match e {
                        valorant::ApiError::Limited(s) => s,
                        valorant::ApiError::BadKey | valorant::ApiError::NotFound => 1800, // until the settings change
                        _ => 120,
                    };
                    v.next_fetch = Instant::now() + Duration::from_secs(wait);
                    v.error = Some(e.to_string());
                }
            }
            // the latest game in detail: one more request, only for a game not seen yet (Riot may
            // publish it a little after the rank changes: then it is asked again next time)
            let want = v.last_match.clone().filter(|id| v.details.as_ref().and_then(|d| d["matchId"].as_str()) != Some(id.as_str()));
            drop(v);
            if let (Some(id), true) = (want, v_ok(&l)) {
                if let Ok(mut d) = valorant::match_details(&key, &region, &id, name, tag) {
                    let agent = d["agentId"].as_str().unwrap_or("").to_string();
                    let cached = l.valo.lock().unwrap().agent_icons.get(&agent).cloned();
                    let icon = cached.or_else(|| {
                        let got = valorant::agent_icon(&agent)?;
                        l.valo.lock().unwrap().agent_icons.insert(agent.clone(), got.clone());
                        Some(got)
                    });
                    d["agentIcon"] = json!(icon);
                    l.valo.lock().unwrap().details = Some(d);
                }
            }
            valo_emit(&app);
        }
    });
}

/// The last MMR request worked (no point asking for the game's details otherwise).
fn v_ok(l: &Lagon) -> bool {
    l.valo.lock().unwrap().error.is_none()
}

// ---------------- setup ----------------

fn create_window(app: &AppHandle, gpu_on: bool) -> tauri::Result<()> {
    // GPU off by default: ~85 MB less RAM and the graphics card stays idle, just as smooth
    let mut args = String::from("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection");
    if !gpu_on {
        args.push_str(" --disable-gpu");
    }
    // Window state goes through Tauri only: it re-applies its own idea of the window's styles on
    // every change, so a style set behind its back (shown, no-activate) would be undone.
    let w = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Lagon")
        .inner_size(WIN_W, WIN_H)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .focused(false) // shown without taking the focus
        .focusable(false) // and never takes it (games keep it), see set_keyboard
        .visible(false)
        .additional_browser_args(&args)
        .initialization_script(BRIDGE)
        .build()?;
    place_window(app);
    // clicks pass through until the cursor is over the island
    w.set_ignore_cursor_events(true)?;
    w.show()?;
    lock(&lagon(app)).island.visible = true;
    Ok(())
}

fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let login = CheckMenuItem::with_id(app, "login", "Lancer au démarrage de Windows", true, login_enabled(), None::<&str>)?;
    let focus_on = flag(&lock(&lagon(app)).settings, "focusMode");
    let focus = CheckMenuItem::with_id(app, "focus", "Mode focus", true, focus_on, None::<&str>)?;
    let reload = MenuItem::with_id(app, "reload", "Recharger", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&focus, &login, &reload, &sep, &quit])?;
    *lagon(app).login_item.lock().unwrap() = Some(login);
    *lagon(app).focus_item.lock().unwrap() = Some(focus);

    let mut tray = TrayIconBuilder::with_id("lagon")
        .tooltip("Lagon")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "login" => {
                let on = lagon(app).login_item.lock().unwrap().as_ref().and_then(|i| i.is_checked().ok()).unwrap_or(false);
                set_login(on);
                emit(app, "settings:changed", public_settings(app));
            }
            "focus" => {
                let on = lagon(app).focus_item.lock().unwrap().as_ref().and_then(|i| i.is_checked().ok()).unwrap_or(false);
                change_setting(app, "focusMode".into(), json!(on));
            }
            "reload" => reload_page(app),
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

fn start_usage_timers(app: AppHandle) {
    thread::spawn(move || {
        let mut ticks = 0u32;
        loop {
            thread::sleep(Duration::from_secs(10));
            ticks += 1;
            let l = lagon(&app);
            let mut s = lock(&l);
            s.usage.credit();
            if ticks % 6 == 0 {
                s.usage.save();
            }
        }
    });
}

fn main() {
    let settings = settings::load();
    let gpu_on = flag(&settings, "gpuAcceleration");
    let state = State {
        settings,
        last_state: None,
        last_track_key: None,
        last_audio: None,
        icons: HashMap::new(),
        usage: usage::Usage::new(settings::data_dir().join("usage.json")),
        island: Island {
            compact: (290.0, 36.0),
            open_size: (540.0, 228.0),
            open: false,
            hovered: false,
            outside_since: None,
            visible: false,
            keyboard: false,
            face_active: false,
            look: (0.0, 0.0),
            look_at: Instant::now(),
            look_px: (-1.0, -1.0),
            win_pos: (0.0, 0.0),
            scale: 1.0,
            zoom: 1.0,
            page_zoom: 1.0,
        },
        fullscreen: false,
        paused: false,
        quitting: false,
        note_mode: false,
        note_prev: 0,
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|_app, _args, _cwd| {}))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Lagon {
            state: Mutex::new(state),
            twitch: Mutex::new(TwitchState {
                tokens: twitch::load_tokens(),
                pending: None,
                flow: 0,
                error: None,
                stats: None,
                next_fetch: Instant::now(),
                full_at: Instant::now(),
                validated: None,
            }),
            valo: Mutex::new(ValoState {
                key: valorant::load_key(),
                error: None,
                stats: None,
                raw: None,
                games: Vec::new(),
                last_match: None,
                details: None,
                agent_icons: HashMap::new(),
                next_fetch: Instant::now(),
                updated: None,
            }),
            discord: Mutex::new(DiscordState {
                tokens: discord::load_tokens(),
                status: "off",
                error: None,
                user: None,
                channel: None,
                members: Vec::new(),
                mute: false,
                deaf: false,
                dms: false,
                want_auth: false,
                sign_out: false,
                control: false,
                want_toggle: None,
                announce: false,
                avatars: HashMap::new(),
            }),
            obs: Mutex::new(ObsState {
                password: obs::load_password(),
                status: "off",
                error: None,
                live: false,
                live_ms: 0,
                rec: false,
                rec_ms: 0,
                kbps: None,
                dropped: None,
                mic: None,
                mic_muted: false,
                scenes: Vec::new(),
                scene: None,
                want_scene: None,
                want_mic_toggle: false,
                retry: false,
            }),
            update: Mutex::new(UpdateState { status: "idle", available: None, error: None, told: None }),
            helper: helper::Helper::default(), gpu_on, login_item: Mutex::new(None),
            focus_item: Mutex::new(None), hotkey_thread: Mutex::new(0) })
        .invoke_handler(tauri::generate_handler![
            media_command,
            sys_command,
            set_sizes,
            set_open,
            keyboard,
            face_active,
            get_settings,
            set_setting,
            get_usage,
            relaunch,
            page_ready,
            get_displays,
            windows_theme,
            twitch_status,
            twitch_connect,
            twitch_disconnect,
            valorant_state,
            valorant_set_key,
            valorant_clear_key,
            valorant_open_dashboard,
            gages_match,
            discord_state,
            discord_connect,
            discord_disconnect,
            discord_toggle_cmd,
            hotkeys_state,
            hotkeys_pause,
            discord_reauthorize,
            obs_state,
            obs_set_password,
            obs_clear_password,
            obs_scene,
            obs_toggle_mic,
            update_state,
            update_check,
            update_install,
            notes_get,
            notes_save,
            note_quick_end,
            clip_keys,
            clip_test,
            clip_last,
            clip_open,
            res_state,
            res_toggle
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            create_window(&handle, gpu_on)?;
            create_tray(&handle)?;
            apply_widgets(&handle); // starts the helper if any widget is ticked
            watch_hover(handle.clone());
            {
                let h = handle.clone();
                let tid = win32::hotkey_thread(move |id| on_hotkey(&h, id));
                *lagon(&handle).hotkey_thread.lock().unwrap() = tid;
                apply_hotkey(&handle);
            }
            twitch_loop(handle.clone());
            valorant_loop(handle.clone());
            discord_loop(handle.clone());
            obs_loop(handle.clone());
            update_loop(handle.clone());
            start_usage_timers(handle);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while starting Lagon")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                let l = lagon(app);
                {
                    let mut s = lock(&l);
                    s.quitting = true;
                    s.usage.credit();
                    s.usage.save();
                }
                l.helper.stop();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::{res_pick, res_sizes};

    // a 1920×1080 screen
    const MODES: [(u32, u32, u32); 7] =
        [(1920, 1080, 240), (1920, 1080, 60), (1280, 960, 240), (1440, 1080, 240), (1024, 768, 60), (1280, 720, 240), (1680, 1050, 144)];

    #[test]
    fn sizes_skip_the_normal_one() {
        let s = res_sizes(&MODES);
        assert!(!s.contains(&(1920, 1080)));
        assert_eq!(s.len(), 5);
        assert_eq!(s[0], (1680, 1050));
    }

    #[test]
    fn pick_keeps_the_choice_or_the_closest_same_shape() {
        assert_eq!(res_pick(&MODES, (1280, 960)), Some((1280, 960)));
        assert_eq!(res_pick(&MODES, (1152, 864)), Some((1024, 768))); // 4:3, closest size
        assert_eq!(res_pick(&MODES, (1280, 1024)), Some((1280, 960))); // 5:4 missing: closest shape
        assert_eq!(res_pick(&[(1920, 1080, 60)], (1280, 960)), None);
    }
}
