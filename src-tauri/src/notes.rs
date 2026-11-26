//! Notes and their dates (the "Notes" tab): `notes.json` in Lagon's data folder. The page owns the
//! list and sends it whole after each change; only well-formed notes are kept.

use serde_json::{json, Value};
use std::{fs, sync::Mutex};

static SAVING: Mutex<()> = Mutex::new(()); // two saves at once would share notes.json.tmp

const MAX_NOTES: usize = 500;
const MAX_CHARS: usize = 300;

fn file() -> std::path::PathBuf {
    crate::settings::data_dir().join("notes.json")
}

/// "YYYY-MM-DD" with a plausible month and day.
fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let num = |r: std::ops::Range<usize>| s.get(r).and_then(|t| t.parse::<u32>().ok());
    matches!((num(0..4), num(5..7), num(8..10)), (Some(y), Some(m), Some(d)) if (2000..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d))
}

/// "HH:MM", 00:00 to 23:59.
fn is_time(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 5 || b[2] != b':' {
        return false;
    }
    matches!((s[0..2].parse::<u32>(), s[3..5].parse::<u32>()), (Ok(h), Ok(m)) if h < 24 && m < 60)
}

/// One note as the page sends it -> the same note with only the known fields, or None.
fn clean(n: &Value) -> Option<Value> {
    let id = n["id"].as_str().filter(|s| !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric()))?;
    let text = n["text"].as_str().map(str::trim).filter(|s| !s.is_empty())?;
    let text: String = text.chars().filter(|c| !c.is_control()).take(MAX_CHARS).collect();
    let date = n["date"].as_str().filter(|s| is_date(s));
    let time = n["time"].as_str().filter(|s| date.is_some() && is_time(s));
    Some(json!({
        "id": id,
        "text": text,
        "date": date,
        "time": time,
        "done": n["done"].as_bool().unwrap_or(false),
        "rem": n["rem"].as_bool().unwrap_or(false), // the reminder pop-up was shown
        "at": n["at"].as_f64().filter(|t| t.is_finite() && *t >= 0.0).unwrap_or(0.0), // created (ms)
    }))
}

fn clean_list(v: &Value) -> Vec<Value> {
    v.as_array().map(|a| a.iter().filter_map(clean).take(MAX_NOTES).collect()).unwrap_or_default()
}

pub fn load() -> Value {
    let saved: Value = fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    Value::Array(clean_list(&saved))
}

/// Saves the page's list (atomic rename); false if it could not be written.
pub fn save(v: &Value) -> bool {
    let list = clean_list(v);
    let _one = SAVING.lock().unwrap_or_else(|e| e.into_inner());
    let path = file();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("json.tmp");
    match serde_json::to_string(&list) {
        Ok(text) => fs::write(&tmp, text).is_ok() && fs::rename(&tmp, &path).is_ok(),
        Err(_) => false,
    }
}
