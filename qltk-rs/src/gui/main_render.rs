//! Header banner painting, custom ListView row coloring, and live telemetry refresh for `main_win.rs`.

#![cfg(windows)]

use crate::gui::main_win::{MainWinState, HEADER_H};
use crate::gui::{format_cooldown, format_power, format_wish_short, mask_user};
use crate::model::RuntimeAccountView;
use crate::win32::{to_wide_null, RECT};
use crate::win32_gui::{
    lv_ensure_row, lv_get_checked, lv_set_checked, lv_set_sub, rgb, set_text, BeginPaint,
    CDDS_ITEMPREPAINT, CDDS_PREPAINT, CDRF_DODEFAULT, CDRF_NEWFONT, CDRF_NOTIFYITEMDRAW,
    DrawTextW, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, EndPaint, FillRect,
    GetClientRect, InvalidateRect, LVM_DELETEITEM, LVM_GETITEMCOUNT, NMLVCUSTOMDRAW, PAINTSTRUCT,
    SelectObject, SendMessageW, SetBkMode, SetTextColor, WM_SETREDRAW,
};

pub unsafe fn paint_header_banner(hwnd: isize, st: &MainWinState) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut rc = RECT::default();
    GetClientRect(hwnd, &mut rc);
    let cw = rc.right - rc.left;

    let hdr_rc = RECT { left: 0, top: 0, right: cw, bottom: HEADER_H };
    FillRect(hdc, &hdr_rc, st.theme.br_header);
    let accent_rc = RECT { left: 0, top: HEADER_H - 2, right: cw, bottom: HEADER_H };
    FillRect(hdc, &accent_rc, st.theme.br_line);

    SetBkMode(hdc, 1);
    let old_f = SelectObject(hdc, st.theme.font_title);
    SetTextColor(hdc, rgb(251, 191, 36));
    let mut r_title = RECT { left: 16, top: 6, right: cw / 2 + 80, bottom: 30 };
    let title_w = to_wide_null("MOD X · H TEAM  —  AUTO ƯỚC NGỌC RỒNG BĂNG");
    DrawTextW(hdc, title_w.as_ptr(), -1, &mut r_title, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

    SelectObject(hdc, st.theme.font_sub);
    SetTextColor(hdc, rgb(125, 211, 252));
    let mut r_sub = RECT { left: 16, top: 30, right: cw / 2 + 120, bottom: 48 };
    let sub_w = to_wide_null("100% Pure Rust Native Win32 · Win Server 2012 R2 – Win 11 · Đảo Kamê (Map 5) · Fail-Closed Proxy");
    DrawTextW(hdc, sub_w.as_ptr(), -1, &mut r_sub, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

    SelectObject(hdc, st.theme.font_bold);
    SetTextColor(hdc, rgb(226, 232, 240));
    let mut r_kpi = RECT { left: cw / 2 - 40, top: 8, right: cw - 16, bottom: 46 };
    let kpi_w = to_wide_null(&st.header_stats);
    DrawTextW(hdc, kpi_w.as_ptr(), -1, &mut r_kpi, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

    SelectObject(hdc, old_f);
    EndPaint(hwnd, &ps);
}

pub unsafe fn handle_lv_customdraw(st: &MainWinState, lp: isize) -> isize {
    let cd = &mut *(lp as *mut NMLVCUSTOMDRAW);
    match cd.nmcd.dw_draw_stage {
        CDDS_PREPAINT => CDRF_NOTIFYITEMDRAW,
        CDDS_ITEMPREPAINT => {
            let idx = cd.nmcd.dw_item_spec;
            let kind = st.row_kinds.get(idx).copied().unwrap_or(0);
            match kind {
                3 => { cd.clr_text_bk = rgb(254, 226, 226); cd.clr_text = rgb(185, 28, 28); }
                2 => { cd.clr_text_bk = rgb(220, 252, 231); cd.clr_text = rgb(22, 101, 52); }
                1 => { cd.clr_text_bk = rgb(224, 242, 254); cd.clr_text = rgb(7, 89, 133); }
                _ => {
                    cd.clr_text_bk = if idx % 2 == 1 { rgb(248, 250, 252) } else { rgb(255, 255, 255) };
                    cd.clr_text = rgb(15, 23, 42);
                }
            }
            CDRF_NEWFONT
        }
        _ => CDRF_DODEFAULT,
    }
}

pub unsafe fn refresh_main_ui(hwnd: isize, st: &mut MainWinState) {
    let accs = st.mgr.snapshot_accounts();
    let proxies = st.mgr.snapshot_proxies();
    let batch = st.mgr.snapshot_batch();
    let ram_mb = st.mgr.total_ram_mb();

    let live_px = proxies.iter().filter(|p| p.live).count();
    let sum_pouches: i32 = accs.iter().map(|a| a.pouch_qty).sum();
    let sum_daily: u32 = accs.iter().map(|a| a.daily_wishes).sum();
    let done_n = accs.iter().filter(|a| a.status == "done").count();
    let err_n = accs.iter().filter(|a| a.is_error || a.status == "error").count();

    let new_hdr = format!(
        "Chạy: {}/{}  |  Túi [1958]: {}  |  Ước hôm nay: {}  |  Xong/Đỏ: {}/{}  |  Proxy Live: {}  |  RAM: {} MB",
        batch.active_count, accs.len(), sum_pouches, sum_daily, done_n, err_n, live_px, ram_mb
    );
    if new_hdr != st.header_stats {
        st.header_stats = new_hdr;
        let hdr_rc = RECT { left: 0, top: 0, right: 4000, bottom: HEADER_H };
        InvalidateRect(hwnd, &hdr_rc, 0);
    }

    set_text(st.btn_batch, if batch.running { "Dừng Cuốn Chiếu" } else { "Bật Cuốn Chiếu" });
    set_text(st.lbl_batch, &format!("Cuốn chiếu: {}", batch.status_text));

    let mut prev_checked = std::collections::HashSet::new();
    for (i, id) in st.row_ids.iter().enumerate() {
        if lv_get_checked(st.lv, i as i32) {
            prev_checked.insert(id.clone());
        }
    }

    SendMessageW(st.lv, WM_SETREDRAW, 0, 0);
    let old_cnt = SendMessageW(st.lv, LVM_GETITEMCOUNT, 0, 0) as usize;
    if old_cnt > accs.len() {
        for i in (accs.len()..old_cnt).rev() {
            SendMessageW(st.lv, LVM_DELETEITEM, i, 0);
        }
    }

    st.row_ids.clear();
    st.row_kinds.clear();
    for (i, a) in accs.iter().enumerate() {
        st.row_ids.push(a.id.clone());
        st.row_kinds.push(row_kind_of(a));
        lv_ensure_row(st.lv, i as i32, &(i + 1).to_string(), i as isize);
        lv_set_checked(st.lv, i as i32, prev_checked.contains(&a.id));

        lv_set_sub(st.lv, i as i32, 1, &mask_user(&a.username, st.privacy));
        lv_set_sub(st.lv, i as i32, 2, &a.server_name);
        let ch = if a.char_name.is_empty() {
            if a.note.is_empty() { "-".into() } else { a.note.clone() }
        } else {
            format!("{} ({})", a.char_name, format_power(a.power))
        };
        lv_set_sub(st.lv, i as i32, 3, &ch);
        let loc = if a.map_id >= 0 {
            format!("{} · K{}", if a.map_name.is_empty() { format!("Map {}", a.map_id) } else { a.map_name.clone() }, a.zone_id)
        } else { "-".into() };
        lv_set_sub(st.lv, i as i32, 4, &loc);
        lv_set_sub(st.lv, i as i32, 5, &format_wish_short(&a.nrb));
        lv_set_sub(st.lv, i as i32, 6, if a.intrinsic.is_empty() { "-" } else { &a.intrinsic });
        let bag = format!("{} túi · {} ô{}", a.pouch_qty, a.free_slots, if a.in_game && a.free_slots < 7 { " (!)" } else { "" });
        lv_set_sub(st.lv, i as i32, 7, &bag);
        let cd = format_cooldown(a.next_wish_at_ms);
        let prog = if cd.is_empty() {
            format!("{}/30 · T{}{}", a.daily_wishes, a.total_wishes, if a.wish6_done { " [U6]" } else { "" })
        } else {
            format!("{}/30 · hồi {}", a.daily_wishes, cd)
        };
        lv_set_sub(st.lv, i as i32, 8, &prog);
        lv_set_sub(st.lv, i as i32, 9, if a.has_proxy { &a.proxy_masked } else { "IP gốc" });
        lv_set_sub(st.lv, i as i32, 10, &format_status_cell(a));
    }
    SendMessageW(st.lv, WM_SETREDRAW, 1, 0);
    InvalidateRect(st.lv, std::ptr::null(), 0);

    let (log_text, log_sig) = {
        let g = st.mgr.inner.lock().unwrap_or_else(|e| e.into_inner());
        let len = g.logs.len();
        let last_len = g.logs.back().map(|s| s.len()).unwrap_or(0);
        let sig = len.wrapping_mul(131) ^ last_len;
        if sig == st.last_log_hash {
            (None, sig)
        } else {
            let joined = g.logs.iter().rev().take(60).cloned().collect::<Vec<_>>().join("\r\n");
            (Some(joined), sig)
        }
    };
    if let Some(txt) = log_text {
        st.last_log_hash = log_sig;
        set_text(st.ed_log, &txt);
    }
}

fn row_kind_of(a: &RuntimeAccountView) -> u8 {
    if a.is_error || a.status == "error" { 3 }
    else if a.status == "done" { 2 }
    else if a.status == "running" || a.status == "starting" { 1 }
    else { 0 }
}

fn format_status_cell(a: &RuntimeAccountView) -> String {
    let tag = match a.status.as_str() {
        "error" => "BÁO ĐỎ",
        "done" => "DONE",
        "running" => if a.active_mode == "visible" { "HIỆN" } else { "ẨN" },
        "starting" => "MỞ",
        _ => "NGHỈ",
    };
    let detail = if !a.reason.is_empty() { a.reason.as_str() } else { a.nrb_state.as_str() };
    if detail.is_empty() { tag.into() } else { format!("[{}] {}", tag, detail) }
}
