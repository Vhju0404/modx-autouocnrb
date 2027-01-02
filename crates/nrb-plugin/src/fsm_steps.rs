//! Per-state transition step handlers for `NrbWishPlugin`.

use nro_modkit::{ActionChannel, ModContext};
use nro_proto::{tx_social, tx_world};
use serde_json::{Map, Value};

use crate::bag_ops::{step_clean_bag, step_drop_slot, CleanStepOutcome};
use crate::config::WishMode;
use crate::constants::{
    ITEM_NRB_POUCH, LANDING_SETTLE_MS, MAP_KAME, NRB_1STAR_ID, WISH6_MIN_COUNT, WISH6_MIN_POWER,
    WISH7_MIN_POWER, ZONE_RETRY_GAP_MS,
};
use crate::fsm::{NrbState, NrbWishPlugin};
use crate::rules::{
    find_bag_slot_by_tpl, find_hostile_boss_name, find_timed_reward_to_drop, has_full_nrb_set,
    has_permanent_candy_noel, is_ice_dragon_wish_menu, match_intrinsic, match_pet_skills,
    match_summon_confirm_option, match_wish_menu_option_strict, missing_nrb_star_count,
    parse_dragon_wish_count, pick_target_zone, should_prefer_wish6, ServerNoticeKind,
};

impl NrbWishPlugin {
    pub(crate) fn tick_check_goal(&mut self, ctx: &mut ModContext) {
        let now = ctx.now_ms;
        // Open client-side daily cap (TeaMobi raised 30 -> 60+/day): defer to authoritative
        // server `DailyLimit` notice rather than prematurely stopping on a local counter.
        if self.cfg.session_wish_limit > 0 && self.session_wishes >= self.cfg.session_wish_limit {
            self.finish_done(
                ctx,
                &format!("Đạt giới hạn {}/{} bộ/phiên", self.session_wishes, self.cfg.session_wish_limit),
            );
            return;
        }
        match self.cfg.wish_mode {
            1 => {
                if let Some(base_seq) = self.wait_pet_seq {
                    if ctx.state.pet.info_seq > base_seq {
                        self.wait_pet_seq = None;
                        let matched = match_pet_skills(&ctx.state.pet, &self.cfg, |sid| {
                            self.resolve_skill_tpl(sid)
                        });
                        let mut pm = Map::new();
                        pm.insert("hasPet".into(), Value::Bool(ctx.state.pet.has_pet));
                        let skills: Vec<Value> = ctx.state.pet.skills.iter().map(|s| Value::from(s.skill_id)).collect();
                        pm.insert("skills".into(), Value::Array(skills));
                        ctx.ipc.send_event("nrb_pet", pm);
                        if matched {
                            self.finish_done(ctx, "Đệ tử đã ra đúng Chiêu 3/4 mục tiêu");
                            return;
                        }
                        self.after_goal_not_met(ctx);
                        return;
                    }
                    if now - self.state_entered_ms > 6_000 {
                        self.wait_pet_seq = None;
                        self.state_retries = self.state_retries.saturating_add(1);
                        self.state_entered_ms = now;
                        if self.state_retries >= 3 {
                            self.after_goal_not_met(ctx);
                        }
                    }
                    return;
                }
                if ctx.gate.try_pass(ActionChannel::Npc, now) {
                    self.wait_pet_seq = Some(ctx.state.pet.info_seq);
                    self.state_entered_ms = now;
                    ctx.tx_queue.push_packet(&tx_social::pet_info());
                }
            }
            2 => {
                // TeaMobi automatically pushes cmd=112(type=0) on login & after intrinsic reroll;
                // sending special_skill(0) opens the NPC menu instead of returning intrinsic text.
                let info = ctx.state.ui.special_skill.current_info.clone();
                if ctx.state.ui.special_skill.info_seq > 0 && !info.is_empty() {
                    let mut im = Map::new();
                    im.insert("info".into(), Value::String(info.clone()));
                    ctx.ipc.send_event("nrb_intrinsic", im);
                    if match_intrinsic(&info, &self.cfg.intrinsic_target, self.cfg.intrinsic_min_pct) {
                        self.finish_done(ctx, &format!("Đúng nội tại: {}", info));
                        return;
                    }
                    self.after_goal_not_met(ctx);
                    return;
                }
                if now - self.state_entered_ms > 4_000 {
                    self.after_goal_not_met(ctx);
                }
            }
            5 => {
                if has_permanent_candy_noel(&ctx.state.inventory) {
                    self.finish_done(ctx, "Đã nhận Đeo lưng Kẹo Noel VĨNH VIỄN [1760]");
                    return;
                }
                self.after_goal_not_met(ctx);
            }
            7 => {
                let pwr = ctx.state.char.power;
                if pwr <= WISH7_MIN_POWER {
                    if self.session_wishes > 0 {
                        self.finish_done(
                            ctx,
                            &format!("Sức mạnh đã về mốc <= 40 tỉ ({:.2} tỉ) — dừng ĐƯ 7", pwr as f64 / 1e9),
                        );
                    } else {
                        self.finish_error(
                            ctx,
                            "POWER_TOO_LOW",
                            &format!("Điều ước 7 yêu cầu trên 40 tỉ SM (hiện tại {:.2} tỉ)", pwr as f64 / 1e9),
                        );
                    }
                    return;
                }
                if self.cfg.wish7_stop_power_b > 0 {
                    let target = (self.cfg.wish7_stop_power_b as i64).saturating_mul(1_000_000_000);
                    if pwr <= target {
                        self.finish_done(
                            ctx,
                            &format!(
                                "Sức mạnh đã đạt mốc <= {} tỉ ({:.2} tỉ)",
                                self.cfg.wish7_stop_power_b,
                                pwr as f64 / 1e9
                            ),
                        );
                        return;
                    }
                }
                self.after_goal_not_met(ctx);
            }
            _ => {
                if WishMode::try_from_u8(self.cfg.wish_mode).is_none() {
                    self.finish_error(
                        ctx,
                        "INVALID_WISH_MODE",
                        &format!("Mã điều ước không hợp lệ: {}", self.cfg.wish_mode),
                    );
                    return;
                }
                self.after_goal_not_met(ctx);
            }
        }
    }

    pub(crate) fn after_goal_not_met(&mut self, ctx: &mut ModContext) {
        if self.cfg.auto_drop_timed
            && find_timed_reward_to_drop(&ctx.state.inventory, &self.bag_ops.timed_drop_blocked).is_some()
        {
            self.bag_ops.reset_active();
            self.transition(ctx, NrbState::DropTimedReward, "Vứt đồ HSD 90d mới nhận");
            return;
        }
        if has_full_nrb_set(&ctx.state.inventory) {
            if self.cfg.next_wish_at_ms > self.wall_now_ms(ctx.now_ms) {
                self.transition(ctx, NrbState::WaitCooldown, "Chờ hồi 5 phút/bộ");
            } else {
                self.transition(ctx, NrbState::NavKame, "Đủ bộ 1-7★, về Đảo Kamê");
            }
            return;
        }
        if !self.cfg.auto_open_pouch {
            self.finish_done(ctx, "Thiếu bộ 1-7★ (đã tắt tự mở túi)");
            return;
        }
        if ctx.state.inventory.bag_qty(ITEM_NRB_POUCH) <= 0 {
            self.finish_done(ctx, "Hết Túi ngọc rồng băng [1958]");
            return;
        }
        let need = self.needed_pouch_slots(&ctx.state.inventory);
        if ctx.state.inventory.free_bag_slots() < need {
            self.bag_ops.reset_active();
            self.transition(ctx, NrbState::CleanBag, &format!("Thiếu {} ô trống — dọn hành trang", need));
        } else {
            self.transition(ctx, NrbState::OpenPouch, "Mở Túi NRB [1958]");
        }
    }

    pub(crate) fn tick_drop_timed(&mut self, ctx: &mut ModContext) {
        let Some(fp) = find_timed_reward_to_drop(&ctx.state.inventory, &self.bag_ops.timed_drop_blocked) else {
            self.bag_ops.reset_active();
            self.after_goal_not_met(ctx);
            return;
        };
        if self.bag_ops.active_slot != Some(fp) {
            self.bag_ops.active_slot = Some(fp);
            self.bag_ops.active_started_ms = ctx.now_ms;
            self.bag_ops.active_attempts = 0;
        }
        match step_drop_slot(&mut self.bag_ops, ctx, fp, ctx.now_ms, true) {
            CleanStepOutcome::InProgress(msg) => self.last_reason = msg.to_string(),
            CleanStepOutcome::NoMoreCandidates => self.after_goal_not_met(ctx),
            CleanStepOutcome::NavFailed(msg) => self.finish_error(ctx, "DROP_TIMED_FAIL", msg),
        }
    }

    pub(crate) fn tick_clean_bag(&mut self, ctx: &mut ModContext) {
        let need = self.needed_pouch_slots(&ctx.state.inventory);
        if ctx.state.inventory.free_bag_slots() >= need {
            self.bag_ops.reset_active();
            self.transition(ctx, NrbState::OpenPouch, &format!("Đã đủ >= {} ô trống", need));
            return;
        }
        match step_clean_bag(&mut self.bag_ops, ctx, &self.cfg) {
            CleanStepOutcome::InProgress(msg) => self.last_reason = msg.to_string(),
            CleanStepOutcome::NoMoreCandidates => {
                if ctx.state.inventory.free_bag_slots() < need {
                    let ids: Vec<String> = ctx.state.inventory.bag.iter().flatten()
                        .map(|it| format!("{}x{}", it.template_id, it.quantity)).collect();
                    ctx.ipc.log(&format!("[NRB] Bag full items: {}", ids.join(", ")));
                    self.finish_error(
                        ctx,
                        "BAG_FULL",
                        &format!(
                            "Thiếu chỗ mở Túi [1958] (trống {}/{} ô)",
                            ctx.state.inventory.free_bag_slots(),
                            need
                        ),
                    );
                } else {
                    self.transition(ctx, NrbState::OpenPouch, "Đã đủ chỗ mở Túi NRB");
                }
            }
            CleanStepOutcome::NavFailed(msg) => self.last_reason = msg.to_string(),
        }
    }

    pub(crate) fn tick_open_pouch(&mut self, ctx: &mut ModContext) {
        if has_full_nrb_set(&ctx.state.inventory) {
            if self.cfg.next_wish_at_ms > self.wall_now_ms(ctx.now_ms) {
                self.transition(ctx, NrbState::WaitCooldown, "Chờ hồi 5 phút/bộ");
            } else {
                self.transition(ctx, NrbState::NavKame, "Đủ 7 viên — về Đảo Kamê");
            }
            return;
        }
        let now = ctx.now_ms;
        if ctx.state.ui.item_confirm_seq != self.last_use_confirm_seq {
            if let Some((action, where_loc, idx, info)) = ctx.state.ui.pending_item_confirm.clone() {
                if ctx.gate.try_pass(ActionChannel::Item, now) {
                    self.last_use_confirm_seq = ctx.state.ui.item_confirm_seq;
                    ctx.state.ui.pending_item_confirm = None;
                    ctx.ipc.log(&format!(
                        "[NRB] Xác nhận mở túi action={} where={} idx={} info={:?}",
                        action, where_loc, idx, info
                    ));
                    if action == 0 || action == 3 {
                        ctx.tx_queue.push_packet(&tx_world::use_item(3, where_loc, idx, -1));
                        self.state_entered_ms = now;
                    }
                }
                return;
            }
        }
        if let Some(prev_seq) = self.wait_bag_seq {
            if ctx.state.inventory.bag_seq > prev_seq {
                self.wait_bag_seq = None;
                self.state_retries = 0;
                return;
            }
            if now - self.state_entered_ms > 5_000 {
                self.wait_bag_seq = None;
                self.state_retries = self.state_retries.saturating_add(1);
                if self.state_retries >= 3 {
                    self.finish_error(ctx, "POUCH_STUCK", "Mở Túi NRB [1958] không phản hồi");
                }
            }
            return;
        }
        let need = self.needed_pouch_slots(&ctx.state.inventory);
        if ctx.state.inventory.free_bag_slots() < need {
            self.transition(ctx, NrbState::CleanBag, &format!("Chưa đủ {} ô trống để mở Túi", need));
            return;
        }
        let Some(idx) = find_bag_slot_by_tpl(&ctx.state.inventory, ITEM_NRB_POUCH) else {
            self.finish_done(ctx, "Hết Túi ngọc rồng băng [1958]");
            return;
        };
        if ctx.gate.try_pass(ActionChannel::Item, now) {
            self.wait_bag_seq = Some(ctx.state.inventory.bag_seq);
            self.state_entered_ms = now;
            ctx.tx_queue.push_packet(&tx_world::use_item(0, 1, idx, -1));
            self.last_reason = format!(
                "Đang mở Túi [1958] (thiếu {} viên)",
                missing_nrb_star_count(&ctx.state.inventory)
            );
        }
    }

    pub(crate) fn tick_nav_kame(&mut self, ctx: &mut ModContext) {
        let now = ctx.now_ms;
        if ctx.state.world.map_id == MAP_KAME {
            self.nav_fail_count = 0;
            if now - ctx.state.world.map_entered_ms < LANDING_SETTLE_MS {
                self.last_reason = "Chờ ổn định hạ cánh tại Đảo Kamê".to_string();
                return;
            }
            self.transition(ctx, NrbState::PickZone, "Đã tới Đảo Kamê — kiểm khu");
            return;
        }
        if now - self.state_entered_ms > 60_000 {
            self.nav_fail_count = self.nav_fail_count.saturating_add(1);
            if let Some(nav) = ctx.nav.as_deref_mut() {
                nav.cancel();
            }
            if self.nav_fail_count >= 3 {
                self.finish_error(ctx, "NAV_STUCK", "Không di chuyển được về Đảo Kamê (Map 5)");
                return;
            }
            self.state_entered_ms = now;
        }
        if let Some(nav) = ctx.nav.as_deref_mut() {
            if !nav.is_busy() || nav.target_map_id() != Some(MAP_KAME) {
                nav.go_to(MAP_KAME);
            }
        }
    }

    pub(crate) fn tick_pick_zone(&mut self, ctx: &mut ModContext) {
        let now = ctx.now_ms;
        if ctx.state.world.map_id != MAP_KAME {
            self.transition(ctx, NrbState::NavKame, "Bị kéo khỏi Đảo Kamê");
            return;
        }
        if now - self.last_bad_zone_clear_ms > 120_000 {
            self.bad_zones.clear();
            self.last_bad_zone_clear_ms = now;
        }
        let boss_name = if !self.cfg.fixed_zone_enabled && self.cfg.avoid_boss {
            find_hostile_boss_name(&ctx.state.world)
        } else {
            None
        };
        let boss_here = boss_name.is_some();
        if let Some(ref bn) = boss_name {
            if self.bad_zones.insert(ctx.state.world.zone_id) {
                ctx.ipc.log(&format!("[NRB] Né Boss ({}) tại K{}", bn, ctx.state.world.zone_id));
            }
        }
        let cur_zone = ctx.state.world.zone_id;
        let need_switch = if self.cfg.fixed_zone_enabled {
            cur_zone != self.cfg.fixed_zone
        } else {
            boss_here || self.cfg.zone_low_pop
        };
        if !need_switch {
            self.transition(ctx, NrbState::SummonDragon, "Khu ổn — gọi Rồng Băng");
            return;
        }
        if self.cfg.fixed_zone_enabled && cur_zone != self.cfg.fixed_zone {
            if now - self.last_zone_req_ms >= ZONE_RETRY_GAP_MS
                && ctx.gate.try_pass(ActionChannel::Zone, now)
            {
                self.last_zone_req_ms = now;
                ctx.tx_queue.push_packet(&tx_world::request_change_zone(self.cfg.fixed_zone));
                self.last_reason = format!("Đổi sang khu cố định K{}", self.cfg.fixed_zone);
            }
            return;
        }
        if self.wait_zones_at_ms.is_none() {
            if now - ctx.state.world.zones_updated_ms <= 5_000 && !ctx.state.world.zones.is_empty() {
                if let Some(target) = pick_target_zone(&ctx.state.world.zones, cur_zone, &self.bad_zones, &self.cfg) {
                    if target == cur_zone && !boss_here {
                        self.transition(ctx, NrbState::SummonDragon, &format!("K{} đã vắng nhất", cur_zone));
                        return;
                    }
                    if target != cur_zone
                        && now - self.last_zone_req_ms >= ZONE_RETRY_GAP_MS
                        && ctx.gate.try_pass(ActionChannel::Zone, now)
                    {
                        self.last_zone_req_ms = now;
                        self.state_retries = self.state_retries.saturating_add(1);
                        ctx.tx_queue.push_packet(&tx_world::request_change_zone(target));
                        self.last_reason = format!("Chuyển sang khu vắng K{}", target);
                        return;
                    }
                }
            } else if ctx.gate.try_pass(ActionChannel::Zone, now) {
                self.wait_zones_at_ms = Some(now);
                ctx.tx_queue.push_packet(&tx_world::open_ui_zone());
            }
        } else if now - self.wait_zones_at_ms.unwrap_or(now) > 5_000 {
            self.wait_zones_at_ms = None;
            self.state_retries = self.state_retries.saturating_add(1);
        }
        if self.state_retries >= 6 {
            self.transition(ctx, NrbState::SummonDragon, "Hết lượt đổi khu, thử gọi tại chỗ");
        }
    }

    pub(crate) fn tick_wait_cooldown(&mut self, ctx: &mut ModContext) {
        let now_wall = self.wall_now_ms(ctx.now_ms);
        if now_wall >= self.cfg.next_wish_at_ms {
            self.transition(ctx, NrbState::NavKame, "Hết hồi chiêu 5 phút");
            return;
        }
        // Anti-MKN keepalive every 25s during 5-minute dragon cooldown so TeaMobi never drops idle TCP.
        if ctx.now_ms.saturating_sub(self.last_keepalive_ms) >= 25_000
            && ctx.gate.try_pass(ActionChannel::Move, ctx.now_ms)
        {
            self.last_keepalive_ms = ctx.now_ms;
            let cx = ctx.state.char.cx;
            let cy = ctx.state.char.cy;
            ctx.tx_queue.push_packet(&tx_world::char_move(false, cx, Some(cy)));
        }
        let rem_s = ((self.cfg.next_wish_at_ms - now_wall) / 1000).max(0);
        self.last_reason = format!("Chờ hồi chiêu Rồng Băng ({}s)", rem_s);
    }

    pub(crate) fn tick_summon_dragon(&mut self, ctx: &mut ModContext) {
        let now = ctx.now_ms;
        if !has_full_nrb_set(&ctx.state.inventory) {
            self.after_goal_not_met(ctx);
            return;
        }
        if ctx.state.world.map_id != MAP_KAME {
            self.transition(ctx, NrbState::NavKame, "Chưa ở Đảo Kamê");
            return;
        }
        // Never flee for a boss after we already confirmed dragon summon and are waiting for the wish menu!
        if self.wait_menu_seq.is_none() && self.cfg.avoid_boss && !self.cfg.fixed_zone_enabled {
            if let Some(bn) = find_hostile_boss_name(&ctx.state.world) {
                self.bad_zones.insert(ctx.state.world.zone_id);
                ctx.ipc.log(&format!("[NRB] Né Boss ({}) tại K{}", bn, ctx.state.world.zone_id));
                self.transition(ctx, NrbState::PickZone, &format!("Né Boss {} — đổi khu", bn));
                return;
            }
        }
        if self.cfg.next_wish_at_ms > self.wall_now_ms(now) {
            self.transition(ctx, NrbState::WaitCooldown, "Chờ hồi chiêu 5 phút");
            return;
        }
        if ctx.state.ui.item_confirm_seq != self.last_use_confirm_seq {
            if let Some((action, where_loc, idx, info)) = ctx.state.ui.pending_item_confirm.clone() {
                if ctx.gate.try_pass(ActionChannel::Item, now) {
                    self.last_use_confirm_seq = ctx.state.ui.item_confirm_seq;
                    ctx.state.ui.pending_item_confirm = None;
                    ctx.ipc.log(&format!(
                        "[NRB] Xác nhận gọi Rồng action={} where={} idx={} info={:?}",
                        action, where_loc, idx, info
                    ));
                    if action == 0 || action == 3 {
                        ctx.tx_queue.push_packet(&tx_world::use_item(3, where_loc, idx, -1));
                        self.state_entered_ms = now;
                    }
                }
                return;
            }
        }
        if let Some(base_seq) = self.wait_menu_seq {
            if ctx.state.ui.menu_seq > base_seq && ctx.state.ui.menu.is_some() {
                self.transition(ctx, NrbState::SelectWish, "Rồng Băng đã hiện — chọn điều ước");
                return;
            }
            if now - self.state_entered_ms > 15_000 {
                ctx.ipc.log(&format!(
                    "[NRB] Chờ menu Rồng Băng quá 15s (retry={}, menu_seq={}/{}, confirm_seq={}/{})",
                    self.state_retries + 1,
                    ctx.state.ui.menu_seq,
                    base_seq,
                    ctx.state.ui.item_confirm_seq,
                    self.last_use_confirm_seq
                ));
                self.wait_menu_seq = None;
                self.state_retries = self.state_retries.saturating_add(1);
                if self.state_retries >= 2 {
                    self.transition(ctx, NrbState::PickZone, "Gọi Rồng timeout — thử đổi khu");
                }
            }
            return;
        }
        if now - ctx.state.world.map_entered_ms < LANDING_SETTLE_MS {
            return;
        }
        let Some(idx_1star) = find_bag_slot_by_tpl(&ctx.state.inventory, NRB_1STAR_ID) else {
            self.after_goal_not_met(ctx);
            return;
        };
        if ctx.gate.try_pass(ActionChannel::Item, now) {
            self.wait_menu_seq = Some(ctx.state.ui.menu_seq);
            self.state_entered_ms = now;
            let raw_ui = ctx.state.inventory.bag.get(idx_1star as usize).and_then(|s| s.as_ref()).map(|it| it.index_ui).unwrap_or(-1);
            ctx.ipc.log(&format!("[NRB] Gửi dùng Ngọc 1★ [925] slot={} (index_ui={}) map={} K{}", idx_1star, raw_ui, ctx.state.world.map_id, ctx.state.world.zone_id));
            ctx.tx_queue.push_packet(&tx_world::use_item(0, 1, idx_1star, -1));
            self.last_reason = "Đang gọi Rồng Băng (Ngọc 1★ [925])".to_string();
        }
    }

    pub(crate) fn tick_select_wish(&mut self, ctx: &mut ModContext) {
        let Some(menu) = ctx.state.ui.menu.clone() else {
            if ctx.now_ms - self.state_entered_ms > 4_000 {
                self.transition(ctx, NrbState::PostWishVerify, "Menu đã đóng — kiểm kết quả");
            }
            return;
        };
        let srv_total = parse_dragon_wish_count(&menu.chat);
        if let Some(st_cnt) = srv_total {
            self.cfg.total_wishes = st_cnt;
        }
        let Some(primary_mode) = WishMode::try_from_u8(self.cfg.wish_mode) else {
            self.finish_error(
                ctx,
                "INVALID_WISH_MODE",
                &format!("Mã điều ước cấu hình không hợp lệ: {}", self.cfg.wish_mode),
            );
            return;
        };
        let want_wish6 = should_prefer_wish6(&self.cfg, ctx.state.char.power);
        let mut wish_num = if want_wish6 { 6 } else { primary_mode.as_u8() };
        let mut matched_sel = match_wish_menu_option_strict(
            menu.npc_id,
            &menu.chat,
            &menu.options,
            wish_num,
            self.cfg.wish_menu_index_override,
        );
        // If Wish 6 priority was active but server omitted "Điều ước 6" on a confirmed Ice Dragon menu
        // (either already claimed earlier or server requires strictly > 20 wishes), fall back ONLY to
        // the user's configured primary wish (still strictly verified — NEVER a blind index!).
        if matched_sel.is_none()
            && want_wish6
            && is_ice_dragon_wish_menu(menu.npc_id, &menu.chat, &menu.options)
        {
            if srv_total.map(|n| n > WISH6_MIN_COUNT).unwrap_or(false)
                && ctx.state.char.power >= WISH6_MIN_POWER
            {
                self.cfg.wish6_done = true;
                ctx.ipc.log("[NRB] Server không hiện ĐƯ 6 (đã nhận trước đó) -> chuyển về ĐƯ chính");
            } else {
                ctx.ipc.log("[NRB] Server chưa mở ĐƯ 6 ở lượt này -> dùng ĐƯ chính");
            }
            wish_num = primary_mode.as_u8();
            matched_sel = match_wish_menu_option_strict(
                menu.npc_id,
                &menu.chat,
                &menu.options,
                wish_num,
                self.cfg.wish_menu_index_override,
            );
        }
        let Some(sel) = matched_sel else {
            // Handle 2-step dragon summon confirmation menu (e.g. ["Đồng ý", "Từ chối"]).
            if let Some(conf_idx) = match_summon_confirm_option(&menu.options) {
                if ctx.gate.try_pass(ActionChannel::Npc, ctx.now_ms) {
                    ctx.ipc.log(&format!("[NRB] Xác nhận menu gọi rồng {:?} -> [{}]", menu.options, conf_idx));
                    let prev_seq = ctx.state.ui.menu_seq;
                    ctx.state.ui.menu = None;
                    ctx.tx_queue.push_packet(&if menu.use_cmd22 {
                        tx_social::menu(menu.npc_id as i8, conf_idx, 0)
                    } else {
                        tx_social::confirm_menu(menu.npc_id, conf_idx)
                    });
                    self.transition(ctx, NrbState::SummonDragon, "Xác nhận gọi Rồng Băng — chờ menu ước");
                    self.wait_menu_seq = Some(prev_seq);
                }
                return;
            }
            let mut dm = Map::new();
            dm.insert("wishNum".into(), Value::from(wish_num));
            dm.insert("npcId".into(), Value::from(menu.npc_id));
            dm.insert("chat".into(), Value::String(menu.chat.clone()));
            dm.insert("options".into(), Value::Array(menu.options.iter().cloned().map(Value::String).collect()));
            ctx.ipc.send_event("nrb_menu_dump", dm);
            let err_msg = if wish_num == 7 && is_ice_dragon_wish_menu(menu.npc_id, &menu.chat, &menu.options) {
                format!("Menu Rồng Băng không có Điều ước 7 (yêu cầu > 40 tỉ SM): {:?}", menu.options)
            } else {
                format!("Menu Rồng Băng chưa khớp ĐƯ {} (dừng an toàn, không bấm nhầm): {:?}", wish_num, menu.options)
            };
            self.finish_error(ctx, "MENU_MISMATCH", &err_msg);
            return;
        };
        if ctx.gate.try_pass(ActionChannel::Npc, ctx.now_ms) {
            let chosen_lbl = menu.options.get(sel as usize).map(|s| s.as_str()).unwrap_or("");
            ctx.ipc.log(&format!(
                "[NRB] Khớp chặt ĐƯ {} -> opt[{}]={:?} (menu={:?})",
                wish_num, sel, chosen_lbl, menu.options
            ));
            self.active_wish_num = wish_num;
            self.wish_start_intrinsic_seq = ctx.state.ui.special_skill.info_seq;
            self.wish_start_intrinsic = ctx.state.ui.special_skill.current_info.clone();
            self.last_notice_outcome = ServerNoticeKind::None;
            ctx.state.ui.menu = None;
            ctx.tx_queue.push_packet(&if menu.use_cmd22 {
                tx_social::menu(menu.npc_id as i8, sel, 0)
            } else {
                tx_social::confirm_menu(menu.npc_id, sel)
            });
            self.transition(ctx, NrbState::PostWishVerify, &format!("Đã chọn Điều ước {}", wish_num));
        }
    }

    pub(crate) fn tick_post_wish_verify(&mut self, ctx: &mut ModContext) {
        let now = ctx.now_ms;
        let intr_updated = ctx.state.ui.special_skill.info_seq > self.wish_start_intrinsic_seq
            && !ctx.state.ui.special_skill.current_info.is_empty();
        let wish_done_signal = matches!(self.last_notice_outcome, ServerNoticeKind::WishSuccess)
            || !has_full_nrb_set(&ctx.state.inventory)
            || (self.active_wish_num == 2 && intr_updated);
        let timed_out = now - self.state_entered_ms >= 3_500;

        // For Wish 2 (Thay đổi Nội tại), bag consumption (`-36`) can arrive before `cmd=112`.
        // Wait briefly for the fresh `cmd=112` intrinsic packet so CheckGoal & QLTK record the NEW intrinsic!
        if self.active_wish_num == 2 && wish_done_signal && !intr_updated && !timed_out {
            self.last_reason = "Đang nhận kết quả Nội tại mới...".to_string();
            return;
        }

        if wish_done_signal || timed_out {
            if wish_done_signal {
                self.maybe_emit_intrinsic(ctx);
                self.record_wish_completed(ctx, self.active_wish_num);
                self.last_notice_outcome = ServerNoticeKind::None;
                let next_reason = if self.active_wish_num == 2
                    && !ctx.state.ui.special_skill.current_info.is_empty()
                {
                    format!("Nhận NT: {}", ctx.state.ui.special_skill.current_info)
                } else {
                    "Xác nhận xong 1 lần ước".to_string()
                };
                self.transition(ctx, NrbState::CheckGoal, &next_reason);
            } else {
                self.transition(ctx, NrbState::CheckGoal, "Kiểm lại trạng thái sau ước");
            }
        }
    }
}
