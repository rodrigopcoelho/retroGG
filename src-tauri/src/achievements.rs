//! RetroAchievements: the official Web API (username + web API key) for reading progress,
//! and a one-time login exchange for the token RetroArch uses to unlock achievements while
//! playing. The password itself is never stored.

use crate::consoles::ConsoleDef;
use crate::error::{AppError, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

const API: &str = "https://retroachievements.org/API";
const CONNECT: &str = "https://retroachievements.org/dorequest.php";
pub const MEDIA: &str = "https://media.retroachievements.org";

pub struct Client {
    http: &'static reqwest::blocking::Client,
    pub user: String,
    key: String,
}

/// One HTTP client for the whole app run (connection pool and TLS setup are reused).
fn http() -> &'static reqwest::blocking::Client {
    static CLIENT: std::sync::OnceLock<reqwest::blocking::Client> = std::sync::OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::blocking::Client::builder()
            .user_agent(concat!("retroGG/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_default()
    })
}

/// Spaces RetroAchievements requests out so a big library never trips the rate limit.
fn throttle() {
    static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    let gap = Duration::from_millis(400);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = *last {
        let since = t.elapsed();
        if since < gap {
            std::thread::sleep(gap - since);
        }
    }
    *last = Some(std::time::Instant::now());
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub user: String,
    pub total_points: i64,
    pub total_true_points: i64,
    pub user_pic: Option<String>,
    pub rich_presence: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Achievement {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub points: i64,
    pub badge_url: String,
    pub badge_locked_url: String,
    pub earned_at: Option<String>,
    pub earned_hardcore_at: Option<String>,
    pub display_order: i64,
    pub kind: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameProgress {
    pub game_id: i64,
    pub title: String,
    pub console_name: Option<String>,
    pub icon_url: Option<String>,
    pub box_art_url: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub genre: Option<String>,
    pub released: Option<String>,
    pub total: i64,
    pub unlocked: i64,
    pub unlocked_hardcore: i64,
    pub points_total: i64,
    pub points_earned: i64,
    pub achievements: Vec<Achievement>,
    pub fetched_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentUnlock {
    pub game_id: i64,
    pub game_title: String,
    pub title: String,
    pub description: String,
    pub points: i64,
    pub badge_url: String,
    pub date: String,
    pub hardcore: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletionEntry {
    pub game_id: i64,
    pub title: String,
    pub max_possible: i64,
    pub num_awarded: i64,
    pub num_awarded_hardcore: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListedGame {
    #[serde(rename = "ID")]
    pub id: i64,
    #[serde(rename = "Title")]
    pub title: String,
    #[serde(rename = "Hashes", default)]
    pub hashes: Vec<String>,
    #[serde(rename = "NumAchievements", default)]
    pub num_achievements: i64,
}

fn s(v: &Value, k: &str) -> Option<String> {
    match v.get(k)? {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn n(v: &Value, k: &str) -> i64 {
    match v.get(k) {
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0),
        Some(Value::String(s)) => s.parse().unwrap_or(0),
        _ => 0,
    }
}

fn media(path: Option<String>) -> Option<String> {
    path.map(|p| {
        if p.starts_with("http") {
            p
        } else {
            format!("{MEDIA}{p}")
        }
    })
}

impl Client {
    pub fn new(user: &str, key: &str) -> Self {
        Client {
            http: http(),
            user: user.to_string(),
            key: key.to_string(),
        }
    }

    fn get(&self, endpoint: &str, params: &[(&str, String)]) -> Result<Value> {
        throttle();
        let mut q: Vec<(&str, String)> = vec![("y", self.key.clone())];
        q.extend_from_slice(params);
        let resp = self
            .http
            .get(format!("{API}/{endpoint}"))
            .query(&q)
            .send()?;
        let status = resp.status();
        if status.as_u16() == 401 || status.as_u16() == 403 {
            return Err(AppError::msg("RetroAchievements rejected the web API key. Check it at retroachievements.org › Settings."));
        }
        if status.as_u16() == 429 {
            return Err(AppError::msg(
                "RetroAchievements is rate-limiting requests. Try again in a minute.",
            ));
        }
        if !status.is_success() {
            return Err(AppError::msg(format!(
                "RetroAchievements answered with an error ({status})."
            )));
        }
        Ok(resp.json()?)
    }

    pub fn profile(&self) -> Result<Profile> {
        let v = self.get("API_GetUserProfile.php", &[("u", self.user.clone())])?;
        if v.get("User").is_none() {
            return Err(AppError::msg(
                "That RetroAchievements username wasn't found.",
            ));
        }
        Ok(Profile {
            user: s(&v, "User").unwrap_or_else(|| self.user.clone()),
            total_points: n(&v, "TotalPoints"),
            total_true_points: n(&v, "TotalTruePoints"),
            user_pic: media(s(&v, "UserPic")),
            rich_presence: s(&v, "RichPresenceMsg"),
        })
    }

    pub fn game_progress(&self, game_id: i64) -> Result<GameProgress> {
        let v = self.get(
            "API_GetGameInfoAndUserProgress.php",
            &[
                ("g", game_id.to_string()),
                ("u", self.user.clone()),
                ("a", "1".into()),
            ],
        )?;
        let mut achievements: Vec<Achievement> = v
            .get("Achievements")
            .and_then(Value::as_object)
            .map(|m| {
                m.values()
                    .map(|a| {
                        let badge = s(a, "BadgeName").unwrap_or_default();
                        Achievement {
                            id: n(a, "ID"),
                            title: s(a, "Title").unwrap_or_default(),
                            description: s(a, "Description").unwrap_or_default(),
                            points: n(a, "Points"),
                            badge_url: format!("{MEDIA}/Badge/{badge}.png"),
                            badge_locked_url: format!("{MEDIA}/Badge/{badge}_lock.png"),
                            earned_at: s(a, "DateEarned"),
                            earned_hardcore_at: s(a, "DateEarnedHardcore"),
                            display_order: n(a, "DisplayOrder"),
                            kind: s(a, "type"),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        achievements.sort_by_key(|a| (a.display_order, a.id));
        let points_total = achievements.iter().map(|a| a.points).sum();
        let points_earned = achievements
            .iter()
            .filter(|a| a.earned_at.is_some())
            .map(|a| a.points)
            .sum();
        Ok(GameProgress {
            game_id,
            title: s(&v, "Title").unwrap_or_default(),
            console_name: s(&v, "ConsoleName"),
            icon_url: media(s(&v, "ImageIcon")),
            box_art_url: media(s(&v, "ImageBoxArt")),
            developer: s(&v, "Developer"),
            publisher: s(&v, "Publisher"),
            genre: s(&v, "Genre"),
            released: s(&v, "Released"),
            total: n(&v, "NumAchievements").max(achievements.len() as i64),
            unlocked: n(&v, "NumAwardedToUser"),
            unlocked_hardcore: n(&v, "NumAwardedToUserHardcore"),
            points_total,
            points_earned,
            achievements,
            fetched_at: crate::db::now(),
        })
    }

    pub fn recent(&self, minutes: u32) -> Result<Vec<RecentUnlock>> {
        let v = self.get(
            "API_GetUserRecentAchievements.php",
            &[("u", self.user.clone()), ("m", minutes.to_string())],
        )?;
        Ok(v.as_array()
            .map(|a| {
                a.iter()
                    .map(|x| RecentUnlock {
                        game_id: n(x, "GameID"),
                        game_title: s(x, "GameTitle").unwrap_or_default(),
                        title: s(x, "Title").unwrap_or_default(),
                        description: s(x, "Description").unwrap_or_default(),
                        points: n(x, "Points"),
                        badge_url: media(s(x, "BadgeURL")).unwrap_or_default(),
                        date: s(x, "Date").unwrap_or_default(),
                        hardcore: n(x, "HardcoreMode") == 1,
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    /// Progress for every game the user has played, in one request (for library badges).
    pub fn completion(&self) -> Result<Vec<CompletionEntry>> {
        let v = self.get(
            "API_GetUserCompletionProgress.php",
            &[("u", self.user.clone()), ("c", "500".into())],
        )?;
        let results = v
            .get("Results")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        Ok(results
            .iter()
            .map(|x| CompletionEntry {
                game_id: n(x, "GameID"),
                title: s(x, "Title").unwrap_or_default(),
                max_possible: n(x, "MaxPossible"),
                num_awarded: n(x, "NumAwarded"),
                num_awarded_hardcore: n(x, "NumAwardedHardcore"),
            })
            .collect())
    }

    /// All games with achievements for a console, including their ROM hashes. Cached on disk
    /// for a week because it's large and rarely changes.
    pub fn game_list(&self, console: &ConsoleDef, cache_dir: &Path) -> Result<Vec<ListedGame>> {
        let Some(cid) = console.ra_id else {
            return Ok(vec![]);
        };
        let cache = cache_dir.join(format!("gamelist_{cid}.json"));
        let fresh = std::fs::metadata(&cache)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age < Duration::from_secs(7 * 24 * 3600));
        if fresh {
            if let Ok(list) = serde_json::from_slice(&std::fs::read(&cache)?) {
                return Ok(list);
            }
        }
        let v = self.get(
            "API_GetGameList.php",
            &[("i", cid.to_string()), ("h", "1".into()), ("f", "1".into())],
        )?;
        let list: Vec<ListedGame> = serde_json::from_value(v).unwrap_or_default();
        std::fs::write(&cache, serde_json::to_vec(&list)?)?;
        Ok(list)
    }
}

/// Exchanges the password for the token RetroArch needs. Called once; the password is dropped.
pub fn retroarch_token(user: &str, password: &str) -> Result<String> {
    let resp: Value = http()
        .post(CONNECT)
        .form(&[("r", "login2"), ("u", user), ("p", password)])
        .send()?
        .json()?;
    if resp.get("Success").and_then(Value::as_bool) == Some(true) {
        if let Some(t) = s(&resp, "Token") {
            return Ok(t);
        }
    }
    Err(AppError::msg(s(&resp, "Error").unwrap_or_else(|| {
        "RetroAchievements didn't accept that username and password.".into()
    })))
}

/// Matches a ROM to a RetroAchievements game: by hash first, then by normalised title.
pub fn match_game(list: &[ListedGame], ra_hash: Option<&str>, title: &str) -> Option<i64> {
    if let Some(h) = ra_hash {
        if let Some(g) = list
            .iter()
            .find(|g| g.hashes.iter().any(|x| x.eq_ignore_ascii_case(h)))
        {
            return Some(g.id);
        }
    }
    let want = crate::identify::normalize_title(title);
    let candidates: HashMap<String, i64> = list
        .iter()
        .filter(|g| !g.title.starts_with('~'))
        .map(|g| (crate::identify::normalize_title(&g.title), g.id))
        .collect();
    candidates.get(&want).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_hash_before_title() {
        let list = vec![
            ListedGame {
                id: 1,
                title: "Super Mario World".into(),
                hashes: vec!["abc".into()],
                num_achievements: 10,
            },
            ListedGame {
                id: 2,
                title: "~Hack~ Super Mario World".into(),
                hashes: vec!["def".into()],
                num_achievements: 5,
            },
            ListedGame {
                id: 3,
                title: "Legend of Zelda, The: A Link to the Past".into(),
                hashes: vec![],
                num_achievements: 5,
            },
        ];
        assert_eq!(match_game(&list, Some("DEF"), "whatever"), Some(2));
        assert_eq!(
            match_game(&list, Some("zzz"), "Super Mario World (USA)"),
            Some(1)
        );
        assert_eq!(
            match_game(&list, None, "The Legend of Zelda: A Link to the Past"),
            Some(3)
        );
        assert_eq!(match_game(&list, None, "Unknown Game"), None);
    }

    #[test]
    fn parses_progress_payload_shapes() {
        let v: Value =
            serde_json::json!({"NumAchievements": "3", "Title": "X", "ImageIcon": "/Images/1.png"});
        assert_eq!(n(&v, "NumAchievements"), 3);
        assert_eq!(
            media(s(&v, "ImageIcon")).unwrap(),
            "https://media.retroachievements.org/Images/1.png"
        );
    }
}
