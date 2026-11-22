//! Discord: talks to the Discord app running on this PC through its local pipe ("RPC"). Shows the
//! voice channel you are in (who is there, who speaks, who is muted), your own mute / deafen, and
//! who sent you a private message (the name only: the message itself is never shown or kept).
//!
//! Signing in: Discord shows its own "Authorize" window; the code it gives back is turned into a
//! token by Lagon's relay (lagon-relay on Cloudflare), which keeps the Discord app's secret, so
//! Lagon never ships it. Tokens are kept encrypted with Windows (DPAPI), like Twitch's.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::windows::io::AsRawHandle,
    sync::LazyLock,
    time::{Duration, Instant},
};

/// Lagon's Discord application (public id). Only its owner and the testers added to it in the
/// Discord developer portal can sign in while Discord hasn't approved it.
pub const CLIENT_ID: &str = "1573795405190144130";
const RELAY: &str = "https://lagon-relay.lagon-app.workers.dev";
/// Notifications (for the DM pop-up) first; if Discord refuses that scope, voice only.
/// rpc.voice.write: mute / deafen yourself from Lagon (click or shortcut).
pub const SCOPES_FULL: &[&str] = &["rpc", "rpc.voice.read", "rpc.voice.write", "rpc.notifications.read", "identify"];
pub const SCOPES_VOICE: &[&str] = &["rpc", "rpc.voice.read", "rpc.voice.write", "identify"];

static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(15)).user_agent("Lagon/0.5 (desktop notch app)").build()
});

#[derive(Serialize, Deserialize, Clone)]
pub struct Tokens {
    pub access: String,
    pub refresh: String,
    pub expires_at: i64, // unix seconds
}

impl Tokens {
    pub fn expiring(&self) -> bool {
        chrono::Utc::now().timestamp() > self.expires_at - 86_400 // less than a day left
    }
}

// ---------------- the local pipe ----------------

#[link(name = "kernel32")]
extern "system" {
    fn PeekNamedPipe(pipe: isize, buf: *mut u8, size: u32, read: *mut u32, avail: *mut u32, left: *mut u32) -> i32;
}

pub const OP_HANDSHAKE: u32 = 0;
pub const OP_FRAME: u32 = 1;
pub const OP_CLOSE: u32 = 2;

/// One connection to the Discord app. Reads never block: the pipe is checked for waiting bytes
/// first (a blocking read would also block writes on the same handle).
pub struct Pipe {
    f: File,
    nonce: u64,
}

impl Pipe {
    /// The Discord app listens on \\.\pipe\discord-ipc-0 (or -1…-9 if several are open).
    pub fn connect() -> Option<Pipe> {
        (0..10).find_map(|i| {
            OpenOptions::new()
                .read(true)
                .write(true)
                .open(format!(r"\\.\pipe\discord-ipc-{i}"))
                .ok()
                .map(|f| Pipe { f, nonce: 0 })
        })
    }

    pub fn send(&mut self, op: u32, v: &Value) -> bool {
        let body = v.to_string().into_bytes();
        let mut buf = Vec::with_capacity(8 + body.len());
        buf.extend_from_slice(&op.to_le_bytes());
        buf.extend_from_slice(&(body.len() as u32).to_le_bytes());
        buf.extend_from_slice(&body);
        self.f.write_all(&buf).is_ok()
    }

    /// Sends a command; returns its nonce (the answer carries the same one).
    pub fn command(&mut self, cmd: &str, args: Value, evt: Option<&str>) -> String {
        self.nonce += 1;
        let nonce = format!("lagon-{}", self.nonce);
        let mut v = json!({ "cmd": cmd, "args": args, "nonce": nonce });
        if let Some(e) = evt {
            v["evt"] = json!(e);
        }
        self.send(OP_FRAME, &v);
        nonce
    }

    pub fn subscribe(&mut self, evt: &str, args: Value) {
        self.command("SUBSCRIBE", args, Some(evt));
    }

    pub fn unsubscribe(&mut self, evt: &str, args: Value) {
        self.command("UNSUBSCRIBE", args, Some(evt));
    }

    fn available(&self) -> Option<u32> {
        let mut avail = 0u32;
        let ok = unsafe {
            PeekNamedPipe(self.f.as_raw_handle() as isize, std::ptr::null_mut(), 0, std::ptr::null_mut(), &mut avail, std::ptr::null_mut())
        };
        (ok != 0).then_some(avail)
    }

    /// The next message if one is waiting. Err: the pipe closed (Discord quit).
    pub fn poll(&mut self) -> Result<Option<(u32, Value)>, ()> {
        match self.available() {
            None => Err(()),
            Some(n) if n < 8 => Ok(None),
            Some(_) => {
                let mut head = [0u8; 8];
                self.f.read_exact(&mut head).map_err(|_| ())?;
                let op = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
                let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
                if len > 4 << 20 {
                    return Err(());
                }
                let mut body = vec![0u8; len];
                self.f.read_exact(&mut body).map_err(|_| ())?;
                Ok(Some((op, serde_json::from_slice(&body).unwrap_or(Value::Null))))
            }
        }
    }

    /// Waits up to `limit` for the answer to `nonce` (other messages meanwhile go to `other`).
    pub fn wait_for(&mut self, nonce: &str, limit: Duration, other: &mut dyn FnMut(Value)) -> Result<Option<Value>, ()> {
        let start = Instant::now();
        while start.elapsed() < limit {
            match self.poll()? {
                Some((OP_FRAME, v)) if v["nonce"].as_str() == Some(nonce) => return Ok(Some(v)),
                Some((OP_CLOSE, _)) => return Err(()),
                Some((_, v)) => other(v),
                None => std::thread::sleep(Duration::from_millis(40)),
            }
        }
        Ok(None)
    }

    /// Handshake, then waits for Discord's READY.
    pub fn hello(&mut self) -> bool {
        if !self.send(OP_HANDSHAKE, &json!({ "v": 1, "client_id": CLIENT_ID })) {
            return false;
        }
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            match self.poll() {
                Err(()) => return false,
                Ok(Some((OP_FRAME, v))) if v["evt"] == "READY" => return true,
                Ok(Some((OP_CLOSE, _))) => return false,
                Ok(_) => std::thread::sleep(Duration::from_millis(40)),
            }
        }
        false
    }
}

// ---------------- sign-in through the relay ----------------

fn relay(path: &str, body: Value) -> Result<Tokens, String> {
    let r = AGENT.post(&format!("{RELAY}{path}")).set("Content-Type", "application/json").send_string(&body.to_string());
    let v: Value = match r {
        Ok(resp) => resp.into_string().ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null),
        Err(ureq::Error::Status(code, resp)) => {
            let v: Value = resp.into_string().ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
            let why = v["error_description"].as_str().or(v["error"].as_str()).unwrap_or("").to_string();
            return Err(format!("le relais a répondu {code} {why}").trim().to_string());
        }
        Err(e) => return Err(format!("pas de connexion au relais ({})", e.kind())),
    };
    match (v["access_token"].as_str(), v["refresh_token"].as_str()) {
        (Some(a), Some(r)) => Ok(Tokens {
            access: a.to_string(),
            refresh: r.to_string(),
            expires_at: chrono::Utc::now().timestamp() + v["expires_in"].as_i64().unwrap_or(604_800),
        }),
        _ => Err("réponse inattendue du relais".into()),
    }
}

pub fn exchange(code: &str) -> Result<Tokens, String> {
    relay("/discord/token", json!({ "code": code }))
}

pub fn refresh(t: &Tokens) -> Result<Tokens, String> {
    relay("/discord/refresh", json!({ "refresh_token": t.refresh }))
}

// ---------------- tokens on disk, encrypted for this Windows account ----------------

fn token_file() -> std::path::PathBuf {
    crate::settings::data_dir().join("discord.dat")
}

pub fn load_tokens() -> Option<Tokens> {
    let raw = fs::read(token_file()).ok()?;
    let plain = crate::win32::unprotect(&raw)?;
    serde_json::from_slice(&plain).ok()
}

pub fn save_tokens(t: &Tokens) {
    if let Ok(plain) = serde_json::to_vec(t) {
        if let Some(enc) = crate::win32::protect(&plain) {
            let _ = fs::create_dir_all(crate::settings::data_dir());
            let _ = fs::write(token_file(), enc);
        }
    }
}

pub fn delete_tokens() {
    let _ = fs::remove_file(token_file());
}

// ---------------- what the page shows ----------------

/// A voice-channel member from Discord's voice state: {id, name, avatar, muted, deaf, speaking}.
pub fn member(vs: &Value) -> Option<Value> {
    let user = &vs["user"];
    let id = user["id"].as_str()?.to_string();
    let name = vs["nick"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or(user["global_name"].as_str().filter(|s| !s.is_empty()))
        .or(user["username"].as_str())
        .unwrap_or("?")
        .to_string();
    // the picture, or Discord's default one (as Discord picks it) when there is none
    let avatar_url = match user["avatar"].as_str().filter(|h| !h.is_empty()) {
        Some(h) => format!("https://cdn.discordapp.com/avatars/{id}/{h}.png?size=64"),
        None => format!("https://cdn.discordapp.com/embed/avatars/{}.png", (id.parse::<u64>().unwrap_or(0) >> 22) % 6),
    };
    let st = &vs["voice_state"];
    let t = |k: &str| st[k].as_bool() == Some(true);
    Some(json!({
        "id": id,
        "name": name,
        "avatar_url": avatar_url, // the page gets the picture itself once, in "discord:avatar"
        "muted": t("self_mute") || t("mute") || t("suppress"),
        "deaf": t("self_deaf") || t("deaf"),
        "speaking": false,
    }))
}

/// Downloads a profile picture from Discord's image server (only that address) and returns it as a
/// data: URL the page can show without loading anything itself.
pub fn fetch_avatar(url: &str) -> Option<String> {
    if !url.starts_with("https://cdn.discordapp.com/") {
        return None;
    }
    let r = AGENT.get(url).call().ok()?;
    let kind = r.content_type().to_string();
    let mut bytes = Vec::new();
    r.into_reader().take(512 * 1024).read_to_end(&mut bytes).ok()?;
    if bytes.is_empty() || !kind.starts_with("image/") {
        return None;
    }
    Some(format!("data:{kind};base64,{}", base64(&bytes)))
}

pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// A Discord notification is a private message when its title is just the sender's name; server
/// messages read "name (#channel, server)".
pub fn dm_sender(notification: &Value) -> Option<String> {
    let title = notification["title"].as_str()?.trim();
    if title.is_empty() || title.contains(" (#") {
        return None;
    }
    Some(title.chars().take(40).collect())
}
