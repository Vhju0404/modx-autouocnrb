//! Ground-truth game constants verified from `vj^n^ritem0.rs`, `vj^n^ritem1.rs`,
//! `vj^n^rmap.rs`, and `vj^n^rskill.rs` (`auto-win-dt/data/shared/`).

pub const MAP_KAME: u16 = 5;
pub const NPC_CHEST: i8 = 3;
pub const NPC_URON: i8 = 16;
/// Live-verified Ice Dragon (`Rồng Băng`) menu NPC ID from TeaMobi `SV1`.
pub const NPC_ICE_DRAGON: i16 = 27;

pub const ITEM_NRB_POUCH: i16 = 1958;
pub const NRB_STAR_IDS: [i16; 7] = [925, 926, 927, 928, 929, 930, 931];
pub const NRB_1STAR_ID: i16 = 925;

pub const ITEM_SUPER_GOD_IDS: [i16; 4] = [591, 905, 907, 911];
pub const ITEM_BLACK_GOHAN_ROSE: i16 = 883;
pub const ITEM_CANDY_NOEL: i16 = 1760;
pub const DEFAULT_DROP_IDS: [i16; 7] = [220, 221, 222, 223, 224, 225, 226];

/// Option IDs indicating a temporary/expiring item (`vj^n^ritem0.rs`).
/// Intentionally excludes `185` ("+# giờ sử dụng") so rechargeable gear is never dropped.
pub const HSD_OPTION_IDS: [i16; 5] = [93, 63, 64, 252, 264];

pub const MIN_FREE_SLOTS_FOR_POUCH: usize = 7;
/// Reference daily limit (raised from 30 -> 60/day on TeaMobi); FSM does NOT hard-block locally
/// and defers to authoritative server `DailyLimit` notices so future game raises work automatically.
pub const DAILY_MAX_WISHES: u32 = 60;
pub const WISH_COOLDOWN_MS: i64 = 300_000;
pub const WISH6_MIN_COUNT: u32 = 20;
pub const WISH6_MIN_POWER: i64 = 60_000_000_000;
/// Live-verified Wish 7 requirement (`SV1`): "Giảm 200 triệu sức mạnh bản thân (yêu cầu trên 40 tỷ sức mạnh)."
pub const WISH7_MIN_POWER: i64 = 40_000_000_000;
pub const WISH7_POWER_DELTA: i64 = 200_000_000;
pub const LANDING_SETTLE_MS: i64 = 2_400;
pub const ZONE_RETRY_GAP_MS: i64 = 4_500;
pub const DONE_GRACE_MS: i64 = 1_500;

pub const LEASE_NAME: &str = "plugin.nrb";
pub const LEASE_TTL_MS: i64 = 5_000;

#[inline]
pub fn home_map_for_gender(gender: i8) -> u16 {
    21 + gender.clamp(0, 2) as u16
}

#[inline]
pub fn uron_map_for_gender(gender: i8) -> u16 {
    24 + gender.clamp(0, 2) as u16
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PetSkillChoice {
    pub tpl_id: i8,
    pub label: &'static str,
    pub skill_id_min: i16,
    pub skill_id_max: i16,
}

/// Pet Skill 3 choices verified against `vj^n^rskill.rs` (`tpl 6, 8, 9`).
pub const PET_SKILL_3_CHOICES: &[PetSkillChoice] = &[
    PetSkillChoice { tpl_id: 8, label: "Tái tạo năng lượng", skill_id_min: 56, skill_id_max: 62 },
    PetSkillChoice { tpl_id: 6, label: "Thái Dương Hạ San", skill_id_min: 42, skill_id_max: 48 },
    PetSkillChoice { tpl_id: 9, label: "Kaioken", skill_id_min: 63, skill_id_max: 69 },
    PetSkillChoice { tpl_id: 1, label: "Chiêu Kamejoko", skill_id_min: 7, skill_id_max: 13 },
    PetSkillChoice { tpl_id: 3, label: "Chiêu Masenko", skill_id_min: 21, skill_id_max: 27 },
    PetSkillChoice { tpl_id: 5, label: "Chiêu Antomic", skill_id_min: 35, skill_id_max: 41 },
];

/// Pet Skill 4 choices verified against `vj^n^rskill.rs` (`tpl 19, 13, 12, 21, 23`).
pub const PET_SKILL_4_CHOICES: &[PetSkillChoice] = &[
    PetSkillChoice { tpl_id: 19, label: "Khiên năng lượng", skill_id_min: 121, skill_id_max: 127 },
    PetSkillChoice { tpl_id: 13, label: "Biến hình", skill_id_min: 91, skill_id_max: 97 },
    PetSkillChoice { tpl_id: 12, label: "Đẻ trứng", skill_id_min: 84, skill_id_max: 90 },
    PetSkillChoice { tpl_id: 21, label: "Huýt sáo", skill_id_min: 135, skill_id_max: 141 },
    PetSkillChoice { tpl_id: 23, label: "Trói", skill_id_min: 149, skill_id_max: 155 },
];

pub fn resolve_pet_skill_tpl_fallback(skill_id: i16) -> Option<i8> {
    for c in PET_SKILL_3_CHOICES.iter().chain(PET_SKILL_4_CHOICES.iter()) {
        if skill_id >= c.skill_id_min && skill_id <= c.skill_id_max {
            return Some(c.tpl_id);
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntrinsicChoice {
    pub key: &'static str,
    pub label: &'static str,
    pub planet: &'static str,
    pub match_phrase: &'static str,
}

/// Complete intrinsic catalog matching TeaMobi v250 special skills.
pub const INTRINSIC_CATALOG: &[IntrinsicChoice] = &[
    IntrinsicChoice { key: "gold_drop", label: "[Chung] Vàng rơi từ quái +25% đến 300%", planet: "all", match_phrase: "vang roi" },
    IntrinsicChoice { key: "exp_mob", label: "[Chung] Sức mạnh và tiềm năng khi đánh quái +5% đến 35%", planet: "all", match_phrase: "suc manh va tiem nang" },
    IntrinsicChoice { key: "crit_low_hp", label: "[Chung] Chí mạng liên tục khi HP dưới 20% đến 50%", planet: "all", match_phrase: "chi mang lien tuc" },
    IntrinsicChoice { key: "nm_demon", label: "[Namek] Chiêu đấm Demon +5% đến 25% sát thương", planet: "nm", match_phrase: "dam demon" },
    IntrinsicChoice { key: "nm_masenko", label: "[Namek] Chiêu Masenko +5% đến 25% sát thương", planet: "nm", match_phrase: "masenko" },
    IntrinsicChoice { key: "nm_heal", label: "[Namek] Trị thương +15% đến 55% tốc độ hồi phục", planet: "nm", match_phrase: "tri thuong" },
    IntrinsicChoice { key: "nm_makan", label: "[Namek] Makankosappo +15% đến 55% tốc độ hồi phục", planet: "nm", match_phrase: "makankosappo" },
    IntrinsicChoice { key: "nm_egg", label: "[Namek] Đẻ trứng +15% đến 65% tốc độ hồi phục", planet: "nm", match_phrase: "de trung" },
    IntrinsicChoice { key: "nm_lienhoan", label: "[Namek] Liên hoàn +5% đến 25% sát thương", planet: "nm", match_phrase: "lien hoan" },
    IntrinsicChoice { key: "nm_socola", label: "[Namek] Biến Sôcôla +50% đến 150% sát thương đòn kế", planet: "nm", match_phrase: "socola" },
    IntrinsicChoice { key: "nm_shield", label: "[Namek] Khiên năng lượng +15% đến 55% tốc độ hồi phục", planet: "nm", match_phrase: "khien nang luong" },
    IntrinsicChoice { key: "td_dragon", label: "[Trái Đất] Chiêu đấm Dragon +5% đến 25% sát thương", planet: "td", match_phrase: "dam dragon" },
    IntrinsicChoice { key: "td_kame", label: "[Trái Đất] Chiêu Kamejoko +5% đến 25% sát thương", planet: "td", match_phrase: "kamejoko" },
    IntrinsicChoice { key: "td_tdhs", label: "[Trái Đất] Thái Dương Hạ San +5% đến 55% tầm đánh / hồi chiêu", planet: "td", match_phrase: "thai duong ha san" },
    IntrinsicChoice { key: "td_kaioken", label: "[Trái Đất] Kaioken +5% đến 25% sát thương", planet: "td", match_phrase: "kaioken" },
    IntrinsicChoice { key: "td_genki", label: "[Trái Đất] Quả cầu kênh khi +5% đến 25% sát thương", planet: "td", match_phrase: "qua cau kenh khi" },
    IntrinsicChoice { key: "td_dctt", label: "[Trái Đất] Dịch chuyển tức thời +5% đến 55% hiệu ứng", planet: "td", match_phrase: "dich chuyen tuc thoi" },
    IntrinsicChoice { key: "td_hypno", label: "[Trái Đất] Thôi miên +5% đến 55% hiệu ứng", planet: "td", match_phrase: "thoi mien" },
    IntrinsicChoice { key: "xd_galick", label: "[Xayda] Chiêu đấm Galick +5% đến 25% sát thương", planet: "xd", match_phrase: "dam galick" },
    IntrinsicChoice { key: "xd_antomic", label: "[Xayda] Chiêu Antomic +5% đến 25% sát thương", planet: "xd", match_phrase: "antomic" },
    IntrinsicChoice { key: "xd_ttnl", label: "[Xayda] Tái tạo năng lượng +15% đến 55% tốc độ hồi phục", planet: "xd", match_phrase: "tai tao nang luong" },
    IntrinsicChoice { key: "xd_monkey", label: "[Xayda] Biến hình +5% đến 55% tốc độ hồi phục", planet: "xd", match_phrase: "bien hinh" },
    IntrinsicChoice { key: "xd_bomb", label: "[Xayda] Tự phát nổ +5% đến 55% hiệu ứng", planet: "xd", match_phrase: "tu phat no" },
    IntrinsicChoice { key: "xd_whistle", label: "[Xayda] Huýt sáo +5% đến 55% hiệu ứng", planet: "xd", match_phrase: "huyt sao" },
    IntrinsicChoice { key: "xd_hold", label: "[Xayda] Trói +5% đến 55% hiệu ứng", planet: "xd", match_phrase: "troi" },
];
