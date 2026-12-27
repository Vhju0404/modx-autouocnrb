//! `nrb-plugin`: Clean-room Pure Rust Ice Dragon Ball (`NRB`) automation plugin for `nro-client-rs`.

pub mod bag_ops;
pub mod config;
pub mod constants;
pub mod fsm;
mod fsm_steps;
pub mod rules;

#[cfg(test)]
mod dst_tests;

pub use config::{format_id_list, parse_id_list, sanitize_id_list, NrbConfig, WishMode};
pub use constants::{
    home_map_for_gender, uron_map_for_gender, DAILY_MAX_WISHES, DEFAULT_DROP_IDS, HSD_OPTION_IDS,
    INTRINSIC_CATALOG, ITEM_BLACK_GOHAN_ROSE, ITEM_CANDY_NOEL, ITEM_NRB_POUCH, ITEM_SUPER_GOD_IDS,
    MAP_KAME, MIN_FREE_SLOTS_FOR_POUCH, NPC_CHEST, NPC_ICE_DRAGON, NPC_URON, NRB_1STAR_ID,
    NRB_STAR_IDS, PET_SKILL_3_CHOICES, PET_SKILL_4_CHOICES, WISH6_MIN_COUNT, WISH6_MIN_POWER,
    WISH7_MIN_POWER, WISH7_POWER_DELTA, WISH_COOLDOWN_MS,
};
pub use fsm::{NrbState, NrbWishPlugin};
pub use rules::{
    classify_server_notice, extract_explicit_wish_number, find_next_clean_candidate,
    find_timed_reward_to_drop, has_boss_in_zone, has_full_nrb_set, has_permanent_candy_noel,
    is_ice_dragon_wish_menu, is_permanent_candy_noel, is_protected_nrb_item, is_timed_item,
    is_timed_wish_reward, match_intrinsic, match_pet_skills, match_summon_confirm_option,
    match_wish_menu_option, match_wish_menu_option_strict, pick_target_zone, should_prefer_wish6,
    verify_chat_wish_semantics, CleanActionKind, CleanCandidate, ServerNoticeKind,
};
