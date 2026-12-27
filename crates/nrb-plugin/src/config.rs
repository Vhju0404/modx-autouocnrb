//! Single-Source-of-Truth (`SSOT`) NRB configuration shared between QLTK, IPC, and `NrbWishPlugin`.

use nro_modkit::{parse_bool, parse_int, ModConfig};
use serde::{Deserialize, Serialize};

use crate::constants::{DEFAULT_DROP_IDS, ITEM_NRB_POUCH, NRB_STAR_IDS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[repr(u8)]
pub enum WishMode {
    PetSkill = 1,
    Intrinsic = 2,
    #[default]
    SuperGod = 3,
    BlackGohanRose = 4,
    CandyNoel = 5,
    /// Wish 7: "Giảm 200 triệu sức mạnh bản thân (yêu cầu trên 40 tỷ sức mạnh)."
    /// Numbered `7` (1-to-1 with game menu, leaving `6` strictly for 1-time 1200 Hồng Ngọc).
    ReducePower = 7,
}

impl WishMode {
    pub fn try_from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::PetSkill),
            2 => Some(Self::Intrinsic),
            3 => Some(Self::SuperGod),
            4 => Some(Self::BlackGohanRose),
            5 => Some(Self::CandyNoel),
            7 => Some(Self::ReducePower),
            _ => None,
        }
    }

    pub fn from_u8(v: u8) -> Self {
        Self::try_from_u8(v).unwrap_or(Self::SuperGod)
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::PetSkill => "Đổi chiêu 3 & 4 Đệ tử",
            Self::Intrinsic => "Thay đổi Nội tại",
            Self::SuperGod => "Cải trang Siêu Thần (90d)",
            Self::BlackGohanRose => "Black Gohan Rose (90d)",
            Self::CandyNoel => "Đeo lưng Kẹo Noel",
            Self::ReducePower => "Giảm 200tr SM (> 40 tỉ)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NrbConfig {
    pub enabled: bool,
    pub auto_open_pouch: bool,
    pub auto_drop_timed: bool,
    pub prefer_wish6: bool,
    pub session_wish_limit: u32,
    pub zone_low_pop: bool,
    pub avoid_boss: bool,
    pub fixed_zone_enabled: bool,
    pub fixed_zone: i8,
    pub wish_mode: u8,
    pub pet_keep_s3_on: bool,
    pub pet_keep_s3_tpl: i8,
    pub pet_keep_s4_on: bool,
    pub pet_keep_s4_tpl: i8,
    pub intrinsic_target: String,
    pub intrinsic_min_pct: i32,
    /// Optional Wish 7 stop threshold in billions of power (`0` = no custom floor; stops at `<= 40B` or session limit).
    pub wish7_stop_power_b: u32,
    pub sell_ids: Vec<i16>,
    pub store_ids: Vec<i16>,
    pub drop_ids: Vec<i16>,
    pub wish_menu_index_override: i8,
    // Persisted counters synced with QLTK vault
    pub daily_date: String,
    pub daily_wishes: u32,
    pub total_wishes: u32,
    pub wish6_done: bool,
    pub next_wish_at_ms: i64,
}

impl Default for NrbConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            auto_open_pouch: true,
            auto_drop_timed: true,
            prefer_wish6: true,
            session_wish_limit: 0,
            zone_low_pop: true,
            avoid_boss: false,
            fixed_zone_enabled: false,
            fixed_zone: 0,
            wish_mode: WishMode::SuperGod.as_u8(),
            pet_keep_s3_on: false,
            pet_keep_s3_tpl: 8,
            pet_keep_s4_on: true,
            pet_keep_s4_tpl: 19,
            intrinsic_target: "nm_heal".to_string(),
            intrinsic_min_pct: 15,
            wish7_stop_power_b: 0,
            sell_ids: Vec::new(),
            store_ids: Vec::new(),
            drop_ids: DEFAULT_DROP_IDS.to_vec(),
            wish_menu_index_override: -1,
            daily_date: String::new(),
            daily_wishes: 0,
            total_wishes: 0,
            wish6_done: false,
            next_wish_at_ms: 0,
        }
    }
}

impl NrbConfig {
    pub fn mode(&self) -> WishMode {
        WishMode::from_u8(self.wish_mode)
    }

    /// Enforce single-source-of-truth invariants across QLTK, HTTP API, and client plugin.
    pub fn normalize(&mut self) {
        self.wish_mode = WishMode::from_u8(self.wish_mode).as_u8();
        self.fixed_zone = self.fixed_zone.clamp(0, 99);
        if self.fixed_zone_enabled {
            self.avoid_boss = false;
        }
        self.intrinsic_min_pct = self.intrinsic_min_pct.clamp(0, 500);
        self.wish7_stop_power_b = self.wish7_stop_power_b.min(999);
        self.session_wish_limit = self.session_wish_limit.min(999);
        self.daily_wishes = self.daily_wishes.min(999);
        self.wish_menu_index_override = self.wish_menu_index_override.clamp(-1, 20);
        if self.next_wish_at_ms < 0 {
            self.next_wish_at_ms = 0;
        }
        self.sell_ids = sanitize_id_list(&self.sell_ids);
        self.store_ids = sanitize_id_list(&self.store_ids);
        self.drop_ids = sanitize_id_list(&self.drop_ids);
    }

    pub fn from_mod_config(mc: &ModConfig) -> Self {
        let raw_json = mc.get_extra("nrbConfig", "");
        let mut cfg = if !raw_json.trim().is_empty() {
            serde_json::from_str::<Self>(&raw_json).unwrap_or_default()
        } else {
            Self::default()
        };
        if let Some(v) = non_empty(mc, "nrbEnabled") {
            cfg.enabled = parse_bool(&v, cfg.enabled);
        }
        if let Some(v) = non_empty(mc, "nrbWishMode") {
            cfg.wish_mode = parse_int(&v, cfg.wish_mode as i32) as u8;
        }
        if let Some(v) = non_empty(mc, "nrbSessionLimit") {
            cfg.session_wish_limit = parse_int(&v, cfg.session_wish_limit as i32).max(0) as u32;
        }
        if let Some(v) = non_empty(mc, "nrbAutoOpenPouch") {
            cfg.auto_open_pouch = parse_bool(&v, cfg.auto_open_pouch);
        }
        if let Some(v) = non_empty(mc, "nrbAutoDropTimed") {
            cfg.auto_drop_timed = parse_bool(&v, cfg.auto_drop_timed);
        }
        if let Some(v) = non_empty(mc, "nrbPreferWish6") {
            cfg.prefer_wish6 = parse_bool(&v, cfg.prefer_wish6);
        }
        if let Some(v) = non_empty(mc, "nrbWish7StopPowerB") {
            cfg.wish7_stop_power_b = parse_int(&v, cfg.wish7_stop_power_b as i32).max(0) as u32;
        }
        if let Some(v) = non_empty(mc, "nrbSellIds") {
            cfg.sell_ids = parse_id_list(&v);
        }
        if let Some(v) = non_empty(mc, "nrbStoreIds") {
            cfg.store_ids = parse_id_list(&v);
        }
        if let Some(v) = non_empty(mc, "nrbDropIds") {
            cfg.drop_ids = parse_id_list(&v);
        }
        if let Some(v) = non_empty(mc, "nrbDailyWishes") {
            cfg.daily_wishes = parse_int(&v, cfg.daily_wishes as i32).max(0) as u32;
        }
        if let Some(v) = non_empty(mc, "nrbTotalWishes") {
            cfg.total_wishes = parse_int(&v, cfg.total_wishes as i32).max(0) as u32;
        }
        if let Some(v) = non_empty(mc, "nrbWish6Done") {
            cfg.wish6_done = parse_bool(&v, cfg.wish6_done);
        }
        if let Some(v) = non_empty(mc, "nrbDailyDate") {
            cfg.daily_date = v;
        }
        cfg.normalize();
        cfg
    }
}

fn non_empty(mc: &ModConfig, key: &str) -> Option<String> {
    let v = mc.get_extra(key, "");
    if v.trim().is_empty() { None } else { Some(v) }
}

/// Parses comma/space separated IDs and inclusive ranges (`220-226, 457`).
pub fn parse_id_list(raw: &str) -> Vec<i16> {
    let mut out = Vec::new();
    for tok in raw.split(|c: char| c == ',' || c == ';' || c.is_whitespace()) {
        let t = tok.trim();
        if t.is_empty() {
            continue;
        }
        if let Some((a, b)) = t.split_once('-') {
            if let (Ok(lo), Ok(hi)) = (a.trim().parse::<i32>(), b.trim().parse::<i32>()) {
                let (start, end) = if lo <= hi { (lo, hi) } else { (hi, lo) };
                for id in start.max(0)..=end.min(i16::MAX as i32) {
                    if out.len() >= 512 {
                        break;
                    }
                    out.push(id as i16);
                }
                continue;
            }
        }
        if let Ok(id) = t.parse::<i32>() {
            if (0..=i16::MAX as i32).contains(&id) && out.len() < 512 {
                out.push(id as i16);
            }
        }
    }
    sanitize_id_list(&out)
}

pub fn format_id_list(ids: &[i16]) -> String {
    ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(", ")
}

/// Deduplicates, caps length, and strips sacred NRB items (`1958`, `925..=931`).
pub fn sanitize_id_list(ids: &[i16]) -> Vec<i16> {
    let mut out = Vec::with_capacity(ids.len().min(512));
    for &id in ids {
        if id < 0 || id == ITEM_NRB_POUCH || NRB_STAR_IDS.contains(&id) {
            continue;
        }
        if !out.contains(&id) && out.len() < 512 {
            out.push(id);
        }
    }
    out
}
