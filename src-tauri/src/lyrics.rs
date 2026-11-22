//! Synced lyrics from LRCLIB (https://lrclib.net), a free public lyrics database.
//! Same lookup as lyrics.js: exact match first, then a search preferring synced lyrics.

use regex::Regex;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::Duration,
};

const UA: &str = "Lagon/0.2 (desktop notch app)";

static CACHE: LazyLock<Mutex<HashMap<String, Value>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static AGENT: LazyLock<ureq::Agent> =
    LazyLock::new(|| ureq::AgentBuilder::new().timeout(Duration::from_secs(8)).user_agent(UA).build());
static LRC_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[(\d+):(\d+(?:\.\d+)?)\]").unwrap());
static ANY_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[[^\]]*\]").unwrap());
// players add noise to titles: "Song (Remastered 2011)", "Song - Live", "Song [feat. X]"
static TITLE_NOISE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\s*[(\[][^)\]]*(remaster|live|version|edit|mix|feat|ft\.|official|audio|video|lyrics)[^)\]]*[)\]]").unwrap()
});
static TITLE_SUFFIX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\s+-\s+.*(remaster|live|version|edit|mix).*$").unwrap());
static ARTIST_SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i),|&| feat\.? | ft\.? ").unwrap());

fn parse_lrc(lrc: &str) -> Vec<Value> {
    let mut lines: Vec<(i64, String)> = Vec::new();
    for raw in lrc.lines() {
        let text = ANY_TAG.replace_all(raw, "").trim().to_string();
        for c in LRC_TAG.captures_iter(raw) {
            let m: f64 = c[1].parse().unwrap_or(0.0);
            let s: f64 = c[2].parse().unwrap_or(0.0);
            lines.push((((m * 60.0 + s) * 1000.0).round() as i64, text.clone()));
        }
    }
    lines.sort_by_key(|l| l.0);
    lines.into_iter().map(|(t, text)| json!({ "t": t, "text": text })).collect()
}

fn clean_title(t: &str) -> String {
    let t = TITLE_NOISE.replace_all(t, "");
    TITLE_SUFFIX.replace(&t, "").trim().to_string()
}

fn fetch(path: &str, query: &[(&str, String)]) -> Result<Option<Value>, String> {
    let mut req = AGENT.get(&format!("https://lrclib.net/api/{path}"));
    for (k, v) in query {
        req = req.query(k, v);
    }
    match req.call() {
        Ok(resp) => resp.into_string().map_err(|e| e.to_string()).map(|t| serde_json::from_str(&t).ok()),
        Err(ureq::Error::Status(404, _)) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

fn to_result(rec: &Value) -> Option<Value> {
    if !rec.is_object() {
        return None;
    }
    if rec["instrumental"].as_bool() == Some(true) {
        return Some(json!({ "synced": [], "plain": "", "instrumental": true }));
    }
    let synced = rec["syncedLyrics"].as_str().map(parse_lrc).unwrap_or_default();
    let plain = rec["plainLyrics"].as_str().unwrap_or("").to_string();
    if synced.is_empty() && plain.is_empty() {
        return None;
    }
    Some(json!({ "synced": synced, "plain": plain, "instrumental": false }))
}

fn lookup(track: &Value) -> Result<Value, String> {
    let title = clean_title(track["title"].as_str().unwrap_or(""));
    let artist_raw = track["artist"].as_str().unwrap_or("");
    let artist = ARTIST_SPLIT.split(artist_raw).next().unwrap_or("").trim().to_string();
    let album = track["album"].as_str().unwrap_or("").to_string();
    let duration_ms = track["durationMs"].as_f64().unwrap_or(0.0);

    // 1) exact match (uses the duration to pick the right version)
    let mut q = vec![("track_name", title.clone()), ("artist_name", artist.clone())];
    if !album.is_empty() {
        q.push(("album_name", album));
    }
    if duration_ms > 0.0 {
        q.push(("duration", ((duration_ms / 1000.0).round() as i64).to_string()));
    }
    let exact = fetch("get", &q)?.as_ref().and_then(to_result);
    if let Some(r) = &exact {
        if r["instrumental"].as_bool() == Some(true) || r["synced"].as_array().is_some_and(|a| !a.is_empty()) {
            return Ok(r.clone());
        }
    }

    // 2) fuzzy search: synced lyrics first, then the closest duration
    if let Some(Value::Array(list)) = fetch("search", &[("track_name", title), ("artist_name", artist)])? {
        let target = duration_ms / 1000.0;
        let score = |x: &Value| {
            let synced = if x["syncedLyrics"].is_string() { 0.0 } else { 1000.0 };
            let d = if target > 0.0 { (x["duration"].as_f64().unwrap_or(0.0) - target).abs() } else { 0.0 };
            synced + d
        };
        if let Some(best) = list.iter().min_by(|a, b| score(a).partial_cmp(&score(b)).unwrap_or(std::cmp::Ordering::Equal)) {
            if let Some(r) = to_result(best) {
                return Ok(r);
            }
        }
    }
    Ok(exact.unwrap_or_else(|| json!({ "synced": [], "plain": "", "instrumental": false })))
}

pub fn get(track: &Value) -> Result<Value, String> {
    let key = format!("{}|{}", track["artist"].as_str().unwrap_or(""), track["title"].as_str().unwrap_or(""));
    if let Some(hit) = CACHE.lock().unwrap().get(&key) {
        return Ok(hit.clone());
    }
    let result = lookup(track)?;
    CACHE.lock().unwrap().insert(key, result.clone());
    Ok(result)
}
