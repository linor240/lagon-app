//! Valorant: current rank, RR and today's wins / losses, from the HenrikDev API (unofficial,
//! api.henrikdev.xyz). Each person uses their own free API key, typed in the settings and kept
//! encrypted with Windows (DPAPI) in %APPDATA%\Lagon\valorant.dat.
//!
//! Two calls: /valorant/v3/mmr (rank, RR, last change, peak) on every refresh, and
//! /valorant/v2/mmr-history (recent ranked games) only when a new game shows up in the first one,
//! so a refresh usually costs a single request.

use chrono::{DateTime, Local, TimeZone, Utc};
use serde_json::{json, Value};
use std::{fs, sync::LazyLock, time::Duration};

static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(12)).user_agent("Lagon/0.5 (desktop notch app)").build()
});

pub const DASHBOARD: &str = "https://api.henrikdev.xyz/dashboard/api-keys";

pub enum ApiError {
    BadKey,
    NotFound,
    Limited(u64), // seconds to wait
    Http(u16, String),
    Net(String),
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            ApiError::BadKey => write!(f, "Clé API refusée par HenrikDev : vérifie-la ou génères-en une nouvelle."),
            ApiError::NotFound => write!(f, "Joueur introuvable : vérifie ton Riot ID et la région."),
            ApiError::Limited(s) => write!(f, "Trop de requêtes pour cette clé, nouvel essai dans {s} s."),
            ApiError::Http(c, m) if m.is_empty() => write!(f, "HenrikDev a répondu {c}."),
            ApiError::Http(c, m) => write!(f, "HenrikDev a répondu {c} : {m}"),
            ApiError::Net(m) => write!(f, "Pas de connexion à HenrikDev ({m})."),
        }
    }
}

fn json_of(r: ureq::Response) -> Value {
    r.into_string().ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

/// Riot names can hold spaces and accents: encode everything but unreserved characters.
fn seg(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn get(key: &str, path: &str) -> Result<Value, ApiError> {
    match AGENT.get(&format!("https://api.henrikdev.xyz{path}")).set("Authorization", key).call() {
        Ok(r) => Ok(json_of(r)),
        Err(ureq::Error::Status(401 | 403, _)) => Err(ApiError::BadKey),
        Err(ureq::Error::Status(404, _)) => Err(ApiError::NotFound),
        Err(ureq::Error::Status(429, r)) => {
            let wait = r
                .header("Retry-After")
                .or_else(|| r.header("X-RateLimit-Reset"))
                .and_then(|v| v.trim().parse::<u64>().ok())
                .unwrap_or(60);
            Err(ApiError::Limited(wait.clamp(10, 900)))
        }
        Err(ureq::Error::Status(code, r)) => {
            let body = json_of(r);
            let msg = body["errors"][0]["message"].as_str().unwrap_or("").chars().take(120).collect();
            Err(ApiError::Http(code, msg))
        }
        Err(e) => Err(ApiError::Net(e.to_string())),
    }
}

pub struct Player<'a> {
    pub region: &'a str,
    pub platform: &'a str,
    pub name: &'a str,
    pub tag: &'a str,
}

impl Player<'_> {
    fn path(&self, what: &str) -> String {
        format!("/valorant/{what}/{}/{}/{}/{}", self.region, self.platform, seg(self.name), seg(self.tag))
    }
}

/// One ranked game: when it ended and how many RR it gave (+ win, − loss, 0 draw).
#[derive(Clone)]
pub struct Game {
    pub date: DateTime<Utc>,
    pub change: i64,
}

pub fn mmr(key: &str, p: &Player) -> Result<Value, ApiError> {
    Ok(get(key, &p.path("v3/mmr"))?["data"].clone())
}

pub fn history(key: &str, p: &Player) -> Result<Vec<Game>, ApiError> {
    let v = get(key, &p.path("v2/mmr-history"))?;
    Ok(v["data"]["history"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|g| {
                    let date = DateTime::parse_from_rfc3339(g["date"].as_str()?).ok()?.with_timezone(&Utc);
                    Some(Game { date, change: g["last_change"].as_i64().unwrap_or(0) })
                })
                .collect()
        })
        .unwrap_or_default())
}

fn same(a: &Value, b: &str) -> bool {
    a.as_str().is_some_and(|s| s.trim().eq_ignore_ascii_case(b.trim()))
}

/// Per round, the first kill: how many times this player died first / got the first kill.
fn first_kills(d: &Value, puuid: &str) -> (usize, usize) {
    let mut first: std::collections::HashMap<i64, (i64, &str, &str)> = std::collections::HashMap::new();
    for k in d["kills"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        let (Some(round), Some(t)) = (k["round"].as_i64(), k["time_in_round_in_ms"].as_i64()) else { continue };
        if first.get(&round).is_none_or(|(best, _, _)| t < *best) {
            first.insert(round, (t, k["victim"]["puuid"].as_str().unwrap_or(""), k["killer"]["puuid"].as_str().unwrap_or("")));
        }
    }
    if puuid.is_empty() {
        return (0, 0);
    }
    (first.values().filter(|(_, v, _)| *v == puuid).count(), first.values().filter(|(_, _, k)| *k == puuid).count())
}

/// The latest game in detail, one request (/valorant/v4/match), only when a new game shows up:
/// {matchId, map, mode, agent, agentId, won, draw, roundsWon, roundsLost, kills, deaths, assists,
///  score, acs, hs (headshot %), damage, legs (legshot %), adr (damage per round), firstDeaths,
///  firstBloods, abilities (casts in the game, null if unknown), teamDamage (damage done to teammates),
///  endMs (when the game ended)}
/// The tip for the next game is chosen by the page from these (app.js, valoTip).
pub fn match_details(key: &str, region: &str, match_id: &str, name: &str, tag: &str) -> Result<Value, ApiError> {
    let v = get(key, &format!("/valorant/v4/match/{}/{}", seg(region), seg(match_id)))?;
    let d = &v["data"];
    let me = d["players"]
        .as_array()
        .and_then(|ps| ps.iter().find(|p| same(&p["name"], name) && same(&p["tag"], tag)))
        .ok_or(ApiError::NotFound)?;
    let team = d["teams"].as_array().and_then(|ts| ts.iter().find(|t| t["team_id"] == me["team_id"]));
    let (won_r, lost_r) = team.map(|t| (t["rounds"]["won"].as_i64().unwrap_or(0), t["rounds"]["lost"].as_i64().unwrap_or(0))).unwrap_or((0, 0));
    let s = &me["stats"];
    let n = |k: &str| s[k].as_i64().unwrap_or(0);
    let shots = n("headshots") + n("bodyshots") + n("legshots");
    let rounds = (won_r + lost_r).max(1);
    let (first_deaths, first_bloods) = first_kills(d, me["puuid"].as_str().unwrap_or(""));
    let casts = &me["ability_casts"];
    // missing data = unknown (null), not 0: the page would advise "use your abilities" for nothing
    let abilities: Option<i64> = casts
        .is_object()
        .then(|| ["ability1", "ability2", "grenade", "ultimate"].iter().map(|k| casts[*k].as_i64().unwrap_or(0)).sum());
    let end = d["metadata"]["started_at"]
        .as_str()
        .and_then(|t| DateTime::parse_from_rfc3339(t).ok())
        .map(|t| t.timestamp_millis() + d["metadata"]["game_length_in_ms"].as_i64().unwrap_or(0));
    Ok(json!({
        "matchId": match_id,
        "legs": if shots > 0 { (n("legshots") * 100 + shots / 2) / shots } else { 0 },
        "adr": s["damage"]["dealt"].as_i64().map(|x| x / rounds),
        "firstDeaths": first_deaths,
        "firstBloods": first_bloods,
        "abilities": abilities,
        "endMs": end,
        "teamDamage": me["behavior"]["friendly_fire"]["outgoing"].as_i64(),
        "map": d["metadata"]["map"]["name"].as_str().unwrap_or("?"),
        "mode": d["metadata"]["queue"]["name"],
        "agent": me["agent"]["name"].as_str().unwrap_or("?"),
        "agentId": me["agent"]["id"].as_str().unwrap_or(""),
        "won": team.is_some_and(|t| t["won"].as_bool() == Some(true)),
        "draw": won_r == lost_r,
        "roundsWon": won_r,
        "roundsLost": lost_r,
        "kills": n("kills"),
        "deaths": n("deaths"),
        "assists": n("assists"),
        "score": n("score"),
        "acs": n("score") / rounds,
        "hs": if shots > 0 { (n("headshots") * 100 + shots / 2) / shots } else { 0 },
        "damage": s["damage"]["dealt"].as_i64(),
    }))
}

/// Gages tab: the player's very last game, any mode (/valorant/v4/matches, size 1), asked only when
/// a Gages game ends. What the automatic conditions need:
/// {matchId, endMs, mode, map, kills, deaths, hasTeam, won, draw, firstDeaths (rounds where they died first)}
pub fn gages_match(key: &str, p: &Player) -> Result<Value, ApiError> {
    let v = get(key, &format!("{}?size=1", p.path("v4/matches")))?;
    let d = &v["data"][0];
    let me = d["players"]
        .as_array()
        .and_then(|ps| ps.iter().find(|x| same(&x["name"], p.name) && same(&x["tag"], p.tag)))
        .ok_or(ApiError::NotFound)?;
    let puuid = me["puuid"].as_str().unwrap_or("");
    let start = d["metadata"]["started_at"]
        .as_str()
        .and_then(|t| DateTime::parse_from_rfc3339(t).ok())
        .map(|t| t.timestamp_millis())
        .unwrap_or(0);
    let end = start + d["metadata"]["game_length_in_ms"].as_i64().unwrap_or(0);
    let (first_deaths, _) = first_kills(d, puuid);
    // no team (Deathmatch…): "lost" can't be counted (hasTeam false)
    let team = if me["team_id"].is_string() { d["teams"].as_array().and_then(|ts| ts.iter().find(|t| t["team_id"] == me["team_id"])) } else { None };
    let (won_r, lost_r) = team.map(|t| (t["rounds"]["won"].as_i64().unwrap_or(0), t["rounds"]["lost"].as_i64().unwrap_or(0))).unwrap_or((0, 0));
    Ok(json!({
        "matchId": d["metadata"]["match_id"].as_str().unwrap_or(""),
        "hasTeam": team.is_some(),
        "endMs": end,
        "mode": d["metadata"]["queue"]["name"],
        "map": d["metadata"]["map"]["name"],
        "kills": me["stats"]["kills"].as_i64().unwrap_or(0),
        "deaths": me["stats"]["deaths"].as_i64().unwrap_or(0),
        "won": team.is_some_and(|t| t["won"].as_bool() == Some(true)),
        "draw": team.is_some() && won_r == lost_r,
        "firstDeaths": first_deaths,
    }))
}

/// The agent's small portrait (valorant-api.com, by the agent's id) as a data: URL.
pub fn agent_icon(agent_id: &str) -> Option<String> {
    if agent_id.is_empty() || !agent_id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        return None;
    }
    let r = AGENT.get(&format!("https://media.valorant-api.com/agents/{agent_id}/displayicon.png")).call().ok()?;
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(r.into_reader(), 1024 * 1024), &mut bytes).ok()?;
    (!bytes.is_empty()).then(|| format!("data:image/png;base64,{}", crate::discord::base64(&bytes)))
}

/// The latest game's id in an MMR answer: when it changes, the history is fetched again.
pub fn latest_match(m: &Value) -> Option<String> {
    m["latest_update"]["match_id"].as_str().map(String::from)
}

fn local_midnight() -> DateTime<Utc> {
    Local
        .from_local_datetime(&Local::now().date_naive().and_hms_opt(0, 0, 0).unwrap_or_default())
        .earliest()
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(Utc::now)
}

/// What the page shows: {name, tag, tier, tierName, rr, lastChange, elo, leaderboard, peak, wins, losses, draws}
pub fn summary(m: &Value, games: &[Game]) -> Value {
    let midnight = local_midnight();
    let today: Vec<&Game> = games.iter().filter(|g| g.date >= midnight).collect();
    let cur = &m["current"];
    let peak = &m["peak"];
    json!({
        "name": m["account"]["name"],
        "tag": m["account"]["tag"],
        "tier": cur["tier"]["id"].as_i64().unwrap_or(0),
        "tierName": cur["tier"]["name"].as_str().unwrap_or("Unrated"),
        "rr": cur["rr"].as_i64().unwrap_or(0),
        "lastChange": cur["last_change"].as_i64(),
        "elo": cur["elo"].as_i64(),
        "leaderboard": cur["leaderboard_placement"]["rank"].as_i64(),
        "needed": cur["games_needed_for_rating"].as_i64().unwrap_or(0),
        "peak": if peak.is_object() {
            json!({ "tier": peak["tier"]["id"], "tierName": peak["tier"]["name"], "rr": peak["rr"], "season": peak["season"]["short"] })
        } else {
            Value::Null
        },
        "wins": today.iter().filter(|g| g.change > 0).count(),
        "losses": today.iter().filter(|g| g.change < 0).count(),
        "draws": today.iter().filter(|g| g.change == 0).count(),
        "todayRR": today.iter().map(|g| g.change).sum::<i64>(),
    })
}

/// "Name#TAG" -> (name, tag)
pub fn split_riot_id(id: &str) -> Option<(&str, &str)> {
    let (n, t) = id.split_once('#')?;
    let (n, t) = (n.trim(), t.trim());
    (!n.is_empty() && !t.is_empty()).then_some((n, t))
}

/// Keys look like HDEV-xxxxxxxx-xxxx-…: letters, digits and dashes.
pub fn key_looks_valid(k: &str) -> bool {
    (8..=128).contains(&k.len()) && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

// ---------------- key on disk, encrypted for this Windows account ----------------

fn key_file() -> std::path::PathBuf {
    crate::settings::data_dir().join("valorant.dat")
}

pub fn load_key() -> Option<String> {
    let raw = fs::read(key_file()).ok()?;
    String::from_utf8(crate::win32::unprotect(&raw)?).ok()
}

pub fn save_key(k: &str) -> bool {
    let Some(enc) = crate::win32::protect(k.as_bytes()) else { return false };
    let _ = fs::create_dir_all(crate::settings::data_dir());
    fs::write(key_file(), enc).is_ok()
}

pub fn delete_key() {
    let _ = fs::remove_file(key_file());
}

/// Opens the HenrikDev dashboard (where keys are made) in the default browser.
pub fn open_dashboard() {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", DASHBOARD])
        .creation_flags(0x0800_0000)
        .spawn();
}
