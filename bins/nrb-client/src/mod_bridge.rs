//! Clean SSOT bridge connecting `nro-game::GameApp` (real 1-to-1 TeaMobi v250 client)
//! to `nro_core::ModHost` (`SurvivalGuard`, `MapRouter`, `CaptchaSender`, `NrbWishPlugin`, `ModIpc`).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::Arc;

use cs_rt::{CsObj, CsRef, CsStr};
use nrb_plugin::{NrbWishPlugin, ITEM_NRB_POUCH};
use nro_core::{CaptchaSender, IpcHostAction, ModHost, SurvivalGuard};
use nro_game::gen::{Char, ChatPopup, GameCanvas, GameScr, Menu, MsgDlg};
use nro_game::platform::{
    mFont, mGraphics, send_raw_packet, set_disconnect_tap, set_hud_painter, set_packet_tap,
    set_service_tx_filter, GameViewport,
};
use nro_modkit::{ModConfig, SessionTarget};
use nro_proto::cmd::Cmd;
use nro_proto::codec::{BinaryReader, Packet};
use nro_proto::rx_dt::TradePacket;
use nro_proto::rx_social::{ClanPacket, MobCaptchaPacket, PetInfoPacket};
use nro_proto::rx_world::NotMapPacket;
use nro_proto::{decode_packet, RxPacket};
use nro_state::SessionPhase;
use nro_world::{expand_map_grid_to_fit, is_map_grid_too_small, MapRouter, SharedWorld};

#[derive(Default, Clone)]
struct HudOverlayState {
    show: bool,
    line1: String,
    line2: String,
    line3: String,
    line4: String,
}

thread_local! {
    static RX_TAP_QUEUE: RefCell<VecDeque<(bool, i8, Vec<u8>)>> = const { RefCell::new(VecDeque::new()) };
    static DISCONNECT_TAP_QUEUE: RefCell<VecDeque<bool>> = const { RefCell::new(VecDeque::new()) };
    static MANUAL_CAPTCHA_TX: Cell<bool> = const { Cell::new(false) };
    static HUD_OVERLAY: RefCell<HudOverlayState> = const { RefCell::new(HudOverlayState {
        show: true,
        line1: String::new(),
        line2: String::new(),
        line3: String::new(),
        line4: String::new(),
    }) };
}

const MAX_TAP_QUEUE: usize = 2048;

pub struct ModBridge {
    pub host: ModHost,
    pub world: Arc<SharedWorld>,
    pub show_hud: bool,
    pub measured_fps: u32,
}

impl ModBridge {
    pub fn new(world: Arc<SharedWorld>, config: ModConfig, connect_ipc: bool) -> Self {
        let mut cfg = config;
        if !connect_ipc {
            cfg.ipc_port = 0;
        }
        let show_hud = cfg.show_hud;
        let mut host = ModHost::new(Arc::clone(&world), cfg);
        host.register(Box::new(CaptchaSender::new()));
        host.register(Box::new(SurvivalGuard::with_world(Arc::clone(&world))));
        host.register(Box::new(MapRouter::with_world(Arc::clone(&world))));
        host.register(Box::new(NrbWishPlugin::new()));
        host.init(0);

        RX_TAP_QUEUE.with(|q| q.borrow_mut().clear());
        DISCONNECT_TAP_QUEUE.with(|q| q.borrow_mut().clear());
        MANUAL_CAPTCHA_TX.with(|f| f.set(false));
        HUD_OVERLAY.with(|h| {
            let mut b = h.borrow_mut();
            b.show = show_hud;
            b.line1.clear();
            b.line2.clear();
            b.line3.clear();
            b.line4.clear();
        });

        set_packet_tap(Some(Box::new(|is_main, cmd, data| {
            RX_TAP_QUEUE.with(|q| {
                let mut dq = q.borrow_mut();
                if dq.len() >= MAX_TAP_QUEUE {
                    dq.pop_front();
                }
                dq.push_back((is_main, cmd, data.to_vec()));
            });
        })));

        set_disconnect_tap(Some(Box::new(|is_main| {
            DISCONNECT_TAP_QUEUE.with(|q| {
                let mut dq = q.borrow_mut();
                if dq.len() >= 32 {
                    dq.pop_front();
                }
                dq.push_back(is_main);
            });
        })));

        set_service_tx_filter(Some(Box::new(|cmd| {
            if cmd == Cmd::MOB_CAPTCHA {
                MANUAL_CAPTCHA_TX.with(|f| f.set(true));
            }
            true
        })));

        set_hud_painter(Some(Box::new(paint_nrb_hud_overlay)));

        Self {
            host,
            world,
            show_hud,
            measured_fps: 30,
        }
    }

    /// Process all packets observed on `Session_ME`/`Session_ME2`, advance plugins,
    /// and forward outgoing mod packets back through `nro-game`.
    /// Returns `(ui_actions, main_disconnected)`.
    pub fn tick(&mut self, frame_tick: u64, now_ms: i64, connected: bool) -> (Vec<IpcHostAction>, bool) {
        let mut main_disconnected = false;
        while let Some(is_main) = DISCONNECT_TAP_QUEUE.with(|q| q.borrow_mut().pop_front()) {
            self.host.now_ms = now_ms;
            if is_main {
                main_disconnected = true;
                self.host.state.reset_for_reconnect();
                self.host.tx_queue.clear();
            }
            self.host.on_disconnected(is_main);
        }

        if connected && !self.host.state.key_ready {
            self.host.state.key_ready = true;
            if matches!(self.host.state.phase, SessionPhase::Connecting | SessionPhase::Handshake) {
                self.host.state.phase = SessionPhase::LoggingIn;
            }
        }

        let mut drained = 0usize;
        while drained < 256 {
            let Some((_is_main, cmd, data)) = RX_TAP_QUEUE.with(|q| q.borrow_mut().pop_front()) else {
                break;
            };
            drained += 1;
            self.process_tapped_packet(cmd, data, now_ms);
        }

        if MANUAL_CAPTCHA_TX.with(|f| f.replace(false)) {
            self.host.on_captcha_manual();
        }

        self.host.tick(frame_tick, now_ms);

        if self.host.state.in_world() {
            dismiss_obstructing_popups();
        }

        let frames = self.host.tx_queue.drain_all();
        for frame in frames {
            let is_main = matches!(frame.target, SessionTarget::Main);
            sync_game_visual_for_tx(frame.cmd, &frame.payload);
            send_raw_packet(is_main, frame.cmd, frame.payload);
        }

        self.update_hud_snapshot();

        let mut actions = Vec::new();
        while let Some(act) = self.host.pending_ui_actions.pop_front() {
            actions.push(act);
        }
        if self.host.quit_requested {
            actions.push(IpcHostAction::Stop);
        }
        (actions, main_disconnected)
    }

    fn process_tapped_packet(&mut self, cmd: i8, data: Vec<u8>, now_ms: i64) {
        self.host.now_ms = now_ms;
        let pkt = Packet::new(cmd, data);
        let Ok(rx) = decode_packet(&pkt) else { return };

        if let RxPacket::NotMap(NotMapPacket::MapTemplate(ref tpl)) = rx {
            self.host.state.apply_rx(&rx, now_ms);
            let target_map_id = self
                .host
                .state
                .world
                .pending_map_template_queue
                .pop_front()
                .unwrap_or(self.host.state.world.map_id);
            let (max_x, max_y) = compute_map_bounds(&self.host.state);
            let grid = self.world.store_map_template(target_map_id, tpl, max_x, max_y);
            if target_map_id == self.host.state.world.map_id {
                self.host.state.world.tile_types =
                    self.world.build_tile_types(self.host.state.world.tile_id, &grid);
                self.host.state.world.map_grid = Some(grid);
                self.host.state.char.is_loading_map = false;
                self.host.on_map_loaded(self.host.state.world.map_id, self.host.state.world.zone_id);
            }
            return;
        }

        self.host.state.apply_rx(&rx, now_ms);
        self.dispatch_rx_hooks(&rx);
    }

    fn dispatch_rx_hooks(&mut self, rx: &RxPacket) {
        match rx {
            RxPacket::NotMap(nm) => match nm {
                NotMapPacket::UpdateMap(um) => self.world.apply_update_map(um),
                NotMapPacket::UpdateSkill(us) => self.world.apply_update_skill(us),
                NotMapPacket::UpdateItem(ui) => self.world.apply_update_item(ui),
                NotMapPacket::ServerInfoBanner { text } => self.host.on_server_info(text),
                _ => {}
            },
            RxPacket::UpdateData(ud) => {
                if let Ok(mut m) = self.world.meta.write() {
                    m.vs_data = ud.vc_data;
                    m.has_data = true;
                }
            }
            RxPacket::ItemNewBig(ui) => self.world.apply_update_item(ui),
            RxPacket::TileSet(ts) => {
                self.world.apply_tile_set(ts);
                if self.host.state.world.tile_id > 0 {
                    if let Some(grid) = self.host.state.world.map_grid.as_ref() {
                        self.host.state.world.tile_types =
                            self.world.build_tile_types(self.host.state.world.tile_id, grid);
                    }
                }
            }
            RxPacket::MapInfo(m) => {
                let (map_id, zone_id, tile_id) = (m.header.map_id, m.header.zone_id, m.header.tile_id);
                if let Some(grid) = self.world.get_map_grid(map_id) {
                    let (max_x, max_y) = compute_map_bounds(&self.host.state);
                    let fitted = if is_map_grid_too_small(grid.tmw, grid.tmh, max_x, max_y) {
                        Arc::new(expand_map_grid_to_fit(&grid, max_x, max_y))
                    } else {
                        grid
                    };
                    self.host.state.world.tile_types = self.world.build_tile_types(tile_id, &fitted);
                    self.host.state.world.map_grid = Some(fitted);
                    self.host.state.char.is_loading_map = false;
                    self.host.on_map_loaded(map_id, zone_id);
                } else {
                    self.host.state.char.is_loading_map = true;
                    self.host.state.world.pending_map_id = map_id;
                    if self.host.state.world.pending_map_template_queue.len() >= 16 {
                        self.host.state.world.pending_map_template_queue.pop_front();
                    }
                    self.host.state.world.pending_map_template_queue.push_back(map_id);
                }
            }
            RxPacket::ZoneList(_) => self.host.on_zone_list_received(),
            RxPacket::Dialog(text) => self.host.on_dialog(text),
            RxPacket::ServerNotice { text, .. } | RxPacket::BigMessage { text, .. } => {
                self.host.on_server_info(text);
            }
            RxPacket::WorldChatNotice(w) if w.sender.trim().is_empty() && !w.text.trim().is_empty() => {
                self.host.on_server_info(&w.text);
            }
            RxPacket::SecondLogin { wait_secs } if *wait_secs > 0 => {
                self.host.on_server_info(&format!("Xin chờ {} giây", wait_secs));
            }
            RxPacket::ChatMap { char_id, text } => {
                let speaker = if *char_id == self.host.state.char.char_id {
                    self.host.state.char.char_name.clone()
                } else {
                    self.host
                        .state
                        .world
                        .others
                        .iter()
                        .find(|o| o.char_id == *char_id)
                        .map(|o| o.name.clone())
                        .unwrap_or_default()
                };
                self.host.on_char_chat(*char_id, &speaker, text);
            }
            RxPacket::NpcPopup { text, .. } => self.host.on_chat_popup(text),
            RxPacket::ClientInput { title, fields } => {
                let labels: Vec<String> = fields.iter().map(|f| f.label.clone()).collect();
                self.host.on_client_input(title, &labels);
            }
            RxPacket::MobCaptcha(mc) => match mc {
                MobCaptchaPacket::Challenge { png_bytes, challenge } => {
                    self.host.on_captcha_image(png_bytes, challenge);
                }
                MobCaptchaPacket::Exploded => self.host.on_captcha_exploded(),
                MobCaptchaPacket::Other { sub: 1 } => self.host.on_captcha_wrong(),
                MobCaptchaPacket::Other { .. } => {}
            },
            RxPacket::Shop(s) => self.host.on_shop_received(s.shop_type),
            RxPacket::Kigui(k) => {
                self.host.on_kygui_page_received(k.tab_index, k.max_page as i32, k.curr_page as i32);
            }
            RxPacket::Trade(tp) => {
                let pid = self.host.state.ui.trade.partner_id;
                match tp {
                    TradePacket::Invite { from_id } => {
                        if self.host.on_trade_invite_filter(*from_id) {
                            self.host.state.ui.trade.pending_invite_from = 0;
                        }
                        self.host.on_trade_event(0, *from_id, 0);
                    }
                    TradePacket::Open { partner_id } => self.host.on_trade_event(1, *partner_id, 0),
                    TradePacket::PartnerLock { money, .. } => self.host.on_trade_event(6, pid, *money),
                    TradePacket::Closed => self.host.on_trade_event(7, pid, 0),
                    TradePacket::RemoveItem { .. } => self.host.on_trade_event(2, pid, 0),
                    TradePacket::Other { action } => self.host.on_trade_event(*action, pid, 0),
                }
            }
            RxPacket::PetInfo(pi) => {
                let status = match pi {
                    PetInfoPacket::None => -1,
                    PetInfoPacket::HasPet => 0,
                    PetInfoPacket::Full(f) => f.status,
                };
                self.host.on_pet_info_received(status);
            }
            RxPacket::TransportNow { max_time, transport_type } => {
                self.host.on_transport_received(*max_time, *transport_type);
            }
            RxPacket::TeleportShip { char_id, ship_type } => {
                self.host.on_teleport_ship_intercept(*char_id, *ship_type);
            }
            RxPacket::Clan(ClanPacket::Message(_)) => self.host.on_clan_message_received(),
            RxPacket::TextTimer { id, text, secs } => self.host.on_progress_text(*id, text, *secs),
            _ => {}
        }
    }

    fn update_hud_snapshot(&self) {
        let in_world = self.host.state.in_world();
        let show = self.show_hud && in_world;
        HUD_OVERLAY.with(|h| {
            let mut b = h.borrow_mut();
            b.show = show;
            if !show {
                return;
            }
            let name = if self.host.config.mask_credentials {
                "***".to_string()
            } else {
                self.host.state.char.char_name.clone()
            };
            let sm = format_power(self.host.state.char.power);
            let map_id = self.host.state.world.map_id;
            let zone_id = self.host.state.world.zone_id;
            let pouch = self.host.state.inventory.bag_qty(ITEM_NRB_POUCH);
            let free = self.host.state.inventory.free_bag_slots();
            b.line1 = format!("{} - M{} K{} - {}FPS", name, map_id, zone_id, self.measured_fps);
            b.line2 = format!("SM {} - Tui: {} - Trong: {}", sm, pouch, free);
            b.line3 = self.host.hud_status.replace('—', "-");
            let intr = self.host.state.ui.special_skill.current_info.trim();
            b.line4 = if intr.is_empty() { String::new() } else { format!("NT: {}", intr) };
        });
    }

    pub fn shutdown(&mut self) {
        set_packet_tap(None);
        set_disconnect_tap(None);
        set_service_tx_filter(None);
        set_hud_painter(None);
        self.host.shutdown();
    }
}

fn dismiss_obstructing_popups() {
    let cur = GameCanvas::get_currentScreen();
    if cur.is_null() || !GameScr::is_instance(&cur) {
        return;
    }
    let srv_pop = ChatPopup::get_serverChatPopUp();
    if !srv_pop.is_null() {
        ChatPopup::perform(&srv_pop, 1001, CsObj::Null);
    }
    let curr_pop = ChatPopup::get_currChatPopup();
    if !curr_pop.is_null() {
        ChatPopup::set_performDelay(0);
        ChatPopup::perform(&curr_pop, 8000, CsObj::Null);
    }
    let dlg = GameCanvas::get_currentDialog();
    if !dlg.is_null() && MsgDlg::is_instance(&dlg) && !MsgDlg::f(&dlg).isWait.get() {
        GameCanvas::endDlg();
    }
}

fn paint_nrb_hud_overlay(g: CsRef<mGraphics>) {
    HUD_OVERLAY.with(|h| {
        let b = h.borrow();
        if !b.show || b.line1.is_empty() {
            return;
        }
        let lw = GameViewport::get_LogicalWidth();
        let has_line4 = !b.line4.is_empty();
        let box_w = 216i32.min((lw - 44).max(120));
        let box_x = (lw - box_w - 36).max(4);
        let box_y = 4i32;
        let box_h = if has_line4 { 57i32 } else { 44i32 };
        mGraphics::reset(&g);
        mGraphics::fillRect_color(&g, box_x, box_y, box_w, box_h, 0x090F1E, 180);
        mGraphics::fillRect_color(&g, box_x, box_y, box_w, box_h, 0x090F1E, 180);
        mGraphics::setColor(&g, 0x38BDF8);
        mGraphics::drawRect(&g, box_x, box_y, box_w, box_h);

        mGraphics::setClip(&g, box_x + 3, box_y + 2, box_w - 6, box_h - 4);
        let f_yel = mFont::get_tahoma_7b_yellowSmall();
        let f_wht = mFont::get_tahoma_7_whiteSmall();
        let f_st = mFont::get_tahoma_7_white();
        if !f_yel.is_null() {
            mFont::drawString(&f_yel, g.clone(), CsStr::from(b.line1.as_str()), box_x + 5, box_y + 3, 0);
        }
        if !f_wht.is_null() {
            mFont::drawString(&f_wht, g.clone(), CsStr::from(b.line2.as_str()), box_x + 5, box_y + 16, 0);
        }
        if !f_st.is_null() && !b.line3.is_empty() {
            mFont::drawString(&f_st, g.clone(), CsStr::from(b.line3.as_str()), box_x + 5, box_y + 29, 0);
        }
        if has_line4 && !f_yel.is_null() {
            mFont::drawString(&f_yel, g.clone(), CsStr::from(b.line4.as_str()), box_x + 5, box_y + 42, 0);
        }
        mGraphics::reset(&g);
    });
}

fn sync_game_visual_for_tx(cmd: i8, payload: &[u8]) {
    if cmd == Cmd::CHAR_MOVE {
        let mut rd = BinaryReader::new(payload);
        if rd.read_u8().is_ok() {
            if let Ok(x) = rd.read_i16() {
                let me = Char::myCharz();
                if !me.is_null() {
                    me.r().cx.set(x as i32);
                    if let Ok(y) = rd.read_i16() {
                        me.r().cy.set(y as i32);
                    }
                }
            }
        }
    } else if cmd == Cmd::CONFIRM_MENU || cmd == Cmd::OPEN_MENU {
        let menu = GameCanvas::get_menu();
        if !menu.is_null() && menu.r().showMenu.get() {
            Menu::doCloseMenu(&menu);
        }
    }
}

fn compute_map_bounds(st: &nro_state::GameState) -> (i16, i16) {
    let mut mx: i16 = st.char.cx.max(480);
    let mut my: i16 = st.char.cy.max(320);
    for wp in &st.world.waypoints {
        mx = mx.max(wp.max_x);
        my = my.max(wp.max_y);
    }
    for n in &st.world.npcs {
        mx = mx.max(n.x);
        my = my.max(n.y);
    }
    for m in &st.world.mobs {
        mx = mx.max(m.x);
        my = my.max(m.y);
    }
    (mx.saturating_add(48), my.saturating_add(48))
}

fn format_power(p: i64) -> String {
    if p >= 1_000_000_000 {
        format!("{:.2}B", p as f64 / 1e9)
    } else if p >= 1_000_000 {
        format!("{:.1}M", p as f64 / 1e6)
    } else if p >= 1_000 {
        format!("{}K", p / 1_000)
    } else {
        p.to_string()
    }
}
