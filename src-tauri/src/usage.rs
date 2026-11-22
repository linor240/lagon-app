//! Screen time: credits seconds to the app in front while the user is active, per local day,
//! and keeps 30 days in %APPDATA%\Lagon\usage.json (same format as the Electron version).

use chrono::{Datelike, Duration as Days, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::PathBuf,
    time::Instant,
};

const KEEP_DAYS: usize = 30;
const MAX_GAP_S: f64 = 30.0; // a longer gap between two credits means sleep: not counted

#[derive(Serialize, Deserialize, Default, Clone)]
struct AppTime {
    #[serde(default)]
    name: String,
    #[serde(default)]
    s: f64,
}

#[derive(Serialize, Deserialize, Default, Clone)]
struct Day {
    #[serde(default)]
    total: f64,
    #[serde(default)]
    apps: HashMap<String, AppTime>,
}

#[derive(Serialize, Deserialize, Default)]
struct Data {
    #[serde(default)]
    days: BTreeMap<String, Day>,
    #[serde(default)]
    exes: HashMap<String, String>,
}

pub struct Usage {
    file: PathBuf,
    data: Data,
    current: Option<(String, String)>, // (key, name) while active
    last: Instant,
    dirty: bool,
}

fn day_key(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

impl Usage {
    pub fn new(file: PathBuf) -> Self {
        let data = fs::read_to_string(&file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        Usage { file, data, current: None, last: Instant::now(), dirty: false }
    }

    /// From the helper: {"key","name","exe","active"}.
    pub fn on_foreground(&mut self, fg: &Value) {
        self.credit();
        let key = fg["key"].as_str().unwrap_or("");
        let name = fg["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(key);
        let active = fg["active"].as_bool().unwrap_or(false);
        self.current = (active && !key.is_empty()).then(|| (key.to_string(), name.to_string()));
        if let Some(exe) = fg["exe"].as_str().filter(|e| !e.is_empty()) {
            if !key.is_empty() {
                self.data.exes.insert(key.to_string(), exe.to_string());
            }
        }
    }

    pub fn stop(&mut self) {
        self.credit();
        self.current = None;
    }

    pub fn credit(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f64();
        self.last = now;
        let Some((key, name)) = self.current.clone() else { return };
        if dt <= 0.0 || dt > MAX_GAP_S {
            return;
        }
        let day = self.data.days.entry(day_key(Local::now().date_naive())).or_default();
        day.total += dt;
        let app = day.apps.entry(key).or_default();
        app.s += dt;
        app.name = name;
        self.dirty = true;
    }

    pub fn save(&mut self) {
        if !self.dirty {
            return;
        }
        while self.data.days.len() > KEEP_DAYS {
            let oldest = self.data.days.keys().next().cloned();
            if let Some(k) = oldest {
                self.data.days.remove(&k);
            }
        }
        if let Some(dir) = self.file.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let tmp = self.file.with_extension("json.tmp");
        if let Ok(text) = serde_json::to_string(&self.data) {
            if fs::write(&tmp, text).is_ok() && fs::rename(&tmp, &self.file).is_ok() {
                self.dirty = false;
            }
        }
    }

    /// What the page shows: today, top apps, last 7 days. Apps keep their exe path for icons.
    pub fn summary(&mut self) -> Value {
        self.credit();
        let today = Local::now().date_naive();
        let empty = Day::default();
        let day = self.data.days.get(&day_key(today)).unwrap_or(&empty);
        let mut apps: Vec<(&String, &AppTime)> = day.apps.iter().collect();
        apps.sort_by(|a, b| b.1.s.partial_cmp(&a.1.s).unwrap_or(std::cmp::Ordering::Equal));
        let apps: Vec<Value> = apps
            .into_iter()
            .take(5)
            .map(|(k, a)| json!({ "key": k, "name": a.name, "s": a.s.round(), "exe": self.data.exes.get(k).cloned().unwrap_or_default() }))
            .collect();
        let week: Vec<Value> = (0..7)
            .rev()
            .map(|i| {
                let d = today - Days::days(i);
                let total = self.data.days.get(&day_key(d)).map(|x| x.total.round()).unwrap_or(0.0);
                json!({ "day": d.weekday().num_days_from_sunday(), "total": total, "today": i == 0 })
            })
            .collect();
        json!({
            "total": day.total.round(),
            "apps": apps,
            "week": week,
            "current": self.current.as_ref().map(|c| c.0.clone()),
        })
    }
}
