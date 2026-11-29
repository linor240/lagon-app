//! The two Win32 calls Lagon needs that Tauri doesn't expose. Window styles (shown, focusable,
//! click-through) are always changed through Tauri, which re-applies its own state.

#[repr(C)]
#[derive(Default)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct CursorInfo {
    size: u32,
    flags: u32,
    cursor: isize,
    pos: Point,
}

#[link(name = "user32")]
extern "system" {
    fn GetCursorPos(p: *mut Point) -> i32;
    fn GetCursorInfo(ci: *mut CursorInfo) -> i32;
    fn SetForegroundWindow(hwnd: isize) -> i32;
    fn GetForegroundWindow() -> isize;
    fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize);
    fn MapVirtualKeyW(code: u32, map_type: u32) -> u32;
}

/// Cursor position in physical screen pixels.
pub fn cursor() -> Option<(f64, f64)> {
    let mut p = Point::default();
    (unsafe { GetCursorPos(&mut p) } != 0).then(|| (p.x as f64, p.y as f64))
}

/// False while an app hides the pointer, as games do while you aim (Valorant, CS…).
pub fn cursor_shown() -> bool {
    let mut ci = CursorInfo { size: std::mem::size_of::<CursorInfo>() as u32, flags: 0, cursor: 0, pos: Point::default() };
    if unsafe { GetCursorInfo(&mut ci) } == 0 {
        return true; // unknown: behave as before
    }
    ci.flags & 1 != 0 && ci.cursor != 0 // CURSOR_SHOWING, and a pointer shape is set
}

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);
const FOLDERID_ROAMING_APP_DATA: Guid = Guid(0x3EB685DB, 0x65F9, 0x4CF6, [0xA0, 0x3A, 0xE3, 0xEF, 0x65, 0x72, 0x9F, 0x3D]);

#[link(name = "shell32")]
extern "system" {
    fn SHGetKnownFolderPath(id: *const Guid, flags: u32, token: isize, path: *mut *mut u16) -> i32;
}

#[link(name = "ole32")]
extern "system" {
    fn CoTaskMemFree(p: *mut core::ffi::c_void);
}

/// %APPDATA% asked to Windows itself: right even when Lagon was started without the usual
/// environment variables (as can happen at logon).
pub fn roaming_app_data() -> Option<std::path::PathBuf> {
    let mut p: *mut u16 = core::ptr::null_mut();
    let hr = unsafe { SHGetKnownFolderPath(&FOLDERID_ROAMING_APP_DATA, 0, 0, &mut p) };
    let out = if hr == 0 && !p.is_null() {
        let len = (0..).take_while(|&i| unsafe { *p.add(i) } != 0).count();
        let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, len) });
        (!s.is_empty()).then(|| std::path::PathBuf::from(s))
    } else {
        None
    };
    if !p.is_null() {
        unsafe { CoTaskMemFree(p as *mut core::ffi::c_void) };
    }
    out
}

// ---- global shortcut (focus mode): RegisterHotKey on a thread of its own ----

#[repr(C)]
struct Msg {
    hwnd: isize,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: Point,
    private: u32,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterHotKey(hwnd: isize, id: i32, mods: u32, vk: u32) -> i32;
    fn UnregisterHotKey(hwnd: isize, id: i32) -> i32;
    fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
    fn PeekMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32, remove: u32) -> i32;
    fn PostThreadMessageW(thread: u32, msg: u32, w: usize, l: isize) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThreadId() -> u32;
}

const WM_HOTKEY: u32 = 0x0312;

/// What happened to each shortcut: 0 none, 1 registered, 2 refused (another app already uses it).
static HOTKEY_STATE: std::sync::Mutex<[u8; 16]> = std::sync::Mutex::new([0; 16]);

pub fn hotkey_state(id: u32) -> u8 {
    HOTKEY_STATE.lock().map(|s| s[id as usize & 15]).unwrap_or(0)
}
const WM_APP_SET: u32 = 0x8000;
const MOD_NOREPEAT: u32 = 0x4000;

fn empty_msg() -> Msg {
    Msg { hwnd: 0, message: 0, wparam: 0, lparam: 0, time: 0, pt: Point::default(), private: 0 }
}

/// Starts the thread that owns the shortcuts; returns its id for set_hotkey. on_press(id) runs on it.
pub fn hotkey_thread(on_press: impl Fn(i32) + Send + 'static) -> u32 {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut m = empty_msg();
        unsafe { PeekMessageW(&mut m, 0, 0, 0, 0) }; // creates this thread's message queue
        let _ = tx.send(unsafe { GetCurrentThreadId() });
        while unsafe { GetMessageW(&mut m, 0, 0, 0) } > 0 {
            match m.message {
                WM_HOTKEY => on_press(m.wparam as i32),
                // WM_APP_SET + id: (re)register shortcut `id`; wparam = modifiers, lparam = key
                msg if (WM_APP_SET..WM_APP_SET + 16).contains(&msg) => unsafe {
                    let id = (msg - WM_APP_SET) as i32;
                    UnregisterHotKey(0, id);
                    let state = if m.wparam == 0 {
                        0
                    } else if RegisterHotKey(0, id, m.wparam as u32 | MOD_NOREPEAT, m.lparam as u32) != 0 {
                        1
                    } else {
                        2
                    };
                    if let Ok(mut s) = HOTKEY_STATE.lock() {
                        s[id as usize & 15] = state;
                    }
                },
                _ => {}
            }
        }
    });
    rx.recv().unwrap_or(0)
}

/// Shortcut `id` (1-15): mods 1 Alt, 2 Ctrl, 4 Shift (0: none); vk: virtual key code.
pub fn set_hotkey(thread: u32, id: u32, mods: u32, vk: u32) {
    if thread != 0 && (1..16).contains(&id) {
        unsafe { PostThreadMessageW(thread, WM_APP_SET + id, mods as usize, vk as isize) };
    }
}

/// Brings the window to the front (only while typing in a settings field).
pub fn focus(hwnd: isize) {
    unsafe { SetForegroundWindow(hwnd) };
}

/// Presses a key combination (modifiers first, then released in reverse), like a Stream Deck does.
/// Only used for the user's NVIDIA "save instant replay" shortcut ("Tester le clip" in the Clips tab):
/// it goes through Windows' normal input, nothing touches a game's process.
pub fn press_keys(vks: &[u8]) {
    const KEYUP: u32 = 0x2;
    for &vk in vks {
        let scan = unsafe { MapVirtualKeyW(vk as u32, 0) } as u8;
        unsafe { keybd_event(vk, scan, 0, 0) };
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    std::thread::sleep(std::time::Duration::from_millis(40));
    for &vk in vks.iter().rev() {
        let scan = unsafe { MapVirtualKeyW(vk as u32, 0) } as u8;
        unsafe { keybd_event(vk, scan, KEYUP, 0) };
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
}

/// The window in front (0 if none), to give it the focus back after a quick note.
pub fn foreground() -> isize {
    unsafe { GetForegroundWindow() }
}

// ---- DPAPI: data only this Windows account can decrypt (used for the Twitch tokens) ----

#[repr(C)]
struct Blob {
    len: u32,
    data: *mut u8,
}

#[link(name = "crypt32")]
extern "system" {
    fn CryptProtectData(input: *const Blob, desc: *const u16, entropy: *const Blob, reserved: *mut core::ffi::c_void,
                        prompt: *mut core::ffi::c_void, flags: u32, output: *mut Blob) -> i32;
    fn CryptUnprotectData(input: *const Blob, desc: *mut *mut u16, entropy: *const Blob, reserved: *mut core::ffi::c_void,
                          prompt: *mut core::ffi::c_void, flags: u32, output: *mut Blob) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn LocalFree(mem: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
}

const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

fn dpapi(data: &[u8], encrypt: bool) -> Option<Vec<u8>> {
    let input = Blob { len: data.len() as u32, data: data.as_ptr() as *mut u8 };
    let mut out = Blob { len: 0, data: core::ptr::null_mut() };
    let ok = unsafe {
        if encrypt {
            CryptProtectData(&input, core::ptr::null(), core::ptr::null(), core::ptr::null_mut(), core::ptr::null_mut(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptUnprotectData(&input, core::ptr::null_mut(), core::ptr::null(), core::ptr::null_mut(), core::ptr::null_mut(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        }
    };
    if ok == 0 || out.data.is_null() {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(out.data, out.len as usize).to_vec() };
    unsafe { LocalFree(out.data as *mut core::ffi::c_void) };
    Some(bytes)
}

pub fn protect(data: &[u8]) -> Option<Vec<u8>> {
    dpapi(data, true)
}

pub fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
    dpapi(data, false)
}
