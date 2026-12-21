//! Tier-1 Pure Logic, Matrix Contract, and Deterministic Simulation Tests (`DST`) for `nrb-plugin`.

use std::collections::HashSet;
use std::sync::Arc;

use nro_modkit::{
    ActionGate, ControlLease, EcoRender, ModConfig, ModContext, ModIpc, ModPlugin, NavControl,
    TxQueue, WorldView,
};
use nro_proto::cmd::Cmd;
use nro_state::{
    GameState, ItemOption, ItemSlot, MapGrid, MenuState, MobState, OtherCharState, PetSkill,
    PetState, SessionPhase, ZoneEntry,
};

use crate::*;

struct DummyWorld;
impl WorldView for DummyWorld {
    fn map_grid(&self, _map_id: u16) -> Option<Arc<MapGrid>> { None }
    fn map_name(&self, map_id: u16) -> Option<String> { Some(format!("Map#{}", map_id)) }
    fn find_floor_y(&self, _map_id: u16, _x: i32, y_hint: i32) -> i32 { y_hint }
    fn shortest_hop_count(&self, _f: u16, _t: u16, _p: i8) -> Option<usize> { Some(1) }
}

struct MockNav { busy: bool, target: Option<u16> }
impl NavControl for MockNav {
    fn go_to(&mut self, goal: u16) -> bool { self.busy = true; self.target = Some(goal); true }
    fn cancel(&mut self) { self.busy = false; self.target = None; }
    fn is_busy(&self) -> bool { self.busy }
    fn target_map_id(&self) -> Option<u16> { self.target }
    fn state_label(&self) -> String { "mock".into() }
}

fn make_item(tpl: i16, qty: i32, idx: i8, opts: &[(i16, i32)]) -> ItemSlot {
    ItemSlot {
        template_id: tpl,
        quantity: qty,
        index_ui: idx,
        info: String::new(),
        content: String::new(),
        options: opts.iter().map(|&(id, param)| ItemOption { id, param }).collect(),
    }
}

fn make_ready_state(map_id: u16, zone_id: i8) -> GameState {
    let mut st = GameState::new();
    st.phase = SessionPhase::InWorld;
    st.char.char_id = 1001;
    st.char.char_name = "TestNRB".into();
    st.char.gender = 0;
    st.char.power = 10_000_000_000;
    st.world.map_id = map_id;
    st.world.zone_id = zone_id;
    st.world.map_entered_ms = 0;
    st.inventory.bag = vec![None; 20];
    st.inventory.box_items = vec![None; 20];
    st.inventory.bag_synced = true;
    st.inventory.box_synced = true;
    st
}

fn step_plugin(
    plugin: &mut NrbWishPlugin,
    st: &mut GameState,
    gate: &mut ActionGate,
    lease: &mut ControlLease,
    nav: &mut MockNav,
    tx: &mut TxQueue,
    now_ms: i64,
) {
    let mut eco = EcoRender::default();
    let mut cfg = ModConfig::default();
    let mut ipc = ModIpc::new();
    let mut hud = String::new();
    let mut relog = false;
    let world = DummyWorld;
    let mut ctx = ModContext {
        state: st,
        gate,
        lease,
        eco: &mut eco,
        config: &mut cfg,
        ipc: &mut ipc,
        tx_queue: tx,
        world: &world,
        nav: Some(nav),
        hud_status: &mut hud,
        now_ms,
        relog_requested: &mut relog,
    };
    plugin.on_tick(&mut ctx, 1, now_ms);
}

#[test]
fn permanent_candy_noel_is_never_dropped_while_timed_rewards_are() {
    let perm_candy = make_item(ITEM_CANDY_NOEL, 1, 0, &[(50, 10), (185, 24)]);
    let timed_candy = make_item(ITEM_CANDY_NOEL, 1, 1, &[(50, 10), (93, 90)]);
    let timed_god = make_item(591, 1, 2, &[(93, 90)]);
    let perm_god = make_item(591, 1, 3, &[(50, 20)]);
    let timed_rose = make_item(ITEM_BLACK_GOHAN_ROSE, 1, 4, &[(63, 89)]);
    let timed_other = make_item(457, 1, 5, &[(93, 5)]);

    assert!(!is_timed_wish_reward(&perm_candy), "permanent Candy Noel MUST be protected");
    assert!(!is_timed_item(&perm_candy), "opt 185 must NOT count as expiry");
    assert!(is_timed_wish_reward(&timed_candy));
    assert!(is_timed_wish_reward(&timed_god));
    assert!(!is_timed_wish_reward(&perm_god));
    assert!(is_timed_wish_reward(&timed_rose));
    assert!(!is_timed_wish_reward(&timed_other));
}

#[test]
fn sacred_nrb_items_cannot_enter_sell_store_or_drop_lists() {
    let ids = parse_id_list("220-226, 1958, 925-931, 457");
    assert!(!ids.contains(&1958));
    for s in 925..=931 {
        assert!(!ids.contains(&s));
    }
    assert_eq!(ids, vec![220, 221, 222, 223, 224, 225, 226, 457]);
}

#[test]
fn pet_skill_matching_enforces_strict_and_when_both_checked() {
    let mut cfg = NrbConfig::default();
    cfg.pet_keep_s3_on = true;
    cfg.pet_keep_s3_tpl = 6; // TDHS (42..=48)
    cfg.pet_keep_s4_on = true;
    cfg.pet_keep_s4_tpl = 19; // Khiên NL (121..=127)

    let mut pet = PetState {
        has_pet: true,
        skills: vec![
            PetSkill { skill_id: 0, more_info: String::new() },
            PetSkill { skill_id: 7, more_info: String::new() },
            PetSkill { skill_id: 42, more_info: String::new() },
            PetSkill { skill_id: 91, more_info: String::new() }, // Biến hình (wrong S4)
        ],
        ..Default::default()
    };
    assert!(!match_pet_skills(&pet, &cfg, |_| None));
    pet.skills[3].skill_id = 123; // Khiên NL
    assert!(match_pet_skills(&pet, &cfg, |_| None));

    // Neither checked -> never bogus Done
    cfg.pet_keep_s3_on = false;
    cfg.pet_keep_s4_on = false;
    assert!(!match_pet_skills(&pet, &cfg, |_| None));
}

#[test]
fn intrinsic_matching_checks_phrase_and_percent_threshold() {
    assert!(match_intrinsic(
        "[Namek] Trị thương +35% tốc độ hồi phục",
        "nm_heal",
        30
    ));
    assert!(!match_intrinsic(
        "[Namek] Trị thương +25% tốc độ hồi phục",
        "nm_heal",
        30
    ));
    assert!(match_intrinsic(
        "Vàng rơi từ quái +180%",
        "gold_drop",
        150
    ));
    assert!(match_intrinsic(
        "Chí mạng liên tục khi HP dưới 45%",
        "crit_low_hp",
        40
    ));
}

#[test]
fn config_normalize_matrix_enforces_fixed_zone_vs_avoid_boss() {
    for fixed_on in [false, true] {
        for avoid_in in [false, true] {
            let mut cfg = NrbConfig {
                fixed_zone_enabled: fixed_on,
                avoid_boss: avoid_in,
                fixed_zone: 120,
                ..Default::default()
            };
            cfg.normalize();
            assert!(cfg.fixed_zone <= 99);
            if fixed_on {
                assert!(!cfg.avoid_boss, "fixed zone must clear avoid_boss");
            } else {
                assert_eq!(cfg.avoid_boss, avoid_in);
            }
        }
    }
}

#[test]
fn clean_bag_follows_sell_store_drop_priority_and_respects_blacklists() {
    let mut st = make_ready_state(MAP_KAME, 0);
    st.inventory.bag[0] = Some(make_item(220, 1, 0, &[])); // drop
    st.inventory.bag[1] = Some(make_item(457, 1, 1, &[])); // store
    st.inventory.bag[2] = Some(make_item(380, 1, 2, &[])); // sell
    let cfg = NrbConfig {
        sell_ids: vec![380],
        store_ids: vec![457],
        drop_ids: vec![220],
        ..Default::default()
    };
    let mut unsell = HashSet::new();
    let mut unstore = HashSet::new();
    let undrop = HashSet::new();

    let c1 = find_next_clean_candidate(&st.inventory, &cfg, &unsell, &unstore, &undrop).unwrap();
    assert_eq!(c1.kind, CleanActionKind::SellUron);
    unsell.insert((2, 380));

    let c2 = find_next_clean_candidate(&st.inventory, &cfg, &unsell, &unstore, &undrop).unwrap();
    assert_eq!(c2.kind, CleanActionKind::StoreHome);
    unstore.insert((1, 457));

    let c3 = find_next_clean_candidate(&st.inventory, &cfg, &unsell, &unstore, &undrop).unwrap();
    assert_eq!(c3.kind, CleanActionKind::DropItem);
    assert_eq!(c3.template_id, 220);
}

#[test]
fn wish6_priority_requires_20_wishes_60b_power_and_not_done() {
    let mut cfg = NrbConfig {
        prefer_wish6: true,
        total_wishes: 19,
        wish6_done: false,
        ..Default::default()
    };
    assert!(!should_prefer_wish6(&cfg, 70_000_000_000));
    cfg.total_wishes = 20;
    assert!(!should_prefer_wish6(&cfg, 59_999_999_999));
    assert!(should_prefer_wish6(&cfg, 60_000_000_000));
    cfg.wish6_done = true;
    assert!(!should_prefer_wish6(&cfg, 99_000_000_000));
}

#[test]
fn dst_full_wish_cycle_avoids_boss_selects_wish_and_waits_cooldown() {
    let mut plugin = NrbWishPlugin::new_with_wall_origin(1_790_000_000_000);
    plugin.cfg = NrbConfig {
        enabled: true,
        wish_mode: 3,
        avoid_boss: true,
        zone_low_pop: true,
        auto_drop_timed: true,
        ..Default::default()
    };
    let mut st = make_ready_state(MAP_KAME, 0);
    // Give full 1..=7★ NRB set
    for (i, &id) in NRB_STAR_IDS.iter().enumerate() {
        st.inventory.bag[i] = Some(make_item(id, 1, i as i8, &[]));
    }
    // Put a Boss in zone 0!
    st.world.others.push(OtherCharState {
        char_id: -999,
        clan_id: -1,
        name: "Broly".into(),
        gender: 2,
        head: 1,
        body: 1,
        leg: 1,
        bag: -1,
        c_dir: 1,
        type_pk: 5,
        c_flag: 0,
        hp: 1_000_000,
        max_hp: 1_000_000,
        x: 300,
        y: 300,
        is_die: false,
        is_invisible: false,
    });
    st.world.zones = vec![
        ZoneEntry { zone_id: 0, num_players: 1, max_players: 15, pts: 0 },
        ZoneEntry { zone_id: 1, num_players: 4, max_players: 15, pts: 0 },
        ZoneEntry { zone_id: 2, num_players: 2, max_players: 15, pts: 0 },
    ];
    st.world.zones_updated_ms = 5_000;

    let mut gate = ActionGate::new();
    let mut lease = ControlLease::new();
    let mut nav = MockNav { busy: false, target: None };
    let mut tx = TxQueue::new();

    // Idle -> CheckGoal -> NavKame -> PickZone (after landing settle 2.4s)
    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 5_000);
    assert_eq!(plugin.state, NrbState::CheckGoal);
    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 5_100);
    assert_eq!(plugin.state, NrbState::NavKame);
    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 5_200);
    assert_eq!(plugin.state, NrbState::PickZone);

    // PickZone must skip zone 0 (boss) and pick lowest non-boss zone (K2)
    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 6_000);
    let frames = tx.drain_all();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].cmd, Cmd::CHANGE_ZONE);
    assert_eq!(frames[0].payload, vec![2]);

    // Simulate entering zone 2 with NO boss
    st.world.zone_id = 2;
    st.world.others.clear();
    st.world.mobs.push(MobState {
        mob_id: 1,
        template_id: 1,
        hp: 100,
        max_hp: 100,
        x: 100,
        y: 300,
        x_first: 100,
        y_first: 300,
        status: 5,
        level_boss: 0,
        is_boss: false,
        is_die: false,
    });
    plugin.cfg.zone_low_pop = false;
    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 11_000);
    assert_eq!(plugin.state, NrbState::SummonDragon);

    // Summon dragon with NRB 1-star [925]
    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 12_000);
    let f2 = tx.drain_all();
    assert_eq!(f2.len(), 1);
    assert_eq!(f2[0].cmd, Cmd::USE_ITEM);

    // Server replies with dragon menu
    st.ui.menu_seq += 1;
    st.ui.menu = Some(MenuState {
        npc_id: 24,
        chat: "Ta sẽ ban cho ngươi 1 điều ước".into(),
        options: vec![
            "Đổi chiêu 3 & 4 đệ tử".into(),
            "Thay đổi nội tại".into(),
            "Cải trang Siêu Thần (90d)".into(),
            "Black Gohan Rose".into(),
            "Kẹo Noel".into(),
        ],
        menu_ids: vec![],
        is_magic_tree: false,
        use_cmd22: false,
    });
    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 12_500);
    assert_eq!(plugin.state, NrbState::SelectWish);
    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 13_000);
    let f3 = tx.drain_all();
    assert_eq!(f3.len(), 1);
    assert_eq!(f3[0].cmd, Cmd::CONFIRM_MENU);
    assert_eq!(f3[0].payload[2], 2); // Wish 3 index 2
    assert_eq!(plugin.state, NrbState::PostWishVerify);

    // Consume the 7-star set & drop a timed 90d Siêu Thần into bag + permanent Candy Noel
    for i in 0..7 {
        st.inventory.bag[i] = None;
    }
    st.inventory.bag[0] = Some(make_item(591, 1, 0, &[(93, 90)]));
    st.inventory.bag[1] = Some(make_item(ITEM_CANDY_NOEL, 1, 1, &[(50, 12)]));
    st.inventory.bag[2] = Some(make_item(ITEM_NRB_POUCH, 5, 2, &[]));
    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 14_000);
    assert_eq!(plugin.session_wishes, 1);
    assert_eq!(plugin.cfg.daily_wishes, 1);
    assert_eq!(plugin.state, NrbState::CheckGoal);

    // Should enter DropTimedReward and ONLY drop slot 0 (591 90d) via Panel.cs:9426 `useItem(1, 1, 0, -1)`
    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 14_500);
    assert_eq!(plugin.state, NrbState::DropTimedReward);
    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 15_000);
    let f4 = tx.drain_all();
    assert_eq!(f4.len(), 1);
    assert_eq!(f4[0].cmd, Cmd::USE_ITEM);
    assert_eq!(f4[0].payload, vec![1, 1, 0]);

    // Simulate server itemRequest drop confirm (`cmd=-43` RX with action=1) -> MUST reply `useItem(2, 1, 0, -1)`!
    st.ui.item_confirm_seq += 1;
    st.ui.pending_item_confirm = Some((1, 1, 0, "Bạn có chắc muốn bỏ vật phẩm này?".into()));
    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 15_500);
    let f5 = tx.drain_all();
    assert_eq!(f5.len(), 1);
    assert_eq!(f5[0].cmd, Cmd::USE_ITEM);
    assert_eq!(f5[0].payload, vec![2, 1, 0]);

    // Verify Unix-epoch wall clock was stored in next_wish_at_ms
    assert!(plugin.cfg.next_wish_at_ms >= 1_790_000_300_000);
}

#[test]
fn dst_bag_full_without_cleanup_reports_error_and_respects_grace() {
    let mut plugin = NrbWishPlugin::new();
    let mut st = make_ready_state(MAP_KAME, 0);
    // 20 full slots with pouch [1958] and no cleanable IDs
    st.inventory.bag = (0..20)
        .map(|i| {
            let tpl = if i == 0 { ITEM_NRB_POUCH } else { 500 + i as i16 };
            Some(make_item(tpl, 1, i as i8, &[]))
        })
        .collect();
    let mut gate = ActionGate::new();
    let mut lease = ControlLease::new();
    let mut nav = MockNav { busy: false, target: None };
    let mut tx = TxQueue::new();

    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 1_000);
    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 1_100);
    assert_eq!(plugin.state, NrbState::CleanBag);
    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 1_200);
    assert_eq!(plugin.state, NrbState::Error);
    assert!(plugin.is_error);
    assert!(plugin.has_pending_stop());

    // Before 1.5s grace expires, exit_ready_emitted stays false
    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 2_000);
    assert!(!plugin.exit_ready_emitted);
    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 3_000);
    assert!(plugin.exit_ready_emitted);
}

#[test]
fn unknown_wish_menu_refuses_blind_click_and_reports_mismatch() {
    let opts = vec!["Điều ước bí mật A".into(), "Điều ước bí mật B".into()];
    assert_eq!(match_wish_menu_option(&opts, 3, -1), None);
    assert_eq!(match_wish_menu_option(&opts, 3, 1), Some(1));
    assert_eq!(
        classify_server_notice("Bạn đã ước tối đa 30/30 bộ hôm nay"),
        ServerNoticeKind::DailyLimit
    );
    assert_eq!(
        classify_server_notice("Vui lòng chờ 5 phút để gọi Rồng Băng tiếp"),
        ServerNoticeKind::CooldownSecs(300)
    );
    assert_eq!(
        classify_server_notice("Vui lòng chờ 4 phút 30 giây nữa để ước rồng"),
        ServerNoticeKind::CooldownSecs(270)
    );
    assert_eq!(
        classify_server_notice("Đang có người gọi rồng ở khu này"),
        ServerNoticeKind::ZoneBusy
    );
}

#[test]
fn dst_wish5_permanent_candy_noel_stops_immediately_and_wait_cooldown_heartbeats() {
    let mut plugin = NrbWishPlugin::new_with_wall_origin(1_790_000_000_000);
    plugin.cfg.wish_mode = 5;
    let mut st = make_ready_state(MAP_KAME, 0);
    st.inventory.bag[0] = Some(make_item(ITEM_CANDY_NOEL, 1, 0, &[(50, 15)])); // permanent!
    let mut gate = ActionGate::new();
    let mut lease = ControlLease::new();
    let mut nav = MockNav { busy: false, target: None };
    let mut tx = TxQueue::new();

    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 1_000);
    step_plugin(&mut plugin, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 1_200);
    assert_eq!(plugin.state, NrbState::Done);

    // Also verify 2-step dragon summon confirm + Anti-MKN heartbeat in WaitCooldown
    let mut p2 = NrbWishPlugin::new_with_wall_origin(1_790_000_000_000);
    p2.cfg.wish_mode = 3;
    p2.cfg.next_wish_at_ms = 1_790_000_300_000;
    p2.state = NrbState::WaitCooldown;
    st.inventory.bag[0] = None;
    st.char.set_position(320, 312);
    step_plugin(&mut p2, &mut st, &mut gate, &mut lease, &mut nav, &mut tx, 26_000);
    let hb = tx.drain_all();
    assert_eq!(hb.len(), 1);
    assert_eq!(hb[0].cmd, Cmd::CHAR_MOVE);

    // 2-step summon menu helper (including real sv7 ["Đồng ý", "Từ chối"] without Đóng false-reject)
    assert_eq!(match_summon_confirm_option(&["Đồng ý".into(), "Từ chối".into()]), Some(0));
    assert_eq!(match_summon_confirm_option(&["Đóng".into(), "Hủy".into()]), None);
    assert_eq!(crate::rules::match_confirm_option(&["Đồng ý".into(), "Từ chối".into()]), Some(0));
    assert_eq!(match_summon_confirm_option(&["Ước Rồng Băng".into(), "Đóng".into()]), Some(0));
    assert_eq!(match_summon_confirm_option(&["Thay đổi nội tại".into(), "Đóng".into()]), None);
    let real_sv7_wishes: Vec<String> = (1..=6).map(|i| format!("Điều ước {}", i)).collect();
    for w in 1u8..=6 {
        assert_eq!(match_wish_menu_option(&real_sv7_wishes, w, -1), Some((w - 1) as i8));
    }
    assert_eq!(match_summon_confirm_option(&real_sv7_wishes), None);
    assert_eq!(crate::rules::parse_dragon_wish_count("... (Đã ước 21 lần)"), Some(21));
    // Passive event NPC (Ông già Noel) must NOT trigger boss evasion
    let mut w_noel = nro_state::WorldMapState::default();
    w_noel.others.push(OtherCharState {
        char_id: -9, clan_id: -1, name: "Ông già Noel".into(), gender: 0, head: 1, body: 1, leg: 1,
        bag: -1, c_dir: 1, type_pk: 5, c_flag: 0, hp: 100, max_hp: 100, x: 100, y: 300,
        is_die: false, is_invisible: false,
    });
    assert!(!has_boss_in_zone(&w_noel));
}
