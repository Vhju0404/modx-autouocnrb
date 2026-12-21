//! SSOT pure predicates for NRB wishing, HSD safety, pet skills, intrinsics, bosses, and menus.

use std::collections::HashSet;

use nro_modkit::fold_vi;
use nro_state::{InventoryState, ItemSlot, PetState, WorldMapState, ZoneEntry};

use crate::config::{NrbConfig, WishMode};
use crate::constants::{
    resolve_pet_skill_tpl_fallback, HSD_OPTION_IDS, INTRINSIC_CATALOG, ITEM_BLACK_GOHAN_ROSE,
    ITEM_CANDY_NOEL, ITEM_NRB_POUCH, ITEM_SUPER_GOD_IDS, NRB_STAR_IDS, WISH6_MIN_COUNT,
    WISH6_MIN_POWER,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanActionKind {
    SellUron,
    StoreHome,
    DropItem,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CleanCandidate {
    pub kind: CleanActionKind,
    pub bag_index: i8,
    pub template_id: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerNoticeKind {
    None,
    DailyLimit,
    CooldownSecs(i64),
    BagFull,
    WishSuccess,
    ZoneBusy,
}

#[inline]
pub fn is_protected_nrb_item(tpl_id: i16) -> bool {
    tpl_id == ITEM_NRB_POUCH || NRB_STAR_IDS.contains(&tpl_id)
}

/// Returns `true` ONLY when item carries an explicit expiry option (`93/63/64/252/264`).
/// Permanent items (including permanent Kẹo Noel `1760`) return `false`.
pub fn is_timed_item(item: &ItemSlot) -> bool {
    item.options.iter().any(|o| HSD_OPTION_IDS.contains(&o.id))
}

/// Returns `true` when item is a PERMANENT Kẹo Noel (`1760`) without any expiry option.
pub fn is_permanent_candy_noel(item: &ItemSlot) -> bool {
    item.template_id == ITEM_CANDY_NOEL && item.quantity > 0 && !is_timed_item(item)
}

/// Returns `true` when bag contains at least one permanent Kẹo Noel (`1760`).
pub fn has_permanent_candy_noel(inv: &InventoryState) -> bool {
    inv.bag
        .iter()
        .flatten()
        .any(is_permanent_candy_noel)
}

/// Returns `true` for temporary wish rewards eligible for automatic drop (`591/905/907/911/883/1760` + HSD opt).
pub fn is_timed_wish_reward(item: &ItemSlot) -> bool {
    let is_reward_tpl = ITEM_SUPER_GOD_IDS.contains(&item.template_id)
        || item.template_id == ITEM_BLACK_GOHAN_ROSE
        || item.template_id == ITEM_CANDY_NOEL;
    is_reward_tpl && is_timed_item(item)
}

pub fn has_full_nrb_set(inv: &InventoryState) -> bool {
    NRB_STAR_IDS.iter().all(|&id| inv.bag_qty(id) >= 1)
}

pub fn missing_nrb_star_count(inv: &InventoryState) -> usize {
    NRB_STAR_IDS.iter().filter(|&&id| inv.bag_qty(id) < 1).count()
}

pub fn find_bag_slot_by_tpl(inv: &InventoryState, tpl_id: i16) -> Option<i8> {
    for (idx, slot) in inv.bag.iter().enumerate() {
        if let Some(it) = slot.as_ref() {
            if it.template_id == tpl_id && it.quantity > 0 {
                return Some(bag_wire_index(idx, it));
            }
        }
    }
    None
}

#[inline]
pub fn bag_wire_index(vec_idx: usize, _slot: &ItemSlot) -> i8 {
    // TeaMobi `arrItemBag` protocol always addresses slots by array index (`0..bag.len()`).
    vec_idx.min(i8::MAX as usize) as i8
}

pub fn find_timed_reward_to_drop(
    inv: &InventoryState,
    blocked: &HashSet<(i8, i16)>,
) -> Option<(i8, i16)> {
    for (idx, slot) in inv.bag.iter().enumerate() {
        let Some(it) = slot.as_ref() else { continue };
        if it.quantity <= 0 || !is_timed_wish_reward(it) {
            continue;
        }
        let wire_idx = bag_wire_index(idx, it);
        if !blocked.contains(&(wire_idx, it.template_id)) {
            return Some((wire_idx, it.template_id));
        }
    }
    None
}

/// Priority clean-bag selector: Sell (Uron) -> Store (Home chest) -> Drop (ID list).
pub fn find_next_clean_candidate(
    inv: &InventoryState,
    cfg: &NrbConfig,
    unsellable: &HashSet<(i8, i16)>,
    unstorable: &HashSet<(i8, i16)>,
    undroppable: &HashSet<(i8, i16)>,
) -> Option<CleanCandidate> {
    let box_has_space = !inv.box_synced || inv.free_box_slots() > 0;
    for (kind, ids, blocked) in [
        (CleanActionKind::SellUron, &cfg.sell_ids, unsellable),
        (CleanActionKind::StoreHome, &cfg.store_ids, unstorable),
        (CleanActionKind::DropItem, &cfg.drop_ids, undroppable),
    ] {
        if ids.is_empty() || (kind == CleanActionKind::StoreHome && !box_has_space) {
            continue;
        }
        for (idx, slot) in inv.bag.iter().enumerate() {
            let Some(it) = slot.as_ref() else { continue };
            if it.quantity <= 0 || is_protected_nrb_item(it.template_id) {
                continue;
            }
            if !ids.contains(&it.template_id) {
                continue;
            }
            let wire_idx = bag_wire_index(idx, it);
            if !blocked.contains(&(wire_idx, it.template_id)) {
                return Some(CleanCandidate {
                    kind,
                    bag_index: wire_idx,
                    template_id: it.template_id,
                });
            }
        }
    }
    None
}

pub fn should_prefer_wish6(cfg: &NrbConfig, power: i64) -> bool {
    cfg.prefer_wish6
        && !cfg.wish6_done
        && cfg.total_wishes >= WISH6_MIN_COUNT
        && power >= WISH6_MIN_POWER
}

/// Returns `true` when pet skills satisfy configured S3/S4 keep conditions.
/// If both S3 and S4 are checked, BOTH must match (`AND`). If neither is checked, returns `false`.
pub fn match_pet_skills<F>(pet: &PetState, cfg: &NrbConfig, resolve_tpl: F) -> bool
where
    F: Fn(i16) -> Option<i8>,
{
    if !pet.has_pet || (!cfg.pet_keep_s3_on && !cfg.pet_keep_s4_on) {
        return false;
    }
    let tpl_at = |slot_idx: usize| -> Option<i8> {
        let sk = pet.skills.get(slot_idx)?;
        if sk.skill_id < 0 {
            return None;
        }
        resolve_tpl(sk.skill_id).or_else(|| resolve_pet_skill_tpl_fallback(sk.skill_id))
    };
    let s3_ok = !cfg.pet_keep_s3_on || tpl_at(2) == Some(cfg.pet_keep_s3_tpl);
    let s4_ok = !cfg.pet_keep_s4_on || tpl_at(3) == Some(cfg.pet_keep_s4_tpl);
    s3_ok && s4_ok
}

/// Extracts the percentage integer attached to `%` from server intrinsic info text.
pub fn extract_intrinsic_pct(info: &str) -> Option<i32> {
    let bytes = info.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'%' {
            let mut end = i;
            while end > 0 && bytes[end - 1].is_ascii_whitespace() {
                end -= 1;
            }
            let mut start = end;
            while start > 0 && bytes[start - 1].is_ascii_digit() {
                start -= 1;
            }
            if start < end {
                if let Ok(val) = info[start..end].parse::<i32>() {
                    return Some(val);
                }
            }
        }
    }
    None
}

pub fn match_intrinsic(info: &str, target_key_or_text: &str, min_pct: i32) -> bool {
    let target = target_key_or_text.trim();
    if info.trim().is_empty() || target.is_empty() {
        return false;
    }
    let folded_info = fold_vi(info);
    let phrase = INTRINSIC_CATALOG
        .iter()
        .find(|c| c.key.eq_ignore_ascii_case(target) || fold_vi(c.label) == fold_vi(target))
        .map(|c| fold_vi(c.match_phrase))
        .unwrap_or_else(|| fold_vi(target));
    if phrase.is_empty() || !folded_info.contains(&phrase) {
        return false;
    }
    if min_pct <= 0 {
        return true;
    }
    extract_intrinsic_pct(info).map(|p| p >= min_pct).unwrap_or(false)
}

const PASSIVE_EVENT_KEYWORDS: &[&str] = &[
    "onggianoel",
    "tuanloc",
    "nguoituyet",
    "trongtai",
    "rongbang",
    "rongthan",
    "popo",
    "quylao",
    "chichi",
    "santa",
    "lytieunuong",
];

pub fn find_hostile_boss_name(world: &WorldMapState) -> Option<String> {
    for c in &world.others {
        if c.is_die || c.type_pk != 5 {
            continue;
        }
        let f = fold_vi(&c.name);
        if PASSIVE_EVENT_KEYWORDS.iter().any(|kw| f.contains(kw)) {
            continue;
        }
        return Some(if c.name.is_empty() {
            format!("Char#{}", c.char_id)
        } else {
            c.name.clone()
        });
    }
    for m in &world.mobs {
        if !m.is_die && m.is_boss {
            return Some(format!("MobBoss#{}", m.mob_id));
        }
    }
    None
}

pub fn has_boss_in_zone(world: &WorldMapState) -> bool {
    find_hostile_boss_name(world).is_some()
}

pub fn pick_target_zone(
    zones: &[ZoneEntry],
    cur_zone: i8,
    bad_zones: &HashSet<i8>,
    cfg: &NrbConfig,
) -> Option<i8> {
    if cfg.fixed_zone_enabled {
        return Some(cfg.fixed_zone);
    }
    // Never bounce zones unnecessarily when the current zone is already clean & quiet (<= 3 players).
    if !bad_zones.contains(&cur_zone) {
        if let Some(cur) = zones.iter().find(|z| z.zone_id == cur_zone) {
            if !cfg.zone_low_pop || cur.num_players <= 3 {
                return Some(cur_zone);
            }
        }
    }
    let mut best: Option<(i8, i8)> = None;
    for z in zones {
        if bad_zones.contains(&z.zone_id) {
            continue;
        }
        if z.max_players > 0 && z.num_players >= z.max_players {
            continue;
        }
        if z.zone_id == cur_zone && !cfg.zone_low_pop {
            return Some(cur_zone);
        }
        let better = match best {
            None => true,
            Some((_, best_n)) => z.num_players < best_n,
        };
        if better {
            best = Some((z.zone_id, z.num_players));
        }
    }
    best.map(|(id, _)| id)
}

/// Parse `(Đã ước N lần)` from Ice Dragon's menu chat so Wish 6 eligibility stays synced with server.
pub fn parse_dragon_wish_count(chat: &str) -> Option<u32> {
    let f = fold_vi(chat);
    let idx = f.find("dauoc")?;
    let tail = &f[idx + 5..];
    let digits: String = tail.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() { None } else { digits.parse::<u32>().ok() }
}

/// Match Ice Dragon wish menu caption safely using folded Vietnamese keywords AND `"Điều ước 1..6"`.
/// Returns `None` when no option matches so callers NEVER waste a wish on a wrong index.
pub fn match_wish_menu_option(options: &[String], wish_num: u8, override_idx: i8) -> Option<i8> {
    let (exact_num, keywords): (&str, &[&str]) = match wish_num {
        1 => ("1", &["dieuuoc1", "uoc1", "chieu3", "chieu4", "detu", "skilldetu", "doichieu"]),
        2 => ("2", &["dieuuoc2", "uoc2", "noitai", "thaydoinoitai"]),
        3 => ("3", &["dieuuoc3", "uoc3", "sieuthan", "caitrangsieuthan"]),
        4 => ("4", &["dieuuoc4", "uoc4", "blackgohan", "gohanrose", "caitrangblack"]),
        5 => ("5", &["dieuuoc5", "uoc5", "keonoel", "deolungkeo", "noel"]),
        6 => ("6", &["dieuuoc6", "uoc6", "hongngoc", "1200"]),
        _ => ("", &[]),
    };
    for (idx, opt) in options.iter().enumerate() {
        let f = fold_vi(opt);
        if (!exact_num.is_empty() && f == exact_num) || keywords.iter().any(|kw| f.contains(kw)) {
            return Some(idx as i8);
        }
    }
    if override_idx >= 0 && (override_idx as usize) < options.len() {
        return Some(override_idx);
    }
    None
}

/// Match intermediate summon confirmation menu (e.g. `["Đồng ý", "Từ chối"]` or `["Gọi Rồng", "Đóng"]`)
/// ONLY on small confirmation menus (<= 3 options) when NO wish option is present.
pub fn match_summon_confirm_option(options: &[String]) -> Option<i8> {
    if options.len() > 3 {
        return None;
    }
    let has_any_wish = (1u8..=6).any(|w| match_wish_menu_option(options, w, -1).is_some());
    if has_any_wish {
        return None;
    }
    for (idx, opt) in options.iter().enumerate() {
        let f = fold_vi(opt);
        if f == "dong" || f == "donglai" || ["khong", "huy", "tuchoi"].iter().any(|b| f.contains(b)) {
            continue;
        }
        if f.contains("goirong")
            || f.contains("uocrong")
            || f.contains("trieuhoi")
            || f == "co"
            || f == "dongy"
            || f == "ok"
        {
            return Some(idx as i8);
        }
    }
    None
}

pub fn match_confirm_option(options: &[String]) -> Option<i8> {
    for (idx, opt) in options.iter().enumerate() {
        let f = fold_vi(opt);
        if f == "dong" || f == "donglai" || ["khong", "huy", "tuchoi"].iter().any(|b| f.contains(b)) {
            continue;
        }
        if f == "co"
            || f == "ok"
            || f == "vut"
            || ["dongy", "xacnhan"].iter().any(|k| f.contains(k))
        {
            return Some(idx as i8);
        }
    }
    None
}

pub fn classify_server_notice(text: &str) -> ServerNoticeKind {
    let f = fold_vi(text);
    if f.is_empty() {
        return ServerNoticeKind::None;
    }
    if (f.contains("3030") || f.contains("toida") || f.contains("hetluot"))
        && (f.contains("uoc") || f.contains("rong"))
    {
        return ServerNoticeKind::DailyLimit;
    }
    if (f.contains("dangconguoi") || f.contains("nguoikhac") || f.contains("khuonay"))
        && (f.contains("rong") || f.contains("uoc"))
    {
        return ServerNoticeKind::ZoneBusy;
    }
    if f.contains("cho") && (f.contains("phut") || f.contains("giay"))
        && (f.contains("rong") || f.contains("uoc") || f.contains("goi"))
    {
        let secs = parse_cooldown_secs(text).unwrap_or(300);
        return ServerNoticeKind::CooldownSecs(secs.clamp(5, 3600));
    }
    if f.contains("hanhtrangday")
        || f.contains("khongducho")
        || f.contains("trong7o")
        || f.contains("7otrong")
        || f.contains("khongduo")
    {
        return ServerNoticeKind::BagFull;
    }
    if f.contains("dieuuoc") && (f.contains("thanhcong") || f.contains("hoanthanh") || f.contains("thuchien")) {
        return ServerNoticeKind::WishSuccess;
    }
    ServerNoticeKind::None
}

fn parse_cooldown_secs(text: &str) -> Option<i64> {
    let f = fold_vi(text);
    let bytes = f.as_bytes();
    let mut total: i64 = 0;
    let mut matched = false;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if let Ok(v) = f[start..i].parse::<i64>() {
                let tail = &f[i..];
                if tail.starts_with("gio") || tail.starts_with("h") {
                    total = total.saturating_add(v.saturating_mul(3600));
                    matched = true;
                } else if tail.starts_with("phut") || tail.starts_with("p") || tail.starts_with("m") {
                    total = total.saturating_add(v.saturating_mul(60));
                    matched = true;
                } else if tail.starts_with("giay") || tail.starts_with("s") {
                    total = total.saturating_add(v);
                    matched = true;
                } else if !matched {
                    // Fallback when unit appears before number or without standard suffix
                    total = if f.contains("phut") { v.saturating_mul(60) } else { v };
                    matched = true;
                }
            }
        } else {
            i += 1;
        }
    }
    if matched { Some(total) } else { None }
}

pub fn check_wish_item_goal_met(mode: WishMode, cfg: &NrbConfig, session_wishes: u32) -> bool {
    if cfg.session_wish_limit > 0 && session_wishes >= cfg.session_wish_limit {
        return true;
    }
    let _ = mode;
    false
}
