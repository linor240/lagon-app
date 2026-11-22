//! Twitch: sign-in with the device code flow (the user types a code on twitch.tv/activate; Lagon
//! never sees the password), tokens kept encrypted with Windows (DPAPI), and the channel's numbers:
//! total followers, followers since midnight, subs, live status and viewers.
//!
//! Needs a Twitch application registered by the user (dev.twitch.tv, client type "Public"); its
//! Client ID is a public identifier, stored in the settings.

use chrono::{DateTime, Local, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, sync::LazyLock, time::Duration};

/// Lagon's own Twitch application (type "Public"): the same for everyone. Each person still signs in
/// with their own account and only sees their own channel. Settings > Twitch can override it.
pub const BUILTIN_CLIENT_ID: &str = "av3romha40lw4kc9s8jy6qtc1yr0ph";

pub const SCOPES: &str = "moderator:read:followers channel:read:subscriptions";

static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).user_agent("Lagon/0.5 (desktop notch app)").build()
});

#[derive(Serialize, Deserialize, Clone)]
pub struct Tokens {
    pub access: String,
    pub refresh: String,
    pub user_id: String,
    pub login: String,
}

pub struct Device {
    pub device_code: String,
    pub user_code: String,
    pub uri: String,
    pub interval: u64,
    pub expires_in: u64,
}

pub enum ApiError {
    Unauthorized,          // token expired or revoked: refresh, or sign in again
    Http(u16, String),     // other answer from Twitch
    Net(String),           // no connection, timeout
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            ApiError::Unauthorized => write!(f, "session Twitch expirée"),
            ApiError::Http(400, m) if m.contains("invalid client") => write!(f, "Client ID inconnu de Twitch : vérifie-le."),
            ApiError::Http(c, m) => write!(f, "Twitch a répondu {c} : {m}"),
            ApiError::Net(m) => write!(f, "pas de connexion à Twitch ({m})"),
        }
    }
}

fn json_of(r: ureq::Response) -> Value {
    r.into_string().ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

fn read(result: Result<ureq::Response, ureq::Error>) -> Result<Value, ApiError> {
    match result {
        Ok(r) => Ok(json_of(r)),
        Err(ureq::Error::Status(401, _)) => Err(ApiError::Unauthorized),
        Err(ureq::Error::Status(code, r)) => {
            let body = json_of(r);
            Err(ApiError::Http(code, body["message"].as_str().unwrap_or("").to_string()))
        }
        Err(e) => Err(ApiError::Net(e.to_string())),
    }
}

// ---------------- sign-in (device code flow) ----------------

pub fn start_device(client_id: &str) -> Result<Device, ApiError> {
    let v = read(AGENT.post("https://id.twitch.tv/oauth2/device").send_form(&[("client_id", client_id), ("scopes", SCOPES)]))?;
    Ok(Device {
        device_code: v["device_code"].as_str().unwrap_or("").into(),
        user_code: v["user_code"].as_str().unwrap_or("").into(),
        uri: v["verification_uri"].as_str().unwrap_or("https://www.twitch.tv/activate").into(),
        interval: v["interval"].as_u64().unwrap_or(5).max(1),
        expires_in: v["expires_in"].as_u64().unwrap_or(1800),
    })
}

/// Ok(None) while the user hasn't entered the code yet.
pub fn poll_device(client_id: &str, device_code: &str) -> Result<Option<(String, String)>, ApiError> {
    let r = AGENT.post("https://id.twitch.tv/oauth2/token").send_form(&[
        ("client_id", client_id),
        ("scopes", SCOPES),
        ("device_code", device_code),
        ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
    ]);
    match read(r) {
        Ok(v) => Ok(Some((v["access_token"].as_str().unwrap_or("").into(), v["refresh_token"].as_str().unwrap_or("").into()))),
        Err(ApiError::Http(400, m)) if m == "authorization_pending" || m == "slow_down" => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn refresh(client_id: &str, refresh_token: &str) -> Result<(String, String), ApiError> {
    let v = read(AGENT.post("https://id.twitch.tv/oauth2/token").send_form(&[
        ("client_id", client_id),
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
    ]))?;
    Ok((v["access_token"].as_str().unwrap_or("").into(), v["refresh_token"].as_str().unwrap_or(refresh_token).into()))
}

/// Twitch asks apps to check their token at start and every hour. Returns (user_id, login).
pub fn validate(access: &str) -> Result<(String, String), ApiError> {
    let v = read(AGENT.get("https://id.twitch.tv/oauth2/validate").set("Authorization", &format!("OAuth {access}")).call())?;
    Ok((v["user_id"].as_str().unwrap_or("").into(), v["login"].as_str().unwrap_or("").into()))
}

pub fn revoke(client_id: &str, access: &str) {
    let _ = AGENT.post("https://id.twitch.tv/oauth2/revoke").send_form(&[("client_id", client_id), ("token", access)]);
}

// ---------------- channel numbers ----------------

fn helix(client_id: &str, access: &str, path: &str, query: &[(&str, String)]) -> Result<Value, ApiError> {
    let mut req = AGENT
        .get(&format!("https://api.twitch.tv/helix/{path}"))
        .set("Client-Id", client_id)
        .set("Authorization", &format!("Bearer {access}"));
    for (k, v) in query {
        req = req.query(k, v);
    }
    read(req.call())
}

/// Just "is the channel live?" (one request).
pub fn is_live(client_id: &str, t: &Tokens) -> Result<bool, ApiError> {
    let streams = helix(client_id, &t.access, "streams", &[("user_id", t.user_id.clone())])?;
    Ok(streams["data"].as_array().is_some_and(|a| !a.is_empty()))
}

/// {live, viewers, startedAt, title, game, followers, today, subs, subsNote}
pub fn stats(client_id: &str, t: &Tokens) -> Result<Value, ApiError> {
    let id = t.user_id.clone();

    let streams = helix(client_id, &t.access, "streams", &[("user_id", id.clone())])?;
    let live = streams["data"].as_array().and_then(|a| a.first()).cloned();

    // followers: the total, and how many followed since local midnight (newest first, paged)
    let midnight: DateTime<Utc> = Local
        .from_local_datetime(&Local::now().date_naive().and_hms_opt(0, 0, 0).unwrap_or_default())
        .earliest()
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(Utc::now);
    let mut total = 0;
    let mut today = 0;
    let mut cursor: Option<String> = None;
    for _ in 0..10 {
        let mut q = vec![("broadcaster_id", id.clone()), ("first", "100".to_string())];
        if let Some(c) = &cursor {
            q.push(("after", c.clone()));
        }
        let page = helix(client_id, &t.access, "channels/followers", &q)?;
        total = page["total"].as_u64().unwrap_or(total);
        let mut older_reached = false;
        for f in page["data"].as_array().cloned().unwrap_or_default() {
            match f["followed_at"].as_str().and_then(|s| DateTime::parse_from_rfc3339(s).ok()) {
                Some(d) if d.with_timezone(&Utc) >= midnight => today += 1,
                _ => {
                    older_reached = true;
                    break;
                }
            }
        }
        cursor = page["pagination"]["cursor"].as_str().map(String::from);
        if older_reached || cursor.is_none() {
            break;
        }
    }

    // subs: only for affiliates and partners
    let (subs, subs_note) = match helix(client_id, &t.access, "subscriptions", &[("broadcaster_id", id), ("first", "1".to_string())]) {
        Ok(v) => (json!(v["total"].as_u64().unwrap_or(0)), ""),
        Err(ApiError::Unauthorized) => return Err(ApiError::Unauthorized),
        Err(_) => (Value::Null, "affilié requis"),
    };

    Ok(json!({
        "live": live.is_some(),
        "viewers": live.as_ref().and_then(|s| s["viewer_count"].as_u64()),
        "startedAt": live.as_ref().and_then(|s| s["started_at"].as_str()),
        "title": live.as_ref().and_then(|s| s["title"].as_str()),
        "game": live.as_ref().and_then(|s| s["game_name"].as_str()),
        "followers": total,
        "today": today,
        "subs": subs,
        "subsNote": subs_note,
    }))
}

// ---------------- tokens on disk, encrypted for this Windows account ----------------

fn token_file() -> std::path::PathBuf {
    crate::settings::data_dir().join("twitch.dat")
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

/// Opens twitch.tv/activate in the default browser (only Twitch addresses).
pub fn open_in_browser(url: &str) {
    if url.starts_with("https://www.twitch.tv/") || url.starts_with("https://id.twitch.tv/") {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .creation_flags(0x0800_0000)
            .spawn();
    }
}
