//! 12-state Hierarchical FSM implementing `ModPlugin` for Ice Dragon Ball wishing (`NRB`).
//! Uses `ControlLease`, `ActionGate`, real packet-sequence ACKs, stuck-slot blacklists,
//! Boss avoidance, HSD safety guards, and 1.5s grace shutdown.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use nro_modkit::{get_field_ci, ActionChannel, LeaseTier, ModContext, ModPlugin};
use nro_proto::tx_social;
use nro_world::SharedWorld;
use serde_json::{Map, Value};

use crate::bag_ops::BagOpsState;
use crate::config::NrbConfig;
use crate::constants::{
    DAILY_MAX_WISHES, DONE_GRACE_MS, ITEM_NRB_POUCH, LEASE_NAME, LEASE_TTL_MS,
    MIN_FREE_SLOTS_FOR_POUCH, WISH_COOLDOWN_MS,
};
use crate::rules::{classify_server_notice, has_full_nrb_set, missing_nrb_star_count, ServerNoticeKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NrbState {
    Idle, CheckGoal, DropTimedReward, CleanBag, OpenPouch, NavKame,
    PickZone, WaitCooldown, SummonDragon, SelectWish, PostWishVerify, Done, Error,
}

impl NrbState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "IDLE", Self::CheckGoal => "CHECK_GOAL",
            Self::DropTimedReward => "DROP_TIMED", Self::CleanBag => "CLEAN_BAG",
            Self::OpenPouch => "OPEN_POUCH", Self::NavKame => "NAV_KAME",
            Self::PickZone => "PICK_ZONE", Self::WaitCooldown => "WAIT_CD",
            Self::SummonDragon => "SUMMON", Self::SelectWish => "SELECT_WISH",
            Self::PostWishVerify => "VERIFY", Self::Done => "DONE", Self::Error => "ERROR",
        }
    }
}

pub struct NrbWishPlugin {
    pub cfg: NrbConfig,
    pub state: NrbState,
    pub session_wishes: u32,
    pub last_reason: String,
    pub is_error: bool,
    pub grace_stop_at_ms: i64,
    pub exit_ready_emitted: bool,
    pub(crate) state_entered_ms: i64,
    pub(crate) state_retries: u8,
    pub(crate) bag_ops: BagOpsState,
    pub(crate) shared_world: Option<Arc<SharedWorld>>,
    pub(crate) preempted: Arc<AtomicBool>,
    pub(crate) bad_zones: HashSet<i8>,
    pub(crate) last_bad_zone_clear_ms: i64,
    pub(crate) last_zone_req_ms: i64,
    pub(crate) wait_pet_seq: Option<u64>,
    pub(crate) server_strict_bag_slots: usize,
    pub(crate) wait_bag_seq: Option<u64>,
    pub(crate) wait_menu_seq: Option<u64>,
    pub(crate) wait_zones_at_ms: Option<i64>,
    pub(crate) active_wish_num: u8,
    pub(crate) last_notice_outcome: ServerNoticeKind,
    pub(crate) last_wish_emitted_at_ms: i64,
    pub(crate) nav_fail_count: u8,
    pub(crate) last_status_emit_ms: i64,
    pub(crate) wall_origin_ms: i64,
    pub(crate) last_emitted_intrinsic_seq: u64,
    pub(crate) wish_start_intrinsic_seq: u64,
    pub(crate) wish_start_intrinsic: String,
    pub(crate) last_keepalive_ms: i64,
    pub(crate) last_use_confirm_seq: u64,
}

impl Default for NrbWishPlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl NrbWishPlugin {
    pub fn new() -> Self {
        Self::new_with_wall_origin(current_unix_ms())
    }

    pub fn new_with_wall_origin(wall_origin_ms: i64) -> Self {
        Self {
            cfg: NrbConfig::default(),
            state: NrbState::Idle,
            session_wishes: 0,
            last_reason: "Chờ bắt đầu".to_string(),
            is_error: false,
            grace_stop_at_ms: 0,
            exit_ready_emitted: false,
            state_entered_ms: 0,
            state_retries: 0,
            bag_ops: BagOpsState::default(),
            shared_world: None,
            preempted: Arc::new(AtomicBool::new(false)),
            bad_zones: HashSet::new(),
            last_bad_zone_clear_ms: 0,
            last_zone_req_ms: 0,
            wait_pet_seq: None,
            server_strict_bag_slots: 0,
            wait_bag_seq: None,
            wait_menu_seq: None,
            wait_zones_at_ms: None,
            active_wish_num: 0,
            last_notice_outcome: ServerNoticeKind::None,
            last_wish_emitted_at_ms: 0,
            nav_fail_count: 0,
            last_status_emit_ms: 0,
            wall_origin_ms,
            last_emitted_intrinsic_seq: 0,
            wish_start_intrinsic_seq: 0,
            wish_start_intrinsic: String::new(),
            last_keepalive_ms: 0,
            last_use_confirm_seq: 0,
        }
    }

    #[inline]
    pub fn wall_now_ms(&self, tick_now_ms: i64) -> i64 {
        self.wall_origin_ms.saturating_add(tick_now_ms)
    }

    fn sanitize_next_wish_clock(&mut self, tick_now_ms: i64) {
        if self.wall_origin_ms > 1_000_000_000_000 {
            let cur_wall = self.wall_now_ms(tick_now_ms);
            // Discard legacy non-epoch uptime values or stale timestamps > 2h in the future.
            if (self.cfg.next_wish_at_ms > 0 && self.cfg.next_wish_at_ms < 1_000_000_000_000)
                || self.cfg.next_wish_at_ms > cur_wall.saturating_add(7_200_000)
            {
                self.cfg.next_wish_at_ms = 0;
            }
        }
    }

    pub fn with_world(world: Arc<SharedWorld>) -> Self {
        let mut p = Self::new();
        p.shared_world = Some(world);
        p
    }

    pub fn has_pending_stop(&self) -> bool {
        self.grace_stop_at_ms > 0 && !self.exit_ready_emitted
    }

    #[inline]
    pub fn needed_pouch_slots(&self, inv: &nro_state::InventoryState) -> usize {
        missing_nrb_star_count(inv).max(1).max(self.server_strict_bag_slots)
    }

    pub(crate) fn transition(&mut self, ctx: &mut ModContext, next: NrbState, reason: &str) {
        let old = self.state;
        self.state = next;
        self.state_entered_ms = ctx.now_ms;
        self.last_reason = reason.to_string();
        if old != next {
            self.state_retries = 0;
            self.wait_pet_seq = None;
            self.wait_bag_seq = None;
            self.wait_menu_seq = None;
            self.wait_zones_at_ms = None;
            let msg = format!(
                "[NRB] [{} -> {}] {} map={} K{} bagFree={}",
                old.label(),
                next.label(),
                reason,
                ctx.state.world.map_id,
                ctx.state.world.zone_id,
                ctx.state.inventory.free_bag_slots()
            );
            ctx.ipc.log(&msg);
            *ctx.hud_status = format!("NRB:{}: {}", next.label(), reason);
        }
    }

    pub(crate) fn finish_done(&mut self, ctx: &mut ModContext, reason: &str) {
        self.is_error = false;
        self.transition(ctx, NrbState::Done, reason);
        self.grace_stop_at_ms = ctx.now_ms.saturating_add(DONE_GRACE_MS);
        self.exit_ready_emitted = false;
        ctx.lease.release(LEASE_NAME);
        let mut m = Map::new();
        m.insert("reason".into(), Value::String(reason.to_string()));
        m.insert("sessionWishes".into(), Value::from(self.session_wishes));
        m.insert("dailyWishes".into(), Value::from(self.cfg.daily_wishes));
        m.insert("totalWishes".into(), Value::from(self.cfg.total_wishes));
        m.insert("wish6Done".into(), Value::Bool(self.cfg.wish6_done));
        m.insert("intrinsic".into(), Value::String(ctx.state.ui.special_skill.current_info.clone()));
        ctx.ipc.send_event("nrb_done", m);
    }

    pub(crate) fn finish_error(&mut self, ctx: &mut ModContext, code: &str, reason: &str) {
        self.is_error = true;
        self.transition(ctx, NrbState::Error, reason);
        self.grace_stop_at_ms = ctx.now_ms.saturating_add(DONE_GRACE_MS);
        self.exit_ready_emitted = false;
        ctx.lease.release(LEASE_NAME);
        let mut m = Map::new();
        m.insert("code".into(), Value::String(code.to_string()));
        m.insert("reason".into(), Value::String(reason.to_string()));
        m.insert("sessionWishes".into(), Value::from(self.session_wishes));
        m.insert("dailyWishes".into(), Value::from(self.cfg.daily_wishes));
        m.insert("totalWishes".into(), Value::from(self.cfg.total_wishes));
        ctx.ipc.send_event("nrb_error", m);
    }

    pub(crate) fn emit_progress(&mut self, ctx: &mut ModContext, force: bool) {
        if !force && ctx.now_ms - self.last_status_emit_ms < 2_000 {
            return;
        }
        self.last_status_emit_ms = ctx.now_ms;
        let mut m = Map::new();
        m.insert("state".into(), Value::String(self.state.label().to_string()));
        m.insert("reason".into(), Value::String(self.last_reason.clone()));
        m.insert("isError".into(), Value::Bool(self.is_error));
        m.insert("sessionWishes".into(), Value::from(self.session_wishes));
        m.insert("dailyWishes".into(), Value::from(self.cfg.daily_wishes));
        m.insert("totalWishes".into(), Value::from(self.cfg.total_wishes));
        m.insert("wish6Done".into(), Value::Bool(self.cfg.wish6_done));
        m.insert("nextWishAtMs".into(), Value::from(self.cfg.next_wish_at_ms));
        m.insert("pouchQty".into(), Value::from(ctx.state.inventory.bag_qty(ITEM_NRB_POUCH)));
        m.insert("freeSlots".into(), Value::from(ctx.state.inventory.free_bag_slots()));
        m.insert("hasFullSet".into(), Value::Bool(has_full_nrb_set(&ctx.state.inventory)));
        m.insert("lastWishNum".into(), Value::from(self.active_wish_num));
        m.insert("intrinsic".into(), Value::String(ctx.state.ui.special_skill.current_info.clone()));
        ctx.ipc.send_event("nrb_progress", m);
    }

    pub(crate) fn resolve_skill_tpl(&self, skill_id: i16) -> Option<i8> {
        self.shared_world
            .as_ref()
            .and_then(|w| w.skill_meta(skill_id).map(|m| m.template_id))
    }

    pub(crate) fn record_wish_completed(&mut self, ctx: &mut ModContext, wish_num: u8) {
        if self.last_wish_emitted_at_ms > 0 && ctx.now_ms - self.last_wish_emitted_at_ms < 3_000 {
            return;
        }
        self.last_wish_emitted_at_ms = ctx.now_ms;
        self.session_wishes = self.session_wishes.saturating_add(1);
        self.cfg.daily_wishes = self.cfg.daily_wishes.saturating_add(1);
        self.cfg.total_wishes = self.cfg.total_wishes.saturating_add(1);
        if wish_num == 6 {
            self.cfg.wish6_done = true;
        }
        self.cfg.next_wish_at_ms = self.wall_now_ms(ctx.now_ms).saturating_add(WISH_COOLDOWN_MS);
        self.emit_progress(ctx, true);
    }

    pub(crate) fn maybe_emit_intrinsic(&mut self, ctx: &mut ModContext) {
        let seq = ctx.state.ui.special_skill.info_seq;
        if seq != self.last_emitted_intrinsic_seq && !ctx.state.ui.special_skill.current_info.is_empty() {
            let prev_seq = self.last_emitted_intrinsic_seq;
            self.last_emitted_intrinsic_seq = seq;
            let info = ctx.state.ui.special_skill.current_info.clone();
            let is_reroll = prev_seq > 0 && self.active_wish_num == 2;
            ctx.ipc.log(&format!(
                "[NRB] {}: {}",
                if is_reroll { "Nội tại nhận được" } else { "Nội tại hiện tại" },
                info
            ));
            let mut im = Map::new();
            im.insert("info".into(), Value::String(info));
            im.insert("isReroll".into(), Value::Bool(is_reroll));
            ctx.ipc.send_event("nrb_intrinsic", im);
        }
    }

    fn handle_preempt_flag(&mut self, ctx: &mut ModContext) {
        if self.preempted.swap(false, Ordering::SeqCst) {
            self.bag_ops.reset_active();
            self.wait_menu_seq = None;
            self.wait_zones_at_ms = None;
            ctx.ipc.log("[NRB] Nhường quyền cho tầng ưu tiên cao hơn");
        }
    }

    pub(crate) fn handle_server_text(&mut self, ctx: &mut ModContext, text: &str) {
        if self.cfg.enabled && !text.trim().is_empty() && matches!(self.state, NrbState::OpenPouch | NrbState::PickZone | NrbState::SummonDragon | NrbState::SelectWish | NrbState::PostWishVerify) {
            ctx.ipc.log(&format!("[NRB] Server: {}", text.trim()));
        }
        match classify_server_notice(text) {
            ServerNoticeKind::DailyLimit => {
                if matches!(self.state, NrbState::SummonDragon | NrbState::SelectWish | NrbState::PostWishVerify | NrbState::OpenPouch) {
                    self.cfg.daily_wishes = DAILY_MAX_WISHES;
                    self.finish_done(ctx, &format!("Server báo hết lượt ngày: {}", text));
                }
            }
            ServerNoticeKind::CooldownSecs(secs) => {
                self.cfg.next_wish_at_ms = self.wall_now_ms(ctx.now_ms).saturating_add(secs.saturating_mul(1000));
                if matches!(self.state, NrbState::SummonDragon | NrbState::SelectWish) {
                    self.transition(ctx, NrbState::WaitCooldown, &format!("Cooldown {}s", secs));
                }
            }
            ServerNoticeKind::ZoneBusy => {
                self.bad_zones.insert(ctx.state.world.zone_id);
                if matches!(self.state, NrbState::SummonDragon | NrbState::SelectWish) {
                    self.transition(ctx, NrbState::PickZone, "Khu đang có người gọi rồng — đổi khu");
                }
            }
            ServerNoticeKind::BagFull => {
                if matches!(self.state, NrbState::OpenPouch | NrbState::SummonDragon) {
                    self.server_strict_bag_slots = MIN_FREE_SLOTS_FOR_POUCH;
                    self.transition(ctx, NrbState::CleanBag, "Server báo thiếu ô trống");
                }
            }
            ServerNoticeKind::WishSuccess => {
                self.last_notice_outcome = ServerNoticeKind::WishSuccess;
            }
            ServerNoticeKind::None => {}
        }
    }
}

impl ModPlugin for NrbWishPlugin {
    fn name(&self) -> &str {
        "NrbWishPlugin"
    }

    fn on_init(&mut self, ctx: &mut ModContext) {
        self.cfg = NrbConfig::from_mod_config(ctx.config);
        self.sanitize_next_wish_clock(ctx.now_ms);
        self.state = NrbState::Idle;
        self.last_reason = if self.cfg.enabled { "Sẵn sàng" } else { "Đang tắt Auto NRB" }.to_string();
    }

    fn on_tick(&mut self, ctx: &mut ModContext, _frame_tick: u64, now_ms: i64) {
        ctx.now_ms = now_ms;
        if ctx.state.in_world() {
            self.maybe_emit_intrinsic(ctx);
        }
        if self.has_pending_stop() {
            if now_ms >= self.grace_stop_at_ms {
                self.exit_ready_emitted = true;
                ctx.ipc.emit_signal("NRB_EXIT_READY", &self.last_reason);
            }
            return;
        }
        if matches!(self.state, NrbState::Done | NrbState::Error) {
            return;
        }
        if !ctx.state.in_world() || !ctx.state.inventory.bag_synced {
            return;
        }
        if !self.cfg.enabled || ctx.config.paused {
            *ctx.hud_status = self.last_reason.clone();
            self.emit_progress(ctx, false);
            return;
        }
        *ctx.hud_status = self.last_reason.clone();

        self.handle_preempt_flag(ctx);
        if !ctx.lease.can_run(LEASE_NAME, LeaseTier::TASK, now_ms) {
            return;
        }

        // Release task lease while MapRouter drives cross-map movement.
        let nav_owned = ctx.nav.as_ref().map(|n| n.is_busy()).unwrap_or(false)
            && matches!(self.state, NrbState::NavKame | NrbState::CleanBag);
        if !nav_owned {
            let pflag = Arc::clone(&self.preempted);
            let _ = ctx.lease.try_acquire(
                LEASE_NAME,
                LeaseTier::TASK,
                LEASE_TTL_MS,
                now_ms,
                Some(Box::new(move |_by| pflag.store(true, Ordering::SeqCst))),
            );
        }

        match self.state {
            NrbState::Idle => self.transition(ctx, NrbState::CheckGoal, "Bắt đầu chu kỳ Auto Ước NRB"),
            NrbState::CheckGoal => self.tick_check_goal(ctx),
            NrbState::DropTimedReward => self.tick_drop_timed(ctx),
            NrbState::CleanBag => self.tick_clean_bag(ctx),
            NrbState::OpenPouch => self.tick_open_pouch(ctx),
            NrbState::NavKame => self.tick_nav_kame(ctx),
            NrbState::PickZone => self.tick_pick_zone(ctx),
            NrbState::WaitCooldown => self.tick_wait_cooldown(ctx),
            NrbState::SummonDragon => self.tick_summon_dragon(ctx),
            NrbState::SelectWish => self.tick_select_wish(ctx),
            NrbState::PostWishVerify => self.tick_post_wish_verify(ctx),
            NrbState::Done | NrbState::Error => {}
        }
        self.emit_progress(ctx, false);
    }

    fn on_chat_command(&mut self, ctx: &mut ModContext, text: &str) -> bool {
        let low = text.trim().to_ascii_lowercase();
        match low.as_str() {
            "/nrb" | "/nrb start" => {
                self.cfg.enabled = true;
                self.is_error = false;
                self.grace_stop_at_ms = 0;
                self.exit_ready_emitted = false;
                self.bag_ops.clear_all_blacklists();
                self.transition(ctx, NrbState::CheckGoal, "Kích hoạt thủ công /nrb");
                true
            }
            "/nrb stop" => {
                self.cfg.enabled = false;
                ctx.lease.release(LEASE_NAME);
                self.transition(ctx, NrbState::Idle, "Đã tắt /nrb stop");
                true
            }
            "/nrb status" => {
                ctx.ipc.log(&format!(
                    "[NRB] state={} wishes={}/{} daily={}/30 reason={}",
                    self.state.label(),
                    self.session_wishes,
                    self.cfg.session_wish_limit,
                    self.cfg.daily_wishes,
                    self.last_reason
                ));
                true
            }
            "/nrb scan" => {
                self.last_emitted_intrinsic_seq = 0;
                self.maybe_emit_intrinsic(ctx);
                if ctx.gate.try_pass(ActionChannel::Npc, ctx.now_ms) {
                    ctx.tx_queue.push_packet(&tx_social::pet_info());
                }
                true
            }
            _ => false,
        }
    }

    fn on_dialog(&mut self, ctx: &mut ModContext, text: &str) {
        self.handle_server_text(ctx, text);
    }

    fn on_server_info(&mut self, ctx: &mut ModContext, text: &str) {
        self.handle_server_text(ctx, text);
    }

    fn on_chat_popup(&mut self, ctx: &mut ModContext, text: &str) {
        self.handle_server_text(ctx, text);
    }

    fn on_zone_list_received(&mut self, _ctx: &mut ModContext) {
        self.wait_zones_at_ms = None;
    }

    fn on_pet_info_received(&mut self, _ctx: &mut ModContext, _status: i8) -> bool {
        matches!(self.state, NrbState::CheckGoal) && self.cfg.wish_mode == 1
    }

    fn on_ipc_command(
        &mut self,
        ctx: &mut ModContext,
        cmd_type: &str,
        fields: &HashMap<String, String>,
    ) {
        match cmd_type {
            "config" | "nrb_config" => {
                if let Some(raw) = get_field_ci(fields, "nrbConfig") {
                    if let Ok(mut parsed) = serde_json::from_str::<NrbConfig>(raw) {
                        parsed.normalize();
                        self.cfg = parsed;
                        self.sanitize_next_wish_clock(ctx.now_ms);
                        ctx.ipc.log("[NRB] Đã đồng bộ cấu hình mới");
                    }
                } else {
                    self.cfg = NrbConfig::from_mod_config(ctx.config);
                    self.sanitize_next_wish_clock(ctx.now_ms);
                }
            }
            "nrb_start" => {
                self.cfg.enabled = true;
                self.is_error = false;
                self.grace_stop_at_ms = 0;
                self.exit_ready_emitted = false;
                self.bag_ops.clear_all_blacklists();
                self.transition(ctx, NrbState::CheckGoal, "Bắt đầu từ QLTK");
            }
            "nrb_stop" => {
                self.cfg.enabled = false;
                ctx.lease.release(LEASE_NAME);
                self.transition(ctx, NrbState::Idle, "Dừng từ QLTK");
            }
            "nrb_scan_intrinsic" => {
                // TeaMobi pushes cmd=112(type=0) automatically on login & after reroll;
                // sending special_skill(0) opens the NPC menu instead of replying with info!
                self.last_emitted_intrinsic_seq = 0;
                self.maybe_emit_intrinsic(ctx);
            }
            _ => {}
        }
    }

    fn on_shutdown(&mut self, ctx: &mut ModContext) {
        self.bag_ops.reset_active();
        ctx.lease.release(LEASE_NAME);
    }
}

fn current_unix_ms() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}
