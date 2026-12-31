//! SSOT data models shared by `qltk-rs` vault, HTTP API, Hub IPC, and `frontend/js/*`.

use nrb_plugin::NrbConfig;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AccountEntry {
    pub id: String,
    pub username: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub password_enc: String,
    pub server_index: i32,
    pub note: String,
    pub proxy_spec: String,
    pub target_fps: i32,
    pub game_speed: f64,
    pub launch_mode: String, // "hidden" | "visible"
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub last_intrinsic: String,
    pub nrb: NrbConfig,
}

impl Default for AccountEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            username: String::new(),
            password_enc: String::new(),
            server_index: 0,
            note: String::new(),
            proxy_spec: String::new(),
            target_fps: 30,
            game_speed: 1.0,
            launch_mode: "hidden".to_string(),
            last_intrinsic: String::new(),
            nrb: NrbConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ProxyEntry {
    pub id: String,
    pub raw: String,
    pub live: bool,
    pub checked: bool,
    pub ping_ms: i32,
    pub note: String,
}

impl Default for ProxyEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            raw: String::new(),
            live: true,
            checked: false,
            ping_ms: -1,
            note: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WishHistoryEntry {
    pub time: String,
    pub account: String,
    pub server_name: String,
    pub wish_mode: u8,
    pub status: String, // "WISH" | "DONE" | "ERROR"
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GlobalSettings {
    pub max_threads: usize,
    pub default_mode: String, // "hidden" | "visible"
    pub stagger_ms: u64,
    pub tab_width: i32,
    pub tab_height: i32,
    pub auto_close_on_done: bool,
    pub assets_dir: String,
    pub captcha_auto_solve: bool,
    pub captcha_url: String,
    pub captcha_api_key: String,
}

impl Default for GlobalSettings {
    fn default() -> Self {
        Self {
            max_threads: 5,
            default_mode: "hidden".to_string(),
            stagger_ms: 800,
            tab_width: 480,
            tab_height: 320,
            auto_close_on_done: true,
            assets_dir: String::new(),
            captcha_auto_solve: true,
            captcha_url: crate::captcha::DEFAULT_API_URL.to_string(),
            captcha_api_key: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PersistedState {
    pub accounts: Vec<AccountEntry>,
    pub proxies: Vec<ProxyEntry>,
    pub settings: GlobalSettings,
    pub default_nrb: NrbConfig,
    pub last_daily_date: String,
    pub history: Vec<WishHistoryEntry>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchSnapshot {
    pub running: bool,
    pub mode: String,
    pub max_threads: usize,
    pub from_idx: usize,
    pub to_idx: usize,
    pub active_count: usize,
    pub status_text: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyView {
    pub id: String,
    pub scheme: String,
    pub masked: String,
    pub raw: String,
    pub live: bool,
    pub checked: bool,
    pub ping_ms: i32,
    pub assigned_count: usize,
    pub note: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeAccountView {
    pub id: String,
    pub username: String,
    pub server_index: i32,
    pub server_name: String,
    pub note: String,
    pub proxy_masked: String,
    pub has_proxy: bool,
    pub target_fps: i32,
    pub game_speed: f64,
    pub launch_mode: String,
    pub status: String, // "stopped" | "starting" | "running" | "done" | "error"
    pub desired_run: bool,
    pub active_mode: String,
    pub in_game: bool,
    pub char_name: String,
    pub map_id: i32,
    pub map_name: String,
    pub zone_id: i8,
    pub power: i64,
    pub nrb_state: String,
    pub reason: String,
    pub is_error: bool,
    pub pouch_qty: i32,
    pub free_slots: usize,
    pub session_wishes: u32,
    pub daily_wishes: u32,
    pub total_wishes: u32,
    pub wish6_done: bool,
    pub next_wish_at_ms: i64,
    pub intrinsic: String,
    pub pet_skills: Vec<i16>,
    pub nrb: NrbConfig,
}

#[derive(Debug, Clone, Default)]
pub struct RuntimeSlot {
    pub status: String,
    pub desired_run: bool,
    pub session_gen: u64,
    pub active_mode: String,
    pub child_pid: u32,
    pub in_game: bool,
    pub char_name: String,
    pub map_id: i32,
    pub map_name: String,
    pub zone_id: i8,
    pub power: i64,
    pub nrb_state: String,
    pub reason: String,
    pub is_error: bool,
    pub pouch_qty: i32,
    pub free_slots: usize,
    pub session_wishes: u32,
    pub intrinsic: String,
    pub pet_skills: Vec<i16>,
    pub last_seen_ms: i64,
    pub last_menu_dump: String,
}

impl RuntimeSlot {
    pub fn idle() -> Self {
        Self {
            status: "stopped".to_string(),
            map_id: -1,
            zone_id: -1,
            ..Default::default()
        }
    }
}

pub fn mask_proxy(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return String::new();
    }
    if let Some(scheme_pos) = t.find("://") {
        let scheme = &t[..scheme_pos];
        let rest = &t[scheme_pos + 3..];
        if let Some(at) = rest.rfind('@') {
            return format!("{}://***@{}", scheme, &rest[at + 1..]);
        }
        return t.to_string();
    }
    let parts: Vec<&str> = t.split(':').collect();
    if parts.len() >= 4 {
        return format!("{}:{}:***", parts[0], parts[1]);
    }
    t.to_string()
}

pub fn current_date_ymd() -> String {
    let (y, m, d, _, _, _) = vn_datetime_parts();
    format!("{:04}-{:02}-{:02}", y, m, d)
}

pub fn format_vn_hms() -> String {
    let (_, _, _, h, mi, s) = vn_datetime_parts();
    format!("{:02}:{:02}:{:02}", h, mi, s)
}

pub fn format_vn_ymdhms() -> String {
    let (y, m, d, h, mi, s) = vn_datetime_parts();
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", y, m, d, h, mi, s)
}

fn vn_datetime_parts() -> (i64, u32, u32, u32, u32, u32) {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + 7 * 3600;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400) as u32;
    let (y, m, d) = civil_from_days(days);
    (y, m, d, rem / 3600, (rem % 3600) / 60, rem % 60)
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

pub fn now_unix_ms() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
