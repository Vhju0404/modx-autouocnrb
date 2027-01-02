//! Native Win32 5-section Auto Ước Ngọc Rồng Băng Configuration Dialog (mirrors SSOT `NrbConfig`).

#![cfg(windows)]

use std::sync::Arc;

use nrb_plugin::{
    format_id_list, parse_id_list, NrbConfig, INTRINSIC_CATALOG, PET_SKILL_3_CHOICES,
    PET_SKILL_4_CHOICES,
};
use serde_json::json;

use crate::gui::dlg_nrb_save::{commit_cfg, SaveScope};
use crate::gui::dlg_tools::{show_item_picker_dialog, show_settings_dialog};
use crate::gui::{run_modal_window, GuiTheme};
use crate::manager::AppManager;
use crate::win32::{DefWindowProcW, DestroyWindow, PostMessageW, ShowWindow};
use crate::win32_gui::{
    cb_add, cb_get_sel, cb_set_sel, create_ctrl, get_text, is_checked, msg_box, set_checked,
    set_text, BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON, BS_DEFPUSHBUTTON, BS_GROUPBOX, BS_PUSHBUTTON,
    CBN_SELCHANGE, CBS_DROPDOWNLIST, ES_AUTOHSCROLL, ES_NUMBER, EnableWindow, GetWindowLongPtrW,
    InvalidateRect, MB_ICONERROR, MB_ICONINFO, MB_OK, SetWindowLongPtrW, SS_LEFT, UpdateWindow,
    WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLORSTATIC, WM_USER, WS_EX_CLIENTEDGE, WS_GROUP,
    WS_TABSTOP, WS_VSCROLL,
};

const ID_SAVE_DEF: usize = 6001;
const ID_SAVE_TGT: usize = 6002;
const ID_SAVE_ALL: usize = 6003;
const ID_CLOSE: usize = 6004;
const ID_SIZE_TAB: usize = 6005;
const ID_FIXED_ON: usize = 6010;
const ID_WISH_1: usize = 6021;
const ID_WISH_2: usize = 6022;
const ID_WISH_3: usize = 6023;
const ID_WISH_4: usize = 6024;
const ID_WISH_5: usize = 6025;
const ID_WISH_7: usize = 6027;
pub(super) const WISH_RADIO_MODES: [u8; 6] = [1, 2, 3, 4, 5, 7];
const ID_S3_ON: usize = 6031;
const ID_S4_ON: usize = 6032;
const ID_SCAN_INTR: usize = 6035;
const ID_PICK_SELL: usize = 6041;
const ID_PICK_STORE: usize = 6042;
const ID_PICK_DROP: usize = 6043;
const ID_APPLY_PX: usize = 6050;
const ID_PX_MODE: usize = 6051;

pub(super) struct NrbCfgCtx<'a> {
    pub(super) mgr: &'a Arc<AppManager>,
    pub(super) theme: &'a GuiTheme,
    pub(super) target_ids: Vec<String>,
    pub(super) init_nrb: NrbConfig,
    pub(super) init_fps: i32,
    pub(super) init_speed: f64,
    pub(super) init_mode: String,
    // Group 1
    pub(super) chk_open: isize,
    pub(super) chk_drop: isize,
    pub(super) chk_w6: isize,
    pub(super) ed_limit: isize,
    // Group 2
    pub(super) chk_lowpop: isize,
    pub(super) chk_boss: isize,
    pub(super) chk_fixed: isize,
    pub(super) ed_fixed: isize,
    // Group 3
    pub(super) rad_w: [isize; 6],
    pub(super) chk_s3: isize,
    pub(super) cb_s3: isize,
    pub(super) chk_s4: isize,
    pub(super) cb_s4: isize,
    pub(super) lbl_w1_note: isize,
    pub(super) lbl_intr: isize,
    pub(super) cb_intr: isize,
    pub(super) btn_scan: isize,
    pub(super) lbl_pct: isize,
    pub(super) ed_pct: isize,
    pub(super) lbl_pct_note: isize,
    pub(super) lbl_w_desc: isize,
    pub(super) lbl_w7_stop: isize,
    pub(super) ed_w7_stop: isize,
    pub(super) lbl_w7_note: isize,
    // Group 4
    pub(super) ed_sell: isize,
    pub(super) ed_store: isize,
    pub(super) ed_drop: isize,
    // Group 5
    pub(super) ed_fps: isize,
    pub(super) ed_speed: isize,
    pub(super) cb_mode: isize,
    pub(super) chk_px: isize,
    pub(super) cb_px_mode: isize,
    pub(super) ed_px_custom: isize,
}

pub unsafe fn show_nrb_config_dialog(
    parent: isize,
    mgr: &Arc<AppManager>,
    theme: &GuiTheme,
    target_ids: Vec<String>,
) {
    let (init_nrb, init_fps, init_speed, init_mode, target_lbl) = {
        let g = mgr.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(first_id) = target_ids.first() {
            if let Some(acc) = g.data.accounts.iter().find(|a| &a.id == first_id) {
                let lbl = if target_ids.len() == 1 {
                    format!("1 nick: {}", acc.username)
                } else {
                    format!("{} nick đã chọn", target_ids.len())
                };
                (acc.nrb.clone(), acc.target_fps, acc.game_speed, acc.launch_mode.clone(), lbl)
            } else {
                (g.data.default_nrb.clone(), 30, 1.0, g.data.settings.default_mode.clone(), "Mặc định chung".into())
            }
        } else {
            (g.data.default_nrb.clone(), 30, 1.0, g.data.settings.default_mode.clone(), "Mặc định chung".into())
        }
    };

    let mut ctx = NrbCfgCtx {
        mgr, theme, target_ids, init_nrb, init_fps, init_speed, init_mode,
        chk_open: 0, chk_drop: 0, chk_w6: 0, ed_limit: 0,
        chk_lowpop: 0, chk_boss: 0, chk_fixed: 0, ed_fixed: 0,
        rad_w: [0; 6],
        chk_s3: 0, cb_s3: 0, chk_s4: 0, cb_s4: 0, lbl_w1_note: 0,
        lbl_intr: 0, cb_intr: 0, btn_scan: 0, lbl_pct: 0, ed_pct: 0, lbl_pct_note: 0, lbl_w_desc: 0,
        lbl_w7_stop: 0, ed_w7_stop: 0, lbl_w7_note: 0,
        ed_sell: 0, ed_store: 0, ed_drop: 0,
        ed_fps: 0, ed_speed: 0, cb_mode: 0, chk_px: 0, cb_px_mode: 0, ed_px_custom: 0,
    };
    let title = format!("Cài Đặt Auto Ước Ngọc Rồng Băng ({})", target_lbl);
    run_modal_window(
        parent, "ModX_NRB_DlgCfg", &title, 886, 748, cfg_dlg_proc,
        &mut ctx as *mut NrbCfgCtx as isize, theme.br_card,
    );
}

unsafe extern "system" fn cfg_dlg_proc(hwnd: isize, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_CREATE => {
            let cs = *(lp as *const isize);
            let ctx = &mut *(cs as *mut NrbCfgCtx);
            SetWindowLongPtrW(hwnd, -21, cs);
            build_cfg_controls(hwnd, ctx);
            return 0;
        }
        WM_CTLCOLORSTATIC | crate::win32_gui::WM_CTLCOLORBTN => {
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                let ctx = &*(ptr as *const NrbCfgCtx);
                crate::win32_gui::SetBkMode(wp as isize, 1);
                return ctx.theme.br_card;
            }
        }
        WM_COMMAND => {
            let id = wp & 0xFFFF;
            let code = ((wp >> 16) & 0xFFFF) as u16;
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                let ctx = &mut *(ptr as *mut NrbCfgCtx);
                handle_cfg_command(hwnd, ctx, id, code);
                return 0;
            }
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            PostMessageW(0, WM_USER + 99, 0, 0);
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

unsafe fn build_cfg_controls(hwnd: isize, c: &mut NrbCfgCtx) {
    let f = c.theme.font_ui;
    let fb = c.theme.font_bold;
    let fm = c.theme.font_mono;
    let nrb = c.init_nrb.clone();

    let tgt_desc = if c.target_ids.is_empty() {
        "Đang chỉnh: Mặc định chung (áp dụng cho nick mới)".to_string()
    } else {
        format!("Đang chỉnh: {} tài khoản đã chọn (hot-push IPC ngay khi lưu)", c.target_ids.len())
    };
    create_ctrl(hwnd, "STATIC", &tgt_desc, SS_LEFT | crate::win32_gui::SS_NOPREFIX, 0, 14, 15, 344, 20, 0, fb);
    create_ctrl(hwnd, "BUTTON", "Size Tab", BS_PUSHBUTTON | WS_TABSTOP, 0, 362, 10, 68, 28, ID_SIZE_TAB, f);
    create_ctrl(hwnd, "BUTTON", "Lưu Mặc Định", BS_PUSHBUTTON | WS_TABSTOP, 0, 434, 10, 112, 28, ID_SAVE_DEF, f);
    let btn_tgt = create_ctrl(hwnd, "BUTTON", "Lưu Nick Chọn", BS_DEFPUSHBUTTON | WS_TABSTOP, 0, 552, 10, 118, 28, ID_SAVE_TGT, fb);
    if c.target_ids.is_empty() { EnableWindow(btn_tgt, 0); }
    create_ctrl(hwnd, "BUTTON", "Áp Toàn Bộ", BS_PUSHBUTTON | WS_TABSTOP, 0, 676, 10, 106, 28, ID_SAVE_ALL, fb);
    create_ctrl(hwnd, "BUTTON", "Đóng", BS_PUSHBUTTON | WS_TABSTOP, 0, 788, 10, 70, 28, ID_CLOSE, f);

    // GROUP 1
    create_ctrl(hwnd, "BUTTON", "1. Túi Ngọc Rồng Băng [1958] && Quy Tắc Ước Rồng", BS_GROUPBOX, 0, 14, 44, 844, 126, 0, fb);
    c.chk_open = create_ctrl(hwnd, "BUTTON", "Tự mở Túi ngọc rồng băng [1958] khi thiếu bộ 1–7 sao (ưu tiên hành trang trống 7 ô · ngọc 1–7★ dồn chung)", BS_AUTOCHECKBOX | WS_TABSTOP, 0, 28, 66, 816, 22, 0, f);
    c.chk_drop = create_ctrl(hwnd, "BUTTON", "Tự động vứt đồ HSD 90 ngày (Điều ước 3 / 4 / Kẹo Noel có hạn — tự nhập '1'/'ok', KHÔNG vứt Kẹo Noel Vĩnh Viễn)", BS_AUTOCHECKBOX | WS_TABSTOP, 0, 28, 90, 816, 22, 0, f);
    c.chk_w6 = create_ctrl(hwnd, "BUTTON", "Ưu tiên chọn Điều ước 6 (1200 Hồng Ngọc — 1 lần/nick) ngay khi đủ >= 20 lần ước && >= 60 tỉ SM", BS_AUTOCHECKBOX | WS_TABSTOP, 0, 28, 114, 816, 22, 0, f);
    create_ctrl(hwnd, "STATIC", "Giới hạn ước:", SS_LEFT | crate::win32_gui::SS_NOPREFIX, 0, 28, 142, 100, 20, 0, fb);
    c.ed_limit = create_ctrl(hwnd, "EDIT", &nrb.session_wish_limit.to_string(), ES_NUMBER | WS_TABSTOP, WS_EX_CLIENTEDGE, 132, 139, 64, 23, 0, f);
    create_ctrl(hwnd, "STATIC", "bộ / phiên này (nhập 0 = mở không giới hạn, ước tới mục tiêu hoặc server báo hết lượt ngày · hồi 5p/bộ)", SS_LEFT | crate::win32_gui::SS_NOPREFIX, 0, 204, 142, 636, 20, 0, f);
    set_checked(c.chk_open, nrb.auto_open_pouch);
    set_checked(c.chk_drop, nrb.auto_drop_timed);
    set_checked(c.chk_w6, nrb.prefer_wish6);

    // GROUP 2
    create_ctrl(hwnd, "BUTTON", "2. Đảo Kamê (Map 5) · Chọn Khu && Né Tất Cả Boss", BS_GROUPBOX, 0, 14, 178, 844, 94, 0, fb);
    create_ctrl(hwnd, "STATIC", "Map gọi Rồng Băng cố định tại Đảo Kamê (Map 5) — tự động di chuyển về Đảo Kamê trước khi sử dụng Ngọc 1 sao [925].", SS_LEFT | crate::win32_gui::SS_NOPREFIX, 0, 28, 198, 816, 18, 0, f);
    c.chk_lowpop = create_ctrl(hwnd, "BUTTON", "Khu ít người (tự tìm khu vắng)", BS_AUTOCHECKBOX | WS_TABSTOP, 0, 28, 220, 235, 22, 0, f);
    c.chk_boss = create_ctrl(hwnd, "BUTTON", "Né tất cả Boss (gặp Boss tự đổi sang khu khác)", BS_AUTOCHECKBOX | WS_TABSTOP, 0, 276, 220, 340, 22, 0, f);
    c.chk_fixed = create_ctrl(hwnd, "BUTTON", "Khu cố định (tự bỏ tick Né Boss):", BS_AUTOCHECKBOX | WS_TABSTOP, 0, 28, 245, 235, 22, ID_FIXED_ON, f);
    c.ed_fixed = create_ctrl(hwnd, "EDIT", &nrb.fixed_zone.to_string(), ES_NUMBER | WS_TABSTOP, WS_EX_CLIENTEDGE, 268, 243, 56, 23, 0, f);
    create_ctrl(hwnd, "STATIC", "(Chọn khu cứng sẽ tự bỏ tick Né Boss theo đúng quy tắc an toàn)", SS_LEFT | crate::win32_gui::SS_NOPREFIX, 0, 332, 246, 510, 20, 0, f);
    set_checked(c.chk_lowpop, nrb.zone_low_pop);
    set_checked(c.chk_fixed, nrb.fixed_zone_enabled);
    set_checked(c.chk_boss, !nrb.fixed_zone_enabled && nrb.avoid_boss);
    EnableWindow(c.chk_boss, if nrb.fixed_zone_enabled { 0 } else { 1 });
    EnableWindow(c.ed_fixed, if nrb.fixed_zone_enabled { 1 } else { 0 });

    // GROUP 3
    create_ctrl(hwnd, "BUTTON", "3. Chọn 1 Điều Ước Chính (Chỉ chọn 1 trong 6 điều ước — khớp chặt tên trên menu)", BS_GROUPBOX, 0, 14, 280, 844, 152, 0, fb);
    c.rad_w[0] = create_ctrl(hwnd, "BUTTON", "Điều ước 1: Đổi chiêu 3 && 4 Đệ tử", BS_AUTORADIOBUTTON | WS_GROUP | WS_TABSTOP, 0, 28, 302, 260, 22, ID_WISH_1, fb);
    c.rad_w[1] = create_ctrl(hwnd, "BUTTON", "Điều ước 2: Thay đổi Nội tại", BS_AUTORADIOBUTTON | WS_TABSTOP, 0, 298, 302, 220, 22, ID_WISH_2, fb);
    c.rad_w[2] = create_ctrl(hwnd, "BUTTON", "Điều ước 3: Cải trang Siêu Thần (90d)", BS_AUTORADIOBUTTON | WS_TABSTOP, 0, 526, 302, 315, 22, ID_WISH_3, fb);
    c.rad_w[3] = create_ctrl(hwnd, "BUTTON", "Điều ước 4: Black Gohan Rose (90d)", BS_AUTORADIOBUTTON | WS_TABSTOP, 0, 28, 326, 264, 22, ID_WISH_4, fb);
    c.rad_w[4] = create_ctrl(hwnd, "BUTTON", "Điều ước 5: Đeo lưng Kẹo Noel", BS_AUTORADIOBUTTON | WS_TABSTOP, 0, 298, 326, 224, 22, ID_WISH_5, fb);
    c.rad_w[5] = create_ctrl(hwnd, "BUTTON", "Điều ước 7: Giảm 200tr SM (> 40 tỉ)", BS_AUTORADIOBUTTON | WS_TABSTOP, 0, 526, 326, 315, 22, ID_WISH_7, fb);

    // Wish 1 sub-controls
    c.chk_s3 = create_ctrl(hwnd, "BUTTON", "Giữ khi đúng Chiêu 3:", BS_AUTOCHECKBOX | WS_TABSTOP, 0, 28, 358, 158, 22, ID_S3_ON, f);
    c.cb_s3 = create_ctrl(hwnd, "COMBOBOX", "", CBS_DROPDOWNLIST | WS_VSCROLL | WS_TABSTOP, 0, 190, 356, 224, 200, 0, f);
    for (idx, s) in PET_SKILL_3_CHOICES.iter().enumerate() {
        cb_add(c.cb_s3, s.label);
        if s.tpl_id == nrb.pet_keep_s3_tpl { cb_set_sel(c.cb_s3, idx as i32); }
    }
    c.chk_s4 = create_ctrl(hwnd, "BUTTON", "Giữ khi đúng Chiêu 4:", BS_AUTOCHECKBOX | WS_TABSTOP, 0, 434, 358, 158, 22, ID_S4_ON, f);
    c.cb_s4 = create_ctrl(hwnd, "COMBOBOX", "", CBS_DROPDOWNLIST | WS_VSCROLL | WS_TABSTOP, 0, 596, 356, 246, 200, 0, f);
    for (idx, s) in PET_SKILL_4_CHOICES.iter().enumerate() {
        cb_add(c.cb_s4, s.label);
        if s.tpl_id == nrb.pet_keep_s4_tpl { cb_set_sel(c.cb_s4, idx as i32); }
    }
    c.lbl_w1_note = create_ctrl(hwnd, "STATIC", "Nếu tích cả Chiêu 3 và Chiêu 4: Đệ tử phải ra ĐÚNG CẢ 2 CHIÊU (AND) mới báo Done & tắt tab.", SS_LEFT | crate::win32_gui::SS_NOPREFIX, 0, 28, 392, 816, 28, 0, f);
    set_checked(c.chk_s3, nrb.pet_keep_s3_on);
    set_checked(c.chk_s4, nrb.pet_keep_s4_on);
    EnableWindow(c.cb_s3, if nrb.pet_keep_s3_on { 1 } else { 0 });
    EnableWindow(c.cb_s4, if nrb.pet_keep_s4_on { 1 } else { 0 });

    // Wish 2 sub-controls
    c.lbl_intr = create_ctrl(hwnd, "STATIC", "Nội tại cần giữ:", SS_LEFT, 0, 28, 359, 106, 20, 0, fb);
    c.cb_intr = create_ctrl(hwnd, "COMBOBOX", "", CBS_DROPDOWNLIST | WS_VSCROLL | WS_TABSTOP, 0, 138, 356, 586, 320, 0, f);
    let mut sel_intr = 0i32;
    for (idx, it) in INTRINSIC_CATALOG.iter().enumerate() {
        cb_add(c.cb_intr, it.label);
        if it.key == nrb.intrinsic_target { sel_intr = idx as i32; }
    }
    cb_set_sel(c.cb_intr, sel_intr);
    c.btn_scan = create_ctrl(hwnd, "BUTTON", "Nạp từ game", BS_PUSHBUTTON | WS_TABSTOP, 0, 730, 355, 112, 26, ID_SCAN_INTR, f);
    if c.target_ids.len() != 1 { EnableWindow(c.btn_scan, 0); }
    c.lbl_pct = create_ctrl(hwnd, "STATIC", "Điều kiện giữ khi chỉ số >= (%):", SS_LEFT, 0, 28, 393, 198, 20, 0, fb);
    c.ed_pct = create_ctrl(hwnd, "EDIT", &nrb.intrinsic_min_pct.to_string(), ES_NUMBER | WS_TABSTOP, WS_EX_CLIENTEDGE, 232, 390, 68, 23, 0, f);
    let init_intr_note = if c.target_ids.len() == 1 {
        let aid = &c.target_ids[0];
        let known = c.mgr.inner.lock().ok().map(|g| {
            let live = g.runtime.get(aid).map(|s| s.intrinsic.clone()).unwrap_or_default();
            if !live.is_empty() {
                live
            } else {
                g.data.accounts.iter().find(|a| &a.id == aid).map(|a| a.last_intrinsic.clone()).unwrap_or_default()
            }
        }).unwrap_or_default();
        if !known.is_empty() {
            format!("Nội tại nhận được: {}", known)
        } else {
            "Khớp đúng nội tại đã chọn & phần trăm >= ngưỡng sẽ dừng báo Done.".into()
        }
    } else {
        "Khớp đúng nội tại đã chọn & phần trăm >= ngưỡng sẽ dừng báo Done.".into()
    };
    c.lbl_pct_note = create_ctrl(hwnd, "STATIC", &init_intr_note, SS_LEFT | crate::win32_gui::SS_NOPREFIX, 0, 310, 393, 530, 20, 0, f);

    // Wish 3/4/5 description label
    c.lbl_w_desc = create_ctrl(hwnd, "STATIC", "", SS_LEFT | crate::win32_gui::SS_NOPREFIX, 0, 28, 362, 814, 52, 0, f);

    // Wish 7 sub-controls
    c.lbl_w7_stop = create_ctrl(hwnd, "STATIC", "Dừng khi SM <= (tỉ):", SS_LEFT | crate::win32_gui::SS_NOPREFIX, 0, 28, 360, 142, 20, 0, fb);
    c.ed_w7_stop = create_ctrl(hwnd, "EDIT", &nrb.wish7_stop_power_b.to_string(), ES_NUMBER | WS_TABSTOP, WS_EX_CLIENTEDGE, 174, 357, 68, 23, 0, f);
    c.lbl_w7_note = create_ctrl(
        hwnd,
        "STATIC",
        "Nhập 0 = ước tới giới hạn bộ/phiên hoặc tự dừng khi SM <= 40 tỉ. Mỗi lần giảm 200 triệu SM (yêu cầu > 40 tỉ SM). Khóa khớp chặt 'Điều ước 7' trên menu, sai/thiếu là dừng an toàn — KHÔNG BAO GIỜ bấm nhầm ước khác!",
        SS_LEFT | crate::win32_gui::SS_NOPREFIX,
        0,
        28,
        388,
        814,
        36,
        0,
        f,
    );

    let wm = nrb_plugin::WishMode::from_u8(nrb.wish_mode).as_u8();
    let rad_idx = WISH_RADIO_MODES.iter().position(|&m| m == wm).unwrap_or(2);
    set_checked(c.rad_w[rad_idx], true);
    apply_wish_subpanel(hwnd, c, wm);

    // GROUP 4
    create_ctrl(hwnd, "BUTTON", "4. Dọn Hành Trang Theo ID (Bán Uron · Cất Rương Nhà · Vứt)", BS_GROUPBOX, 0, 14, 440, 844, 134, 0, fb);
    create_ctrl(hwnd, "STATIC", "Thiếu 7 ô trống mở Túi [1958] -> dọn theo thứ tự ưu tiên bên dưới. Vẫn thiếu ô sẽ báo ĐỎ ở bảng QLTK.", SS_LEFT | crate::win32_gui::SS_NOPREFIX, 0, 28, 460, 816, 18, 0, f);
    create_ctrl(hwnd, "STATIC", "ID Bán Rác (Uron 24+ht):", SS_LEFT | crate::win32_gui::SS_NOPREFIX, 0, 28, 486, 194, 20, 0, f);
    c.ed_sell = create_ctrl(hwnd, "EDIT", &format_id_list(&nrb.sell_ids), ES_AUTOHSCROLL | WS_TABSTOP, WS_EX_CLIENTEDGE, 226, 483, 528, 23, 0, fm);
    create_ctrl(hwnd, "BUTTON", "Tìm ID", BS_PUSHBUTTON | WS_TABSTOP, 0, 760, 482, 84, 25, ID_PICK_SELL, f);

    create_ctrl(hwnd, "STATIC", "ID Cất Rương (Nhà 21+ht):", SS_LEFT | crate::win32_gui::SS_NOPREFIX, 0, 28, 515, 194, 20, 0, f);
    c.ed_store = create_ctrl(hwnd, "EDIT", &format_id_list(&nrb.store_ids), ES_AUTOHSCROLL | WS_TABSTOP, WS_EX_CLIENTEDGE, 226, 512, 528, 23, 0, fm);
    create_ctrl(hwnd, "BUTTON", "Tìm ID", BS_PUSHBUTTON | WS_TABSTOP, 0, 760, 511, 84, 25, ID_PICK_STORE, f);

    create_ctrl(hwnd, "STATIC", "ID Vứt Bỏ (mặc định 220..226):", SS_LEFT | crate::win32_gui::SS_NOPREFIX, 0, 28, 544, 194, 20, 0, f);
    c.ed_drop = create_ctrl(hwnd, "EDIT", &format_id_list(&nrb.drop_ids), ES_AUTOHSCROLL | WS_TABSTOP, WS_EX_CLIENTEDGE, 226, 541, 528, 23, 0, fm);
    create_ctrl(hwnd, "BUTTON", "Tìm ID", BS_PUSHBUTTON | WS_TABSTOP, 0, 760, 540, 84, 25, ID_PICK_DROP, f);

    // GROUP 5
    create_ctrl(hwnd, "BUTTON", "5. Tối Ưu Tab Game && Proxy (Fail-Closed)", BS_GROUPBOX, 0, 14, 582, 844, 114, 0, fb);
    create_ctrl(hwnd, "STATIC", "FPS (10–60):", SS_LEFT | crate::win32_gui::SS_NOPREFIX, 0, 28, 606, 82, 20, 0, f);
    c.ed_fps = create_ctrl(hwnd, "EDIT", &c.init_fps.to_string(), ES_NUMBER | WS_TABSTOP, WS_EX_CLIENTEDGE, 114, 603, 58, 23, 0, f);
    create_ctrl(hwnd, "STATIC", "Tốc độ (1.0–4.0):", SS_LEFT | crate::win32_gui::SS_NOPREFIX, 0, 188, 606, 108, 20, 0, f);
    c.ed_speed = create_ctrl(hwnd, "EDIT", &format!("{:.1}", c.init_speed), ES_AUTOHSCROLL | WS_TABSTOP, WS_EX_CLIENTEDGE, 300, 603, 62, 23, 0, f);
    create_ctrl(hwnd, "STATIC", "Chế độ mở:", SS_LEFT | crate::win32_gui::SS_NOPREFIX, 0, 382, 606, 76, 20, 0, f);
    c.cb_mode = create_ctrl(hwnd, "COMBOBOX", "", CBS_DROPDOWNLIST | WS_TABSTOP, 0, 462, 602, 200, 100, 0, f);
    cb_add(c.cb_mode, "Chạy Ẩn (Rust IOCP)");
    cb_add(c.cb_mode, "Chạy Hiện (Win32)");
    cb_set_sel(c.cb_mode, if c.init_mode == "visible" { 1 } else { 0 });

    c.chk_px = create_ctrl(hwnd, "BUTTON", "Đổi Proxy cho nick đang chọn khi lưu", BS_AUTOCHECKBOX | WS_TABSTOP, 0, 28, 637, 266, 22, ID_APPLY_PX, f);
    c.cb_px_mode = create_ctrl(hwnd, "COMBOBOX", "", CBS_DROPDOWNLIST | WS_TABSTOP, 0, 302, 635, 208, 100, ID_PX_MODE, f);
    cb_add(c.cb_px_mode, "Tự phân bổ từ Kho Live");
    cb_add(c.cb_px_mode, "Dùng Proxy riêng ->");
    cb_set_sel(c.cb_px_mode, 0);
    c.ed_px_custom = create_ctrl(hwnd, "EDIT", "", ES_AUTOHSCROLL | WS_TABSTOP, WS_EX_CLIENTEDGE, 518, 635, 326, 24, 0, fm);
    EnableWindow(c.cb_px_mode, 0);
    EnableWindow(c.ed_px_custom, 0);

    create_ctrl(hwnd, "STATIC", "Bảo vệ bất khả xâm phạm: Túi [1958] & Ngọc 1–7★ [925–931] tự loại khỏi danh sách bán/cất/vứt.", SS_LEFT | crate::win32_gui::SS_NOPREFIX, 0, 28, 668, 816, 18, 0, c.theme.font_sub);
}

unsafe fn apply_wish_subpanel(hwnd: isize, c: &NrbCfgCtx, wish_mode: u8) {
    let show = |h: isize, on: bool| { ShowWindow(h, if on { 5 } else { 0 }); };
    let is1 = wish_mode == 1;
    let is2 = wish_mode == 2;
    let is345 = matches!(wish_mode, 3 | 4 | 5);
    let is7 = wish_mode == 7;

    for h in [c.chk_s3, c.cb_s3, c.chk_s4, c.cb_s4, c.lbl_w1_note] { show(h, is1); }
    for h in [c.lbl_intr, c.cb_intr, c.btn_scan, c.lbl_pct, c.ed_pct, c.lbl_pct_note] { show(h, is2); }
    show(c.lbl_w_desc, is345);
    for h in [c.lbl_w7_stop, c.ed_w7_stop, c.lbl_w7_note] { show(h, is7); }
    if is345 {
        let desc = match wish_mode {
            3 => "Điều ước 3: Nhận Cải trang Siêu Thần (ID 591 / 905 / 907 / 911 — HSD 90 ngày). Nếu bật 'Vứt đồ HSD 90 ngày', tool tự vứt để tránh đầy rương khi ước số lượng lớn.",
            4 => "Điều ước 4: Nhận Cải trang Black Gohan Rose (ID 883 — HSD 90 ngày). Tự động vứt bản có HSD khi bật vứt đồ HSD để chạy liên tục nhiều lượt.",
            _ => "Điều ước 5: Nhận Đeo lưng Kẹo Noel (ID 1760). Bản có HSD tự vứt (nếu bật); bản VĨNH VIỄN (không có option HSD 93/63/64/252/264) KHÔNG BAO GIỜ bị vứt và báo Done ngay!",
        };
        set_text(c.lbl_w_desc, desc);
    }
    InvalidateRect(hwnd, std::ptr::null(), 1);
    UpdateWindow(hwnd);
}

unsafe fn handle_cfg_command(hwnd: isize, c: &mut NrbCfgCtx, id: usize, code: u16) {
    match id {
        ID_FIXED_ON => {
            let on = is_checked(c.chk_fixed);
            if on { set_checked(c.chk_boss, false); }
            EnableWindow(c.chk_boss, if on { 0 } else { 1 });
            EnableWindow(c.ed_fixed, if on { 1 } else { 0 });
        }
        ID_WISH_1 => apply_wish_subpanel(hwnd, c, 1),
        ID_WISH_2 => apply_wish_subpanel(hwnd, c, 2),
        ID_WISH_3 => apply_wish_subpanel(hwnd, c, 3),
        ID_WISH_4 => apply_wish_subpanel(hwnd, c, 4),
        ID_WISH_5 => apply_wish_subpanel(hwnd, c, 5),
        ID_WISH_7 => apply_wish_subpanel(hwnd, c, 7),
        ID_S3_ON => { EnableWindow(c.cb_s3, if is_checked(c.chk_s3) { 1 } else { 0 }); }
        ID_S4_ON => { EnableWindow(c.cb_s4, if is_checked(c.chk_s4) { 1 } else { 0 }); }
        ID_APPLY_PX | ID_PX_MODE if id == ID_APPLY_PX || code == CBN_SELCHANGE => {
            let on = is_checked(c.chk_px);
            let custom = cb_get_sel(c.cb_px_mode) == 1;
            EnableWindow(c.cb_px_mode, if on { 1 } else { 0 });
            EnableWindow(c.ed_px_custom, if on && custom { 1 } else { 0 });
        }
        ID_SIZE_TAB => {
            show_settings_dialog(hwnd, c.mgr, c.theme);
        }
        ID_SCAN_INTR => {
            if c.target_ids.len() == 1 {
                let aid = &c.target_ids[0];
                let (tx_opt, prev_intr) = c.mgr.inner.lock().ok()
                    .map(|g| (g.ipc_txs.get(aid).cloned(), g.runtime.get(aid).map(|s| s.intrinsic.clone()).unwrap_or_default()))
                    .unwrap_or((None, String::new()));
                if let Some(tx) = tx_opt {
                    let _ = tx.try_send(json!({"type": "nrb_scan_intrinsic"}).to_string());
                    let mut live_intr = prev_intr.clone();
                    for _ in 0..18 {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        if let Ok(g) = c.mgr.inner.lock() {
                            if let Some(cur) = g.runtime.get(aid).map(|s| s.intrinsic.clone()) {
                                if !cur.is_empty() && cur != prev_intr { live_intr = cur; break; }
                                if !cur.is_empty() { live_intr = cur; }
                            }
                        }
                    }
                    if !live_intr.is_empty() {
                        set_text(c.lbl_pct_note, &format!("Nội tại nhận được: {}", live_intr));
                        let f_live = nro_modkit::fold_vi(&live_intr);
                        if let Some((idx, _)) = INTRINSIC_CATALOG.iter().enumerate().find(|(_, it)| f_live.contains(&nro_modkit::fold_vi(it.match_phrase))) {
                            cb_set_sel(c.cb_intr, idx as i32);
                        }
                        msg_box(hwnd, "Nội Tại Hiện Tại", &format!("Đã nạp từ game:\n{}", live_intr), MB_OK | MB_ICONINFO);
                    } else {
                        msg_box(hwnd, "Nạp Nội Tại", "Đã gửi lệnh đọc Nội tại (chờ nhân vật vào map ổn định rồi thử lại).", MB_OK | MB_ICONINFO);
                    }
                } else {
                    msg_box(hwnd, "Nạp Nội Tại", "Tài khoản này chưa chạy in-game.", MB_OK | MB_ICONERROR);
                }
            }
        }
        ID_PICK_SELL => append_picked_id(hwnd, c, c.ed_sell, "Bán Rác (Uron)"),
        ID_PICK_STORE => append_picked_id(hwnd, c, c.ed_store, "Cất Rương Nhà"),
        ID_PICK_DROP => append_picked_id(hwnd, c, c.ed_drop, "Vứt Bỏ"),
        ID_SAVE_DEF => {
            if commit_cfg(hwnd, c, SaveScope::DefaultOnly) {
                msg_box(hwnd, "Đã Lưu", "Đã lưu Cấu Hình Mặc Định Chung.", MB_OK | MB_ICONINFO);
            }
        }
        ID_SAVE_TGT => {
            if commit_cfg(hwnd, c, SaveScope::Targets) {
                DestroyWindow(hwnd);
                PostMessageW(0, WM_USER + 99, 0, 0);
            }
        }
        ID_SAVE_ALL => {
            if commit_cfg(hwnd, c, SaveScope::AllAccounts) {
                msg_box(hwnd, "Đã Áp Dụng", "Đã lưu & đồng bộ cấu hình cho toàn bộ tài khoản.", MB_OK | MB_ICONINFO);
                DestroyWindow(hwnd);
                PostMessageW(0, WM_USER + 99, 0, 0);
            }
        }
        ID_CLOSE => {
            DestroyWindow(hwnd);
            PostMessageW(0, WM_USER + 99, 0, 0);
        }
        _ => {}
    }
}

unsafe fn append_picked_id(hwnd: isize, c: &NrbCfgCtx, ed: isize, lbl: &str) {
    if let Some(picked) = show_item_picker_dialog(hwnd, c.mgr, c.theme, Some(lbl)) {
        let mut ids = parse_id_list(&get_text(ed));
        if !ids.contains(&picked) {
            ids.push(picked);
        }
        let mut tmp = NrbConfig { drop_ids: ids, ..Default::default() };
        tmp.normalize();
        set_text(ed, &format_id_list(&tmp.drop_ids));
    }
}
