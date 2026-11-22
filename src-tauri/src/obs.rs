//! OBS: talks to OBS Studio running on this PC through its built-in WebSocket server (OBS 28+,
//! Tools > WebSocket Server Settings, ws://127.0.0.1:4455). Shows whether you are live or
//! recording, for how long, the bitrate and dropped frames, whether OBS's microphone is muted,
//! and the scenes (a click switches scene). The server's password is typed in Lagon's settings
//! and kept encrypted with Windows (DPAPI), like the other keys.

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::ErrorKind,
    net::{SocketAddr, TcpStream},
    time::{Duration, Instant},
};
use tungstenite::{Message, WebSocket};

pub const PORT: u16 = 4455;
pub const NOT_OPEN: &str = "OBS n'est pas ouvert";

/// Why connecting to OBS didn't work.
pub enum Hello {
    NeedPassword,
    BadPassword,
    Failed(String),
}

pub struct Obs {
    ws: WebSocket<TcpStream>,
    next_id: u64,
}

fn sha_b64(s: &str) -> String {
    crate::discord::base64(&Sha256::digest(s.as_bytes()))
}

impl Obs {
    /// Connects and identifies (with the password if OBS asks for one).
    pub fn connect(password: Option<&str>) -> Result<Obs, Hello> {
        let addr = SocketAddr::from(([127, 0, 0, 1], PORT));
        let stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).map_err(|_| Hello::Failed(NOT_OPEN.into()))?;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let _ = stream.set_nodelay(true);
        let (ws, _) = tungstenite::client(format!("ws://127.0.0.1:{PORT}"), stream).map_err(|e| Hello::Failed(format!("{e}")))?;
        let mut obs = Obs { ws, next_id: 0 };

        // Hello (op 0) -> Identify (op 1) -> Identified (op 2)
        let hello = obs.read_json().ok_or_else(|| Hello::Failed("pas de réponse d'OBS".into()))?;
        if hello["op"] != 0 {
            return Err(Hello::Failed("réponse inattendue d'OBS".into()));
        }
        let mut identify = json!({ "rpcVersion": 1, "eventSubscriptions": 1 | 4 | 8 | 64 }); // general, scenes, inputs, outputs
        let auth = &hello["d"]["authentication"];
        if auth.is_object() {
            let Some(pw) = password.filter(|p| !p.is_empty()) else { return Err(Hello::NeedPassword) };
            let secret = sha_b64(&format!("{pw}{}", auth["salt"].as_str().unwrap_or("")));
            identify["authentication"] = json!(sha_b64(&format!("{secret}{}", auth["challenge"].as_str().unwrap_or(""))));
        }
        obs.send(json!({ "op": 1, "d": identify }));
        match obs.ws.read() {
            Ok(Message::Text(t)) if serde_json::from_str::<Value>(&t).is_ok_and(|v| v["op"] == 2) => {}
            Ok(Message::Close(Some(f))) if u16::from(f.code) == 4009 => return Err(Hello::BadPassword),
            Ok(Message::Close(_)) | Err(_) if auth.is_object() => return Err(Hello::BadPassword),
            _ => return Err(Hello::Failed("OBS a refusé la connexion".into())),
        }
        // from now on reads come back at once when nothing is waiting
        let _ = obs.ws.get_ref().set_read_timeout(Some(Duration::from_millis(150)));
        Ok(obs)
    }

    fn send(&mut self, v: Value) -> bool {
        self.ws.send(Message::Text(v.to_string().into())).is_ok()
    }

    /// Sends a request (op 6); the answer (op 7) carries the returned id.
    pub fn request(&mut self, kind: &str, data: Value) -> String {
        self.next_id += 1;
        let id = format!("lagon-{}", self.next_id);
        self.send(json!({ "op": 6, "d": { "requestType": kind, "requestId": id, "requestData": data } }));
        id
    }

    fn read_json(&mut self) -> Option<Value> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            match self.ws.read() {
                Ok(Message::Text(t)) => return serde_json::from_str(&t).ok(),
                Ok(_) => continue,
                Err(_) => return None,
            }
        }
        None
    }

    /// The next message if one is waiting. Err: OBS closed (or quit).
    pub fn poll(&mut self) -> Result<Option<Value>, ()> {
        match self.ws.read() {
            Ok(Message::Text(t)) => Ok(serde_json::from_str(&t).ok()),
            Ok(Message::Close(_)) => Err(()),
            Ok(_) => Ok(None),
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => Ok(None),
            Err(_) => Err(()),
        }
    }
}

// ---------------- the server password, encrypted for this Windows account ----------------

fn pass_file() -> std::path::PathBuf {
    crate::settings::data_dir().join("obs.dat")
}

pub fn load_password() -> Option<String> {
    let raw = fs::read(pass_file()).ok()?;
    String::from_utf8(crate::win32::unprotect(&raw)?).ok()
}

pub fn save_password(p: &str) -> bool {
    let Some(enc) = crate::win32::protect(p.as_bytes()) else { return false };
    let _ = fs::create_dir_all(crate::settings::data_dir());
    fs::write(pass_file(), enc).is_ok()
}

pub fn delete_password() {
    let _ = fs::remove_file(pass_file());
}
