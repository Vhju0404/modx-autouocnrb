//! SSOT pure predicates for NRB wishing, HSD safety, pet skills, intrinsics, bosses, and menus.

use std::collections::HashSet;

use nro_modkit::fold_vi;
use nro_state::{InventoryState, ItemSlot, PetState, WorldMapState, ZoneEntry};

use crate::config::{NrbConfig, WishMode};
use crate::constants::{
    resolve_pet_skill_tpl_fallback, HSD_OPTION_IDS, INTRINSIC_CATALOG, ITEM_BLACK_GOHAN_ROSE,
    ITEM_CANDY_NOEL, ITEM_NRB_POUCH, ITEM_SUPER_GOD_IDS, NPC_ICE_DRAGON, NRB_STAR_IDS,
    WISH6_MIN_COUNT, WISH6_MIN_POWER,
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
/// Scans every `"dauoc"` occurrence so earlier prose like `"đã ước rồng băng trên 20 lần"` never shadows `"(Đã ước N lần)"`.
pub fn parse_dragon_wish_count(chat: &str) -> Option<u32> {
    let f = fold_vi(chat);
    for (idx, _) in f.match_indices("dauoc") {
        let tail = &f[idx + 5..];
        let digits: String = tail.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            if let Ok(v) = digits.parse::<u32>() {
                return Some(v);
            }
        }
    }
    None
}

/// Extract an explicit wish number (`1..=99`) from a button caption such as
/// `"Điều\nước 7"`, `"Điều ước 1"`, `"Ước 6"`, `"7"`, or `"7) Giảm 200 triệu..."`.
/// Never confuses `"Điều ước 10"` with `1` (requires full digit-token boundary).
pub fn extract_explicit_wish_number(opt: &str) -> Option<u8> {
    let f = fold_vi(opt);
    if f.is_empty() {
        return None;
    }
    let parse_leading_u8 = |s: &str| -> Option<u8> {
        let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() || digits.len() > 2 {
            return None;
        }
        let n = digits.parse::<u8>().ok()?;
        if (1..=99).contains(&n) { Some(n) } else { None }
    };
    if let Some(rest) = f.strip_prefix("dieuuoc") {
        return parse_leading_u8(rest);
    }
    if let Some(rest) = f.strip_prefix("uoc") {
        return parse_leading_u8(rest);
    }
    if f.bytes().all(|b| b.is_ascii_digit()) {
        return parse_leading_u8(&f);
    }
    let trimmed = opt.trim();
    let dlen = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();
    if (1..=2).contains(&dlen) {
        if let Some(delim) = trimmed.as_bytes().get(dlen).copied() {
            if matches!(delim, b')' | b'.' | b':') {
                return parse_leading_u8(&trimmed[..dlen]);
            }
        }
    }
    None
}

/// Pairwise-disjoint semantic matcher for Ice Dragon wishes `1..=7` (verified live on TeaMobi `SV1`).
fn wish_semantic_matches(folded: &str, wish_num: u8) -> bool {
    match wish_num {
        1 => {
            folded.contains("chieu3")
                || folded.contains("chieu4")
                || folded.contains("kynang3")
                || folded.contains("kynang4")
                || folded.contains("skilldetu")
                || (folded.contains("detu") && folded.contains("doi"))
        }
        2 => folded.contains("noitai"),
        3 => folded.contains("sieuthan"),
        4 => folded.contains("blackgohan") || folded.contains("gohanrose"),
        5 => folded.contains("keonoel") || folded.contains("deolungkeo"),
        6 => folded.contains("hongngoc") && folded.contains("1200"),
        7 => {
            folded.contains("giam")
                && (folded.contains("sucmanh")
                    || folded.contains("200trieu")
                    || folded.contains("200tr"))
        }
        _ => false,
    }
}

fn collect_chat_wish_markers(chat: &str) -> Vec<(usize, u8)> {
    let bytes = chat.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let at_boundary = i == 0 || matches!(bytes[i - 1], b'\x08' | b'\n' | b'\r');
        if at_boundary && bytes[i].is_ascii_digit() {
            let start = i;
            let mut dlen = 0usize;
            while i + dlen < bytes.len() && bytes[i + dlen].is_ascii_digit() && dlen < 3 {
                dlen += 1;
            }
            if (1..=2).contains(&dlen) && bytes.get(start + dlen) == Some(&b')') {
                if let Ok(num) = chat[start..start + dlen].parse::<u8>() {
                    if (1..=20).contains(&num) {
                        out.push((start, num));
                    }
                }
            }
            i = start + dlen.max(1);
        } else {
            i += 1;
        }
    }
    out
}

/// Cross-checks TeaMobi's numbered `menu.chat` wish table (`1) ... 7) ...`).
/// If the server ever reorders or redefines wish numbers, returns `false` so the bot REFUSES to click.
pub fn verify_chat_wish_semantics(chat: &str, wish_num: u8) -> bool {
    let markers = collect_chat_wish_markers(chat);
    if markers.len() < 2 {
        return true;
    }
    let Some(pos_idx) = markers.iter().position(|&(_, n)| n == wish_num) else {
        return false;
    };
    let start = markers[pos_idx].0;
    let end = markers.get(pos_idx + 1).map(|&(p, _)| p).unwrap_or(chat.len());
    let clause = fold_vi(&chat[start..end]);
    wish_semantic_matches(&clause, wish_num)
}

/// Verifies the currently open menu is genuinely the Ice Dragon wish menu (never a random NPC dialog).
pub fn is_ice_dragon_wish_menu(npc_id: i16, chat: &str, options: &[String]) -> bool {
    if options.is_empty() || match_summon_confirm_option(options).is_some() {
        return false;
    }
    let wish_like = options
        .iter()
        .filter(|opt| {
            if let Some(n) = extract_explicit_wish_number(opt) {
                return (1..=7).contains(&n);
            }
            let f = fold_vi(opt);
            (1u8..=7).any(|w| wish_semantic_matches(&f, w))
        })
        .count();
    let fc = fold_vi(chat);
    let dragon_ctx = npc_id == NPC_ICE_DRAGON
        || fc.contains("dieuuoc")
        || fc.contains("bancho")
        || fc.contains("rongbang");
    if dragon_ctx {
        wish_like >= 1
    } else {
        wish_like >= 2
    }
}

/// Strict 4-layer fail-closed matcher: verifies Ice Dragon menu context, `menu.chat` numbering semantics,
/// exact option number / disjoint semantics, and uniqueness (exactly 1 match; NEVER guesses on missing wish).
pub fn match_wish_menu_option_strict(
    npc_id: i16,
    chat: &str,
    options: &[String],
    wish_num: u8,
    override_idx: i8,
) -> Option<i8> {
    if !(1..=7).contains(&wish_num) {
        return None;
    }
    if !is_ice_dragon_wish_menu(npc_id, chat, options) {
        return None;
    }
    if !verify_chat_wish_semantics(chat, wish_num) {
        return None;
    }
    match_wish_menu_option(options, wish_num, override_idx)
}

/// Match Ice Dragon wish menu caption safely using exact `"Điều\nước 1..7"` numbers or disjoint keywords.
/// Returns `None` when absent, ambiguous, or conflicting so callers NEVER waste a wish on a wrong index.
pub fn match_wish_menu_option(options: &[String], wish_num: u8, override_idx: i8) -> Option<i8> {
    if !(1..=7).contains(&wish_num) || options.is_empty() {
        return None;
    }

    // Pass A: When the menu uses explicit numbered buttons ("Điều\nước 1..7"), match ONLY by exact number.
    // If `wish_num` is absent (e.g. server hid "Điều ước 6" so opt[5] is "Điều ước 7"), fail closed immediately!
    let has_numbered = options.iter().any(|o| extract_explicit_wish_number(o).is_some());
    if has_numbered {
        let exact: Vec<i8> = options
            .iter()
            .enumerate()
            .filter_map(|(idx, opt)| {
                if extract_explicit_wish_number(opt) == Some(wish_num) {
                    Some(idx as i8)
                } else {
                    None
                }
            })
            .collect();
        return if exact.len() == 1 { Some(exact[0]) } else { None };
    }

    // Pass B: Descriptive non-numbered buttons — require exact semantic match AND zero cross-wish overlap.
    let sem_matches: Vec<i8> = options
        .iter()
        .enumerate()
        .filter_map(|(idx, opt)| {
            let f = fold_vi(opt);
            if !wish_semantic_matches(&f, wish_num) {
                return None;
            }
            let conflicts = (1u8..=7).any(|other| other != wish_num && wish_semantic_matches(&f, other));
            if conflicts { None } else { Some(idx as i8) }
        })
        .collect();
    if sem_matches.len() == 1 {
        return Some(sem_matches[0]);
    }
    if sem_matches.len() > 1 {
        return None;
    }

    if override_idx >= 0 && (override_idx as usize) < options.len() {
        let cand = &options[override_idx as usize];
        let fc = fold_vi(cand);
        let conflicts_other = (1u8..=7).any(|other| other != wish_num && wish_semantic_matches(&fc, other));
        if !conflicts_other {
            return Some(override_idx);
        }
    }
    None
}

/// Match intermediate summon confirmation menu (e.g. `["Đồng ý", "Từ chối"]` or `["Gọi Rồng", "Đóng"]`)
/// ONLY on small confirmation menus (<= 3 options) when NO wish option is present.
pub fn match_summon_confirm_option(options: &[String]) -> Option<i8> {
    if options.len() > 3 {
        return None;
    }
    let has_any_wish = (1u8..=7).any(|w| match_wish_menu_option(options, w, -1).is_some());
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
    if ((f.contains("3030") || f.contains("6060") || f.contains("toida") || f.contains("hetluot"))
        && (f.contains("uoc") || f.contains("rong")))
        || f.contains("chodenngaymai")
        || (f.contains("ngaymai") && (f.contains("cho") || f.contains("quaylai") || f.contains("hetluot")))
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
