//! Inventory cleanup (`SellUron -> StoreHome -> DropItem`) and temporary wish-reward dropper
//! with per-slot fingerprint blacklisting so stuck slots never loop forever 24/7.

use std::collections::HashSet;

use nro_modkit::{fold_vi, ActionChannel, ModContext};
use nro_proto::{tx_social, tx_world};

use crate::constants::{home_map_for_gender, uron_map_for_gender, NPC_CHEST, NPC_URON};
use crate::rules::{find_next_clean_candidate, match_confirm_option, CleanActionKind};

#[derive(Debug, Default)]
pub struct BagOpsState {
    pub unsellable: HashSet<(i8, i16)>,
    pub unstorable: HashSet<(i8, i16)>,
    pub undroppable: HashSet<(i8, i16)>,
    pub timed_drop_blocked: HashSet<(i8, i16)>,
    pub active_slot: Option<(i8, i16)>,
    pub active_kind: Option<CleanActionKind>,
    pub active_started_ms: i64,
    pub active_attempts: u8,
    pub last_menu_seq: u64,
    pub last_sale_confirm_seq: u64,
    pub last_input_seq: u64,
    pub last_item_confirm_seq: u64,
    pub last_bag_seq: u64,
    pub travel_started_ms: i64,
    pub sell_quoted_slot: Option<(i8, i16)>,
    pub sell_quoted_at_ms: i64,
}

impl BagOpsState {
    pub fn reset_active(&mut self) {
        self.active_slot = None;
        self.active_kind = None;
        self.active_started_ms = 0;
        self.active_attempts = 0;
        self.travel_started_ms = 0;
        self.sell_quoted_slot = None;
        self.sell_quoted_at_ms = 0;
    }

    pub fn clear_all_blacklists(&mut self) {
        self.unsellable.clear();
        self.unstorable.clear();
        self.undroppable.clear();
        self.timed_drop_blocked.clear();
    }
}

pub enum CleanStepOutcome {
    InProgress(&'static str),
    NoMoreCandidates,
    NavFailed(&'static str),
}

/// Drive one step of `SellUron -> StoreHome -> DropItem`.
pub fn step_clean_bag(
    ops: &mut BagOpsState,
    ctx: &mut ModContext,
    cfg: &crate::config::NrbConfig,
) -> CleanStepOutcome {
    let now = ctx.now_ms;
    let Some(cand) = find_next_clean_candidate(
        &ctx.state.inventory,
        cfg,
        &ops.unsellable,
        &ops.unstorable,
        &ops.undroppable,
    ) else {
        ops.reset_active();
        return CleanStepOutcome::NoMoreCandidates;
    };

    let fp = (cand.bag_index, cand.template_id);
    if ops.active_slot != Some(fp) || ops.active_kind != Some(cand.kind) {
        ops.active_slot = Some(fp);
        ops.active_kind = Some(cand.kind);
        ops.active_started_ms = now;
        ops.active_attempts = 0;
        ops.last_bag_seq = ctx.state.inventory.bag_seq;
        ops.sell_quoted_slot = None;
        ops.sell_quoted_at_ms = 0;
    } else if ctx.state.inventory.bag_seq != ops.last_bag_seq {
        ops.last_bag_seq = ctx.state.inventory.bag_seq;
        ops.active_started_ms = now;
        ops.active_attempts = 0;
    }

    match cand.kind {
        CleanActionKind::SellUron => step_sell_uron(ops, ctx, fp, now),
        CleanActionKind::StoreHome => step_store_home(ops, ctx, fp, now),
        CleanActionKind::DropItem => step_drop_slot(ops, ctx, fp, now, false),
    }
}

fn step_sell_uron(
    ops: &mut BagOpsState,
    ctx: &mut ModContext,
    fp: (i8, i16),
    now: i64,
) -> CleanStepOutcome {
    let uron_map = uron_map_for_gender(ctx.state.char.gender);
    if ctx.state.world.map_id != uron_map {
        ctx.state.shop_kigui.shop_open = false;
        ctx.state.ui.pending_sale_confirm = None;
        if ops.travel_started_ms == 0 {
            ops.travel_started_ms = now;
        }
        if now - ops.travel_started_ms > 55_000 {
            if let Some(nav) = ctx.nav.as_deref_mut() {
                nav.cancel();
            }
            ops.unsellable.insert(fp);
            ops.reset_active();
            return CleanStepOutcome::NavFailed("Không đi được tới Trạm tàu Uron");
        }
        if let Some(nav) = ctx.nav.as_deref_mut() {
            if !nav.is_busy() || nav.target_map_id() != Some(uron_map) {
                nav.go_to(uron_map);
            }
        }
        return CleanStepOutcome::InProgress("Đi tới Uron bán rác");
    }
    ops.travel_started_ms = 0;

    if now - ops.active_started_ms > 20_000 || ops.active_attempts >= 4 {
        ops.unsellable.insert(fp);
        ops.reset_active();
        return CleanStepOutcome::InProgress("Bỏ qua ô không bán được");
    }

    if ctx.state.ui.sale_confirm_seq != ops.last_sale_confirm_seq {
        if let Some((sale_type, sale_id)) = ctx.state.ui.pending_sale_confirm {
            if ctx.gate.try_pass(ActionChannel::Item, now) {
                ops.last_sale_confirm_seq = ctx.state.ui.sale_confirm_seq;
                ctx.state.ui.pending_sale_confirm = None;
                ops.sell_quoted_slot = None;
                ctx.tx_queue.push_packet(&tx_social::sale_item(1, sale_type, sale_id));
            }
            return CleanStepOutcome::InProgress("Xác nhận bán rác Uron");
        }
    }

    if !(ctx.state.shop_kigui.shop_open && ctx.state.shop_kigui.shop_type == 0) {
        if ctx.state.ui.menu_seq != ops.last_menu_seq {
            if let Some(menu) = ctx.state.ui.menu.clone() {
                if ctx.gate.try_pass(ActionChannel::Npc, now) {
                    ops.last_menu_seq = ctx.state.ui.menu_seq;
                    let idx = menu
                        .options
                        .iter()
                        .position(|o| {
                            let f = fold_vi(o);
                            ["cuahang", "shop", "muaban", "ban"].iter().any(|k| f.contains(k))
                                && !["tuchoi", "dong", "huy"].iter().any(|b| f.contains(b))
                        })
                        .unwrap_or(0) as i8;
                    ctx.state.ui.menu = None;
                    ctx.tx_queue.push_packet(&if menu.use_cmd22 {
                        tx_social::menu(menu.npc_id as i8, idx, 0)
                    } else {
                        tx_social::confirm_menu(menu.npc_id, idx)
                    });
                }
                return CleanStepOutcome::InProgress("Mở cửa hàng Uron");
            }
        }
        if let Some(npc) = ctx.state.world.npcs.iter().find(|n| n.template_id == NPC_URON).cloned() {
            let dist = (ctx.state.char.cx - npc.x).abs() + (ctx.state.char.cy - npc.y).abs();
            if dist > 48 {
                if ctx.gate.try_pass(ActionChannel::Move, now) {
                    ctx.state.char.set_position(npc.x, npc.y);
                    ctx.tx_queue.push_packet(&tx_world::char_move(false, npc.x, Some(npc.y)));
                }
            } else if ctx.gate.try_pass(ActionChannel::Npc, now) {
                ctx.state.ui.last_opened_npc_id = NPC_URON as i16;
                ctx.tx_queue.push_packet(&tx_social::open_menu(NPC_URON as i16));
            }
        }
        return CleanStepOutcome::InProgress("Mở NPC Uron");
    }

    if ops.sell_quoted_slot == Some(fp) && ops.sell_quoted_at_ms > 0 && now - ops.sell_quoted_at_ms >= 2_200 {
        if ctx.gate.try_pass(ActionChannel::Item, now) {
            ops.sell_quoted_slot = None;
            ops.active_attempts = ops.active_attempts.saturating_add(1);
            ctx.tx_queue.push_packet(&tx_social::sale_item(1, 1, fp.0 as i16));
        }
    } else if ops.sell_quoted_slot != Some(fp) && ctx.gate.try_pass(ActionChannel::Item, now) {
        ops.sell_quoted_slot = Some(fp);
        ops.sell_quoted_at_ms = now;
        ops.active_attempts = ops.active_attempts.saturating_add(1);
        ctx.tx_queue.push_packet(&tx_social::sale_item(0, 1, fp.0 as i16));
    }
    CleanStepOutcome::InProgress("Đang bán đồ rác tại Uron")
}

fn step_store_home(
    ops: &mut BagOpsState,
    ctx: &mut ModContext,
    fp: (i8, i16),
    now: i64,
) -> CleanStepOutcome {
    let home = home_map_for_gender(ctx.state.char.gender);
    if ctx.state.world.map_id != home {
        if ops.travel_started_ms == 0 {
            ops.travel_started_ms = now;
        }
        if now - ops.travel_started_ms > 55_000 {
            if let Some(nav) = ctx.nav.as_deref_mut() {
                nav.cancel();
            }
            ops.unstorable.insert(fp);
            ops.reset_active();
            return CleanStepOutcome::NavFailed("Không về được nhà cất rương");
        }
        if let Some(nav) = ctx.nav.as_deref_mut() {
            if !nav.is_busy() || nav.target_map_id() != Some(home) {
                nav.go_to(home);
            }
        }
        return CleanStepOutcome::InProgress("Về nhà cất đồ vào rương");
    }
    ops.travel_started_ms = 0;

    if ctx.state.inventory.box_synced && ctx.state.inventory.free_box_slots() == 0 {
        ops.unstorable.insert(fp);
        ops.reset_active();
        return CleanStepOutcome::InProgress("Rương nhà đã đầy");
    }
    if now - ops.active_started_ms > 10_000 || ops.active_attempts >= 3 {
        ops.unstorable.insert(fp);
        ops.reset_active();
        return CleanStepOutcome::InProgress("Bỏ qua ô không cất được");
    }
    if let Some(npc) = ctx.state.world.npcs.iter().find(|n| n.template_id == NPC_CHEST).cloned() {
        let dist = (ctx.state.char.cx - npc.x).abs() + (ctx.state.char.cy - npc.y).abs();
        if dist > 48 {
            if ctx.gate.try_pass(ActionChannel::Move, now) {
                ctx.state.char.set_position(npc.x, npc.y);
                ctx.tx_queue.push_packet(&tx_world::char_move(false, npc.x, Some(npc.y)));
            }
            return CleanStepOutcome::InProgress("Tiến sát Rương đồ");
        }
    }
    if ctx.gate.try_pass(ActionChannel::Item, now) {
        ops.active_attempts = ops.active_attempts.saturating_add(1);
        ctx.tx_queue.push_packet(&tx_world::get_item(1, fp.0));
    }
    CleanStepOutcome::InProgress("Cất đồ vào rương nhà")
}

/// Drop an item by bag index and answer `ClientInput('1')` / `ConfirmMenu` / `UseItemConfirm`.
/// Used for both normal drop IDs and HSD 90-day wish rewards.
pub fn step_drop_slot(
    ops: &mut BagOpsState,
    ctx: &mut ModContext,
    fp: (i8, i16),
    now: i64,
    is_timed_reward: bool,
) -> CleanStepOutcome {
    if ctx.state.ui.client_input_seq != ops.last_input_seq {
        if let Some(inp) = ctx.state.ui.client_input.clone() {
            if ctx.gate.try_pass(ActionChannel::Npc, now) {
                ops.last_input_seq = ctx.state.ui.client_input_seq;
                ctx.state.ui.client_input = None;
                let vals: Vec<&str> = (0..inp.fields.len().max(1)).map(|_| "1").collect();
                ctx.tx_queue.push_packet(&tx_social::send_client_input(&vals));
                ops.active_started_ms = now;
            }
            return CleanStepOutcome::InProgress("Xác nhận '1' vứt đồ HSD");
        }
    }
    if ctx.state.ui.item_confirm_seq != ops.last_item_confirm_seq {
        if let Some((action, where_loc, idx, _info)) = ctx.state.ui.pending_item_confirm.clone() {
            if ctx.gate.try_pass(ActionChannel::Item, now) {
                ops.last_item_confirm_seq = ctx.state.ui.item_confirm_seq;
                ctx.state.ui.pending_item_confirm = None;
                // Verified 1-to-1 from `Panel.cs:9434` (`idAction == 2004`):
                // `itemObject.type != 0` (drop confirm) -> `use_type = 2`, `type == 0` (use confirm) -> `use_type = 3`.
                let reply_type = if action != 0 { 2 } else { 3 };
                ctx.tx_queue.push_packet(&tx_world::use_item(reply_type, where_loc, idx, -1));
                ops.active_started_ms = now;
            }
            return CleanStepOutcome::InProgress("Xác nhận hộp vứt đồ");
        }
    }
    if ctx.state.ui.menu_seq != ops.last_menu_seq {
        if let Some(menu) = ctx.state.ui.menu.clone() {
            if let Some(ok_idx) = match_confirm_option(&menu.options) {
                if ctx.gate.try_pass(ActionChannel::Npc, now) {
                    ops.last_menu_seq = ctx.state.ui.menu_seq;
                    ctx.state.ui.menu = None;
                    ctx.tx_queue.push_packet(&if menu.use_cmd22 {
                        tx_social::menu(menu.npc_id as i8, ok_idx, 0)
                    } else {
                        tx_social::confirm_menu(menu.npc_id, ok_idx)
                    });
                }
                return CleanStepOutcome::InProgress("Bấm đồng ý vứt đồ");
            }
        }
    }

    if ops.active_attempts >= 3 || now - ops.active_started_ms > 8_000 {
        if is_timed_reward {
            ops.timed_drop_blocked.insert(fp);
        } else {
            ops.undroppable.insert(fp);
        }
        ops.reset_active();
        return CleanStepOutcome::InProgress("Bỏ qua ô không vứt được");
    }

    if ctx.gate.try_pass(ActionChannel::Item, now) {
        ops.active_attempts = ops.active_attempts.saturating_add(1);
        // Verified 1-to-1 from `Panel.cs:9426` (`idAction == 2003` "Bỏ ra đất"):
        // `Service.gI().useItem(type=1, where=1 (bag), index=bag_idx, template=-1)`.
        ctx.tx_queue.push_packet(&tx_world::use_item(1, 1, fp.0, -1));
    }
    CleanStepOutcome::InProgress(if is_timed_reward { "Vứt đồ HSD 90d" } else { "Vứt rác theo ID" })
}
