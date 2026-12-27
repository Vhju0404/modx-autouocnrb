//! Native Win32 utility dialogs: RMS Item ID Picker, Wish History + CSV, VPS Settings.

#![cfg(windows)]

use std::sync::Arc;

use crate::gui::{run_modal_window, GuiTheme};
use crate::http_api_extra::build_history_csv;
use crate::items::search_items;
use crate::manager::AppManager;
use crate::win32::{DefWindowProcW, DestroyWindow, PostMessageW};
use crate::win32_gui::{
    cb_add, cb_get_sel, cb_set_sel, create_ctrl, get_text, is_checked, lv_ensure_row, lv_insert_col,
    lv_selected_idx, lv_set_sub, msg_box, set_checked, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON,
    BS_PUSHBUTTON, CBS_DROPDOWNLIST, EN_CHANGE, ES_AUTOHSCROLL, ES_NUMBER, GetWindowLongPtrW,
    LVM_DELETEALLITEMS, LVM_SETEXTENDEDLISTVIEWSTYLE, LVS_EX_DOUBLEBUFFER, LVS_EX_FULLROWSELECT,
    LVS_EX_GRIDLINES, LVS_REPORT, LVS_SHOWSELALWAYS, LVS_SINGLESEL, MB_ICONERROR, MB_ICONINFO,
    MB_OK, NMHDR, NM_DBLCLK, SendMessageW, SetWindowLongPtrW, SS_LEFT, WM_CLOSE, WM_COMMAND,
    WM_CREATE, WM_CTLCOLORSTATIC, WM_NOTIFY, WM_USER, WS_EX_CLIENTEDGE, WS_TABSTOP,
};

// =========================================================================
// 1. Live RMS Item ID Picker (`vj^n^ritem1.rs`)
// =========================================================================
struct ItemPickerCtx<'a> {
    mgr: &'a Arc<AppManager>,
    theme: &'a GuiTheme,
    allow_pick: bool,
    ed_search: isize,
    lv: isize,
    hit_ids: Vec<i16>,
    picked: Option<i16>,
}

pub unsafe fn show_item_picker_dialog(
    parent: isize,
    mgr: &Arc<AppManager>,
    theme: &GuiTheme,
    target_label: Option<&str>,
) -> Option<i16> {
    let mut ctx = ItemPickerCtx {
        mgr,
        theme,
        allow_pick: target_label.is_some(),
        ed_search: 0,
        lv: 0,
        hit_ids: Vec::new(),
        picked: None,
    };
    let title = match target_label {
        Some(lbl) => format!("Tìm ID Vật Phẩm (RMS) -> {}", lbl),
        None => "Tra Cứu ID Vật Phẩm Từ RMS Game (vj^n^ritem1.rs)".into(),
    };
    run_modal_window(
        parent, "ModX_NRB_DlgItems", &title, 620, 480, item_picker_proc,
        &mut ctx as *mut ItemPickerCtx as isize, theme.br_bg,
    );
    ctx.picked
}

unsafe extern "system" fn item_picker_proc(hwnd: isize, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_CREATE => {
            let cs = *(lp as *const isize);
            let ctx = &mut *(cs as *mut ItemPickerCtx);
            SetWindowLongPtrW(hwnd, -21, cs);
            let f = ctx.theme.font_ui;
            let fb = ctx.theme.font_bold;

            create_ctrl(hwnd, "STATIC", "Tìm tên hoặc ID (vd: 1958, keo noel, sieu than, da luc bao):", SS_LEFT, 0, 14, 12, 580, 20, 0, fb);
            ctx.ed_search = create_ctrl(hwnd, "EDIT", "", ES_AUTOHSCROLL | WS_TABSTOP, WS_EX_CLIENTEDGE, 14, 34, 580, 26, 2001, f);

            ctx.lv = create_ctrl(
                hwnd, "SysListView32", "",
                LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS | WS_TABSTOP,
                WS_EX_CLIENTEDGE, 14, 68, 580, 326, 2002, f,
            );
            SendMessageW(ctx.lv, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_GRIDLINES | LVS_EX_DOUBLEBUFFER) as isize);
            lv_insert_col(ctx.lv, 0, "ID", 76);
            lv_insert_col(ctx.lv, 1, "Tên Vật Phẩm (RMS Thật)", 395);
            lv_insert_col(ctx.lv, 2, "Type", 78);

            if ctx.allow_pick {
                create_ctrl(hwnd, "BUTTON", "+ Chọn ID Này", BS_DEFPUSHBUTTON | WS_TABSTOP, 0, 376, 404, 126, 30, 2010, fb);
            }
            create_ctrl(hwnd, "BUTTON", "Đóng", BS_PUSHBUTTON | WS_TABSTOP, 0, 510, 404, 84, 30, 2011, f);
            refresh_item_hits(ctx);
            return 0;
        }
        WM_CTLCOLORSTATIC => {
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                let ctx = &*(ptr as *const ItemPickerCtx);
                crate::win32_gui::SetBkMode(wp as isize, 1);
                return ctx.theme.br_bg;
            }
        }
        WM_COMMAND => {
            let id = wp & 0xFFFF;
            let code = ((wp >> 16) & 0xFFFF) as u16;
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                let ctx = &mut *(ptr as *mut ItemPickerCtx);
                if id == 2001 && code == EN_CHANGE {
                    refresh_item_hits(ctx);
                    return 0;
                } else if id == 2010 {
                    let sel = lv_selected_idx(ctx.lv);
                    if sel >= 0 && (sel as usize) < ctx.hit_ids.len() {
                        ctx.picked = Some(ctx.hit_ids[sel as usize]);
                        DestroyWindow(hwnd);
                        PostMessageW(0, WM_USER + 99, 0, 0);
                    }
                    return 0;
                } else if id == 2011 {
                    DestroyWindow(hwnd);
                    PostMessageW(0, WM_USER + 99, 0, 0);
                    return 0;
                }
            }
        }
        WM_NOTIFY => {
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 && lp != 0 {
                let hdr = &*(lp as *const NMHDR);
                let ctx = &mut *(ptr as *mut ItemPickerCtx);
                if hdr.id_from == 2002 && hdr.code == NM_DBLCLK && ctx.allow_pick {
                    let sel = lv_selected_idx(ctx.lv);
                    if sel >= 0 && (sel as usize) < ctx.hit_ids.len() {
                        ctx.picked = Some(ctx.hit_ids[sel as usize]);
                        DestroyWindow(hwnd);
                        PostMessageW(0, WM_USER + 99, 0, 0);
                    }
                }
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

unsafe fn refresh_item_hits(ctx: &mut ItemPickerCtx) {
    let q = get_text(ctx.ed_search);
    let hits = search_items(&ctx.mgr.items, q.trim(), 120);
    SendMessageW(ctx.lv, LVM_DELETEALLITEMS, 0, 0);
    ctx.hit_ids.clear();
    for (i, it) in hits.iter().enumerate() {
        ctx.hit_ids.push(it.id);
        lv_ensure_row(ctx.lv, i as i32, &it.id.to_string(), i as isize);
        lv_set_sub(ctx.lv, i as i32, 1, &it.name);
        lv_set_sub(ctx.lv, i as i32, 2, &it.item_type.to_string());
    }
}

// =========================================================================
// 2. Wish History Dialog + CSV Export
// =========================================================================
struct HistDlgCtx<'a> {
    mgr: &'a Arc<AppManager>,
    theme: &'a GuiTheme,
    lv: isize,
}

pub unsafe fn show_history_dialog(parent: isize, mgr: &Arc<AppManager>, theme: &GuiTheme) {
    let mut ctx = HistDlgCtx { mgr, theme, lv: 0 };
    run_modal_window(
        parent, "ModX_NRB_DlgHist", "Lịch Sử Ước Ngọc Rồng Băng & Đối Soát",
        840, 500, hist_dlg_proc, &mut ctx as *mut HistDlgCtx as isize, theme.br_bg,
    );
}

unsafe extern "system" fn hist_dlg_proc(hwnd: isize, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_CREATE => {
            let cs = *(lp as *const isize);
            let ctx = &mut *(cs as *mut HistDlgCtx);
            SetWindowLongPtrW(hwnd, -21, cs);
            let f = ctx.theme.font_ui;
            let fb = ctx.theme.font_bold;

            ctx.lv = create_ctrl(hwnd, "SysListView32", "", LVS_REPORT | LVS_SHOWSELALWAYS | WS_TABSTOP, WS_EX_CLIENTEDGE, 14, 14, 796, 400, 4001, f);
            SendMessageW(ctx.lv, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_GRIDLINES | LVS_EX_DOUBLEBUFFER) as isize);
            lv_insert_col(ctx.lv, 0, "Thời Gian", 140);
            lv_insert_col(ctx.lv, 1, "Tài Khoản", 145);
            lv_insert_col(ctx.lv, 2, "Server", 92);
            lv_insert_col(ctx.lv, 3, "Ước", 66);
            lv_insert_col(ctx.lv, 4, "Kết Quả", 80);
            lv_insert_col(ctx.lv, 5, "Chi Tiết", 245);

            create_ctrl(hwnd, "BUTTON", "Xuất CSV Excel", BS_DEFPUSHBUTTON | WS_TABSTOP, 0, 14, 424, 130, 30, 4010, fb);
            create_ctrl(hwnd, "BUTTON", "Xóa Lịch Sử", BS_PUSHBUTTON | WS_TABSTOP, 0, 152, 424, 110, 30, 4011, f);
            create_ctrl(hwnd, "BUTTON", "Đóng", BS_PUSHBUTTON | WS_TABSTOP, 0, 720, 424, 90, 30, 4012, f);
            fill_history_lv(ctx);
            return 0;
        }
        WM_COMMAND => {
            let id = wp & 0xFFFF;
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                let ctx = &mut *(ptr as *mut HistDlgCtx);
                if id == 4010 {
                    let csv = build_history_csv(ctx.mgr);
                    let dst = ctx.mgr.store.data_dir.join("lich-su-uoc-nrb.csv");
                    match std::fs::write(&dst, csv) {
                        Ok(()) => { msg_box(hwnd, "Xuất CSV Thành Công", &format!("Đã lưu file:\n{}", dst.display()), MB_OK | MB_ICONINFO); }
                        Err(e) => { msg_box(hwnd, "Lỗi Xuất CSV", &e.to_string(), MB_OK | MB_ICONERROR); }
                    }
                } else if id == 4011 {
                    if let Ok(mut g) = ctx.mgr.inner.lock() { g.data.history.clear(); }
                    let _ = ctx.mgr.save_current();
                    fill_history_lv(ctx);
                } else if id == 4012 {
                    DestroyWindow(hwnd);
                    PostMessageW(0, WM_USER + 99, 0, 0);
                }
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

unsafe fn fill_history_lv(ctx: &HistDlgCtx) {
    SendMessageW(ctx.lv, LVM_DELETEALLITEMS, 0, 0);
    let hist = ctx.mgr.inner.lock().map(|g| g.data.history.clone()).unwrap_or_default();
    for (i, h) in hist.iter().enumerate() {
        lv_ensure_row(ctx.lv, i as i32, &h.time, i as isize);
        lv_set_sub(ctx.lv, i as i32, 1, &h.account);
        lv_set_sub(ctx.lv, i as i32, 2, &h.server_name);
        lv_set_sub(ctx.lv, i as i32, 3, &format!("Ước {}", h.wish_mode));
        lv_set_sub(ctx.lv, i as i32, 4, &h.status);
        lv_set_sub(ctx.lv, i as i32, 5, &h.detail);
    }
}

// =========================================================================
// 3. Global VPS Settings Dialog
// =========================================================================
struct SetDlgCtx<'a> {
    mgr: &'a Arc<AppManager>,
    theme: &'a GuiTheme,
    ed_thr: isize,
    ed_stag: isize,
    cb_mode: isize,
    ed_w: isize,
    ed_h: isize,
    chk_close: isize,
    ed_assets: isize,
    chk_cap: isize,
    ed_cap_url: isize,
    ed_cap_key: isize,
}

pub unsafe fn show_settings_dialog(parent: isize, mgr: &Arc<AppManager>, theme: &GuiTheme) {
    let mut ctx = SetDlgCtx {
        mgr, theme,
        ed_thr: 0, ed_stag: 0, cb_mode: 0, ed_w: 0, ed_h: 0,
        chk_close: 0, ed_assets: 0, chk_cap: 0, ed_cap_url: 0, ed_cap_key: 0,
    };
    run_modal_window(
        parent, "ModX_NRB_DlgSet", "Cài Đặt Chung, Captcha AI & Tối Ưu VPS",
        500, 495, set_dlg_proc, &mut ctx as *mut SetDlgCtx as isize, theme.br_bg,
    );
}

unsafe extern "system" fn set_dlg_proc(hwnd: isize, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_CREATE => {
            let cs = *(lp as *const isize);
            let ctx = &mut *(cs as *mut SetDlgCtx);
            SetWindowLongPtrW(hwnd, -21, cs);
            let f = ctx.theme.font_ui;
            let fb = ctx.theme.font_bold;
            let st = ctx.mgr.inner.lock().map(|g| g.data.settings.clone()).unwrap_or_default();

            create_ctrl(hwnd, "STATIC", "Số luồng cuốn chiếu tối đa (1–200):", SS_LEFT, 0, 16, 16, 225, 20, 0, fb);
            ctx.ed_thr = create_ctrl(hwnd, "EDIT", &st.max_threads.to_string(), ES_NUMBER | WS_TABSTOP, WS_EX_CLIENTEDGE, 16, 38, 210, 25, 0, f);

            create_ctrl(hwnd, "STATIC", "Giãn nhịp mở tab (ms):", SS_LEFT, 0, 246, 16, 220, 20, 0, fb);
            ctx.ed_stag = create_ctrl(hwnd, "EDIT", &st.stagger_ms.to_string(), ES_NUMBER | WS_TABSTOP, WS_EX_CLIENTEDGE, 246, 38, 220, 25, 0, f);

            create_ctrl(hwnd, "STATIC", "Chế độ mặc định cho nick mới:", SS_LEFT, 0, 16, 74, 225, 20, 0, fb);
            ctx.cb_mode = create_ctrl(hwnd, "COMBOBOX", "", CBS_DROPDOWNLIST | WS_TABSTOP, 0, 16, 96, 450, 120, 0, f);
            cb_add(ctx.cb_mode, "Chạy Ẩn (nro-nrb-swarm.exe · 1 tiến trình IOCP siêu nhẹ VPS)");
            cb_add(ctx.cb_mode, "Chạy Hiện (nro-nrb-client.exe · Cửa sổ GDI xem trực tiếp)");
            cb_set_sel(ctx.cb_mode, if st.default_mode == "visible" { 1 } else { 0 });

            create_ctrl(hwnd, "STATIC", "Rộng cửa sổ Hiện (px):", SS_LEFT, 0, 16, 134, 170, 20, 0, fb);
            ctx.ed_w = create_ctrl(hwnd, "EDIT", &st.tab_width.to_string(), ES_NUMBER | WS_TABSTOP, WS_EX_CLIENTEDGE, 16, 156, 210, 25, 0, f);
            create_ctrl(hwnd, "STATIC", "Cao cửa sổ Hiện (px):", SS_LEFT, 0, 246, 134, 170, 20, 0, fb);
            ctx.ed_h = create_ctrl(hwnd, "EDIT", &st.tab_height.to_string(), ES_NUMBER | WS_TABSTOP, WS_EX_CLIENTEDGE, 246, 156, 220, 25, 0, f);

            ctx.chk_close = create_ctrl(hwnd, "BUTTON", "Tự đóng tab sau khi hoàn thành Done (giữ grace 1.5s)", BS_AUTOCHECKBOX | WS_TABSTOP, 0, 16, 192, 440, 22, 0, f);
            set_checked(ctx.chk_close, st.auto_close_on_done);

            create_ctrl(hwnd, "STATIC", "Thư mục Assets game tùy chọn (để trống = tự tìm data/shared):", SS_LEFT, 0, 16, 222, 450, 20, 0, fb);
            ctx.ed_assets = create_ctrl(hwnd, "EDIT", &st.assets_dir, ES_AUTOHSCROLL | WS_TABSTOP, WS_EX_CLIENTEDGE, 16, 244, 450, 25, 0, ctx.theme.font_mono);

            ctx.chk_cap = create_ctrl(hwnd, "BUTTON", "Tự động giải Captcha AI (Công Nghệ Mới · antibug.online)", BS_AUTOCHECKBOX | WS_TABSTOP, 0, 16, 280, 440, 22, 0, fb);
            set_checked(ctx.chk_cap, st.captcha_auto_solve);

            create_ctrl(hwnd, "STATIC", "URL API giải Captcha:", SS_LEFT, 0, 16, 308, 450, 20, 0, fb);
            let cap_url = crate::captcha::effective_url(&st.captcha_url);
            ctx.ed_cap_url = create_ctrl(hwnd, "EDIT", &cap_url, ES_AUTOHSCROLL | WS_TABSTOP, WS_EX_CLIENTEDGE, 16, 330, 450, 25, 0, ctx.theme.font_mono);

            create_ctrl(hwnd, "STATIC", "API Key Captcha (lấy miễn phí tại antibug.online):", SS_LEFT, 0, 16, 362, 450, 20, 0, fb);
            ctx.ed_cap_key = create_ctrl(hwnd, "EDIT", &st.captcha_api_key, ES_AUTOHSCROLL | WS_TABSTOP, WS_EX_CLIENTEDGE, 16, 384, 330, 25, 0, ctx.theme.font_mono);
            create_ctrl(hwnd, "BUTTON", "Kiểm Tra Key", BS_PUSHBUTTON | WS_TABSTOP, 0, 354, 383, 112, 27, 5003, f);

            create_ctrl(hwnd, "BUTTON", "Lưu Cài Đặt", BS_DEFPUSHBUTTON | WS_TABSTOP, 0, 266, 422, 110, 29, 5001, fb);
            create_ctrl(hwnd, "BUTTON", "Hủy", BS_PUSHBUTTON | WS_TABSTOP, 0, 384, 422, 82, 29, 5002, f);
            return 0;
        }
        WM_CTLCOLORSTATIC => {
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                let ctx = &*(ptr as *const SetDlgCtx);
                crate::win32_gui::SetBkMode(wp as isize, 1);
                return ctx.theme.br_bg;
            }
        }
        WM_COMMAND => {
            let id = wp & 0xFFFF;
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                let ctx = &*(ptr as *const SetDlgCtx);
                if id == 5003 {
                    let u = get_text(ctx.ed_cap_url);
                    let k = get_text(ctx.ed_cap_key);
                    let res = ctx.mgr.check_captcha_key(&u, &k);
                    let icon = if res.alive { MB_ICONINFO } else { MB_ICONERROR };
                    let title = if res.alive { "API Key Hoạt Động Tốt" } else { "Kiểm Tra API Key" };
                    let detail = if res.detail.is_empty() {
                        res.message
                    } else {
                        format!("{}\n{}", res.message, res.detail)
                    };
                    msg_box(hwnd, title, &detail, MB_OK | icon);
                } else if id == 5001 {
                    if let Ok(mut g) = ctx.mgr.inner.lock() {
                        g.data.settings.max_threads = get_text(ctx.ed_thr).trim().parse::<usize>().unwrap_or(5).clamp(1, 200);
                        g.data.settings.stagger_ms = get_text(ctx.ed_stag).trim().parse::<u64>().unwrap_or(800).clamp(100, 15_000);
                        g.data.settings.default_mode = if cb_get_sel(ctx.cb_mode) == 1 { "visible".into() } else { "hidden".into() };
                        g.data.settings.tab_width = get_text(ctx.ed_w).trim().parse::<i32>().unwrap_or(480).clamp(320, 1920);
                        g.data.settings.tab_height = get_text(ctx.ed_h).trim().parse::<i32>().unwrap_or(320).clamp(240, 1080);
                        g.data.settings.auto_close_on_done = is_checked(ctx.chk_close);
                        g.data.settings.assets_dir = get_text(ctx.ed_assets).trim().to_string();
                        g.data.settings.captcha_auto_solve = is_checked(ctx.chk_cap);
                        g.data.settings.captcha_url = crate::captcha::effective_url(&get_text(ctx.ed_cap_url));
                        g.data.settings.captcha_api_key = get_text(ctx.ed_cap_key).trim().to_string();
                    }
                    let _ = ctx.mgr.save_current();
                    ctx.mgr.retry_pending_captchas();
                    DestroyWindow(hwnd);
                    PostMessageW(0, WM_USER + 99, 0, 0);
                } else if id == 5002 {
                    DestroyWindow(hwnd);
                    PostMessageW(0, WM_USER + 99, 0, 0);
                }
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
