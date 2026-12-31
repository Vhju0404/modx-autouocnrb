//! Native Win32 modal dialogs for Adding/Editing 1 Account and Bulk Importing Accounts.

#![cfg(windows)]

use std::sync::Arc;

use nro_state::SERVERS;

use crate::gui::{run_modal_window, GuiTheme};
use crate::manager::AppManager;
use crate::model::{current_date_ymd, mask_proxy, AccountEntry, RuntimeSlot};
use crate::proxy::normalize_proxy_spec;
use crate::win32::{DefWindowProcW, DestroyWindow, PostMessageW};
use crate::win32_gui::{
    cb_add, cb_get_sel, cb_set_sel, create_ctrl, get_text, msg_box, set_text, BS_DEFPUSHBUTTON,
    BS_PUSHBUTTON, CBS_DROPDOWNLIST, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_NUMBER,
    ES_PASSWORD, ES_WANTRETURN, GetWindowLongPtrW, MB_ICONERROR, MB_ICONINFO, MB_OK,
    SetWindowLongPtrW, SS_LEFT, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLORSTATIC, WM_USER,
    WS_EX_CLIENTEDGE, WS_TABSTOP, WS_VSCROLL,
};

const ID_OK: usize = 1001;
const ID_CANCEL: usize = 1002;

struct AddEditCtx<'a> {
    mgr: &'a Arc<AppManager>,
    theme: &'a GuiTheme,
    edit_id: Option<String>,
    orig_masked_proxy: String,
    orig_has_proxy: bool,
    ed_user: isize,
    ed_pass: isize,
    cb_sv: isize,
    cb_mode: isize,
    ed_proxy: isize,
    ed_fps: isize,
    ed_speed: isize,
    ed_note: isize,
}

pub unsafe fn show_add_edit_account_dialog(
    parent: isize,
    mgr: &Arc<AppManager>,
    theme: &GuiTheme,
    edit_id: Option<&str>,
) {
    let existing = edit_id.and_then(|id| {
        mgr.inner.lock().ok().and_then(|g| g.data.accounts.iter().find(|a| a.id == id).cloned())
    });
    let orig_masked = existing.as_ref().map(|a| mask_proxy(&a.proxy_spec)).unwrap_or_default();
    let orig_has = existing.as_ref().map(|a| !a.proxy_spec.trim().is_empty()).unwrap_or(false);

    let mut ctx = AddEditCtx {
        mgr,
        theme,
        edit_id: existing.as_ref().map(|a| a.id.clone()),
        orig_masked_proxy: orig_masked,
        orig_has_proxy: orig_has,
        ed_user: 0, ed_pass: 0, cb_sv: 0, cb_mode: 0,
        ed_proxy: 0, ed_fps: 0, ed_speed: 0, ed_note: 0,
    };
    let title = if let Some(ref a) = existing {
        format!("Sửa Tài Khoản — {}", a.username)
    } else {
        "Thêm 1 Tài Khoản Mới".to_string()
    };
    run_modal_window(
        parent,
        "ModX_NRB_DlgAcc",
        &title,
        480,
        405,
        add_edit_proc,
        &mut ctx as *mut AddEditCtx as isize,
        theme.br_bg,
    );
}

unsafe extern "system" fn add_edit_proc(hwnd: isize, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_CREATE => {
            let cs = *(lp as *const isize);
            let ctx = &mut *(cs as *mut AddEditCtx);
            SetWindowLongPtrW(hwnd, -21, cs);
            let f = ctx.theme.font_ui;
            let fb = ctx.theme.font_bold;

            let existing = ctx.edit_id.as_ref().and_then(|id| {
                ctx.mgr.inner.lock().ok().and_then(|g| g.data.accounts.iter().find(|a| a.id == *id).cloned())
            });

            create_ctrl(hwnd, "STATIC", "Tài khoản (Email / SĐT):", SS_LEFT, 0, 16, 16, 170, 20, 0, fb);
            ctx.ed_user = create_ctrl(hwnd, "EDIT", "", ES_AUTOHSCROLL | WS_TABSTOP, WS_EX_CLIENTEDGE, 16, 38, 210, 25, 0, f);

            let pass_lbl = if existing.is_some() { "Mật khẩu (trống = giữ cũ):" } else { "Mật khẩu:" };
            create_ctrl(hwnd, "STATIC", pass_lbl, SS_LEFT, 0, 240, 16, 210, 20, 0, fb);
            ctx.ed_pass = create_ctrl(hwnd, "EDIT", "", ES_AUTOHSCROLL | ES_PASSWORD | WS_TABSTOP, WS_EX_CLIENTEDGE, 240, 38, 212, 25, 0, f);

            create_ctrl(hwnd, "STATIC", "Server:", SS_LEFT, 0, 16, 74, 150, 20, 0, fb);
            ctx.cb_sv = create_ctrl(hwnd, "COMBOBOX", "", CBS_DROPDOWNLIST | WS_VSCROLL | WS_TABSTOP, 0, 16, 96, 210, 260, 0, f);
            for sv in SERVERS.iter() {
                cb_add(ctx.cb_sv, sv.name);
            }

            create_ctrl(hwnd, "STATIC", "Chế độ mở:", SS_LEFT, 0, 240, 74, 180, 20, 0, fb);
            ctx.cb_mode = create_ctrl(hwnd, "COMBOBOX", "", CBS_DROPDOWNLIST | WS_TABSTOP, 0, 240, 96, 212, 120, 0, f);
            cb_add(ctx.cb_mode, "Chạy Ẩn (Rust IOCP)");
            cb_add(ctx.cb_mode, "Chạy Hiện (Win32)");

            create_ctrl(hwnd, "STATIC", "Proxy riêng (trống = IP gốc · ip:port:user:pass · socks5://...):", SS_LEFT, 0, 16, 134, 436, 20, 0, fb);
            ctx.ed_proxy = create_ctrl(hwnd, "EDIT", "", ES_AUTOHSCROLL | WS_TABSTOP, WS_EX_CLIENTEDGE, 16, 156, 436, 25, 0, ctx.theme.font_mono);

            create_ctrl(hwnd, "STATIC", "FPS Tab (10–60):", SS_LEFT, 0, 16, 194, 140, 20, 0, fb);
            ctx.ed_fps = create_ctrl(hwnd, "EDIT", "15", ES_NUMBER | WS_TABSTOP, WS_EX_CLIENTEDGE, 16, 216, 120, 25, 0, f);

            create_ctrl(hwnd, "STATIC", "Tốc độ (1.0–4.0):", SS_LEFT, 0, 156, 194, 140, 20, 0, fb);
            ctx.ed_speed = create_ctrl(hwnd, "EDIT", "1.0", ES_AUTOHSCROLL | WS_TABSTOP, WS_EX_CLIENTEDGE, 156, 216, 120, 25, 0, f);

            create_ctrl(hwnd, "STATIC", "Ghi chú:", SS_LEFT, 0, 16, 254, 140, 20, 0, fb);
            ctx.ed_note = create_ctrl(hwnd, "EDIT", "", ES_AUTOHSCROLL | WS_TABSTOP, WS_EX_CLIENTEDGE, 16, 276, 436, 25, 0, f);

            create_ctrl(hwnd, "BUTTON", "Lưu Tài Khoản", BS_DEFPUSHBUTTON | WS_TABSTOP, 0, 252, 322, 112, 30, ID_OK, fb);
            create_ctrl(hwnd, "BUTTON", "Hủy", BS_PUSHBUTTON | WS_TABSTOP, 0, 372, 322, 80, 30, ID_CANCEL, f);

            if let Some(a) = existing {
                set_text(ctx.ed_user, &a.username);
                cb_set_sel(ctx.cb_sv, a.server_index);
                cb_set_sel(ctx.cb_mode, if a.launch_mode == "visible" { 1 } else { 0 });
                set_text(ctx.ed_proxy, &ctx.orig_masked_proxy);
                set_text(ctx.ed_fps, &a.target_fps.to_string());
                set_text(ctx.ed_speed, &format!("{:.1}", a.game_speed));
                set_text(ctx.ed_note, &a.note);
            } else {
                cb_set_sel(ctx.cb_sv, 0);
                cb_set_sel(ctx.cb_mode, 0);
            }
            return 0;
        }
        WM_CTLCOLORSTATIC => {
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                let ctx = &*(ptr as *const AddEditCtx);
                crate::win32_gui::SetBkMode(wp as isize, 1);
                return ctx.theme.br_bg;
            }
        }
        WM_COMMAND => {
            let id = wp & 0xFFFF;
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                let ctx = &mut *(ptr as *mut AddEditCtx);
                if id == ID_OK {
                    if save_single_account(hwnd, ctx) {
                        DestroyWindow(hwnd);
                        PostMessageW(0, WM_USER + 99, 0, 0);
                    }
                    return 0;
                } else if id == ID_CANCEL {
                    DestroyWindow(hwnd);
                    PostMessageW(0, WM_USER + 99, 0, 0);
                    return 0;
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

unsafe fn save_single_account(hwnd: isize, ctx: &AddEditCtx) -> bool {
    let user = get_text(ctx.ed_user).trim().to_string();
    let pass = get_text(ctx.ed_pass).trim().to_string();
    let sv = cb_get_sel(ctx.cb_sv).clamp(0, (SERVERS.len() - 1) as i32);
    let mode = if cb_get_sel(ctx.cb_mode) == 1 { "visible" } else { "hidden" };
    let proxy_raw = get_text(ctx.ed_proxy).trim().to_string();
    let fps = get_text(ctx.ed_fps).trim().parse::<i32>().unwrap_or(15).clamp(10, 60);
    let speed = get_text(ctx.ed_speed).trim().parse::<f64>().unwrap_or(1.0).clamp(1.0, 4.0);
    let note = get_text(ctx.ed_note).trim().to_string();

    if user.is_empty() {
        msg_box(hwnd, "Thiếu thông tin", "Tài khoản không được để trống.", MB_OK | MB_ICONERROR);
        return false;
    }

    if let Some(ref edit_id) = ctx.edit_id {
        let keep_proxy = ctx.orig_has_proxy && proxy_raw == ctx.orig_masked_proxy;
        let proxy_opt = if keep_proxy {
            None
        } else {
            match normalize_proxy_spec(&proxy_raw) {
                Ok(p) => Some(p),
                Err(e) => {
                    msg_box(hwnd, "Lỗi Proxy", &e, MB_OK | MB_ICONERROR);
                    return false;
                }
            }
        };
        if let Ok(mut g) = ctx.mgr.inner.lock() {
            if let Some(acc) = g.data.accounts.iter_mut().find(|a| a.id == *edit_id) {
                acc.username = user;
                if !pass.is_empty() {
                    acc.password_enc = ctx.mgr.store.vault.encrypt(&pass);
                }
                acc.server_index = sv;
                acc.launch_mode = mode.into();
                if let Some(p) = proxy_opt {
                    acc.proxy_spec = p;
                }
                acc.target_fps = fps;
                acc.game_speed = speed;
                acc.note = note;
            }
        }
        let _ = ctx.mgr.save_current();
        return true;
    }

    if pass.is_empty() {
        msg_box(hwnd, "Thiếu thông tin", "Cần nhập mật khẩu cho tài khoản mới.", MB_OK | MB_ICONERROR);
        return false;
    }
    let proxy_norm = match normalize_proxy_spec(&proxy_raw) {
        Ok(p) => p,
        Err(e) => {
            msg_box(hwnd, "Lỗi Proxy", &e, MB_OK | MB_ICONERROR);
            return false;
        }
    };
    let today = current_date_ymd();
    if let Ok(mut g) = ctx.mgr.inner.lock() {
        if g.data.accounts.iter().any(|a| a.username == user && a.server_index == sv) {
            msg_box(hwnd, "Trùng tài khoản", "Tài khoản đã tồn tại ở Server này.", MB_OK | MB_ICONERROR);
            return false;
        }
        g.seq_counter = g.seq_counter.saturating_add(1);
        let id = format!("acc_{}", g.seq_counter);
        let mut nrb = g.data.default_nrb.clone();
        nrb.daily_date = today;
        let entry = AccountEntry {
            id: id.clone(),
            username: user.clone(),
            password_enc: ctx.mgr.store.vault.encrypt(&pass),
            server_index: sv,
            note,
            proxy_spec: proxy_norm,
            target_fps: fps,
            game_speed: speed,
            launch_mode: mode.into(),
            nrb,
            ..Default::default()
        };
        g.runtime.insert(id, RuntimeSlot::idle());
        g.data.accounts.push(entry);
    }
    let _ = ctx.mgr.save_current();
    ctx.mgr.push_log(format!("[QLTK] Đã thêm tài khoản {}", user));
    true
}

struct BulkCtx<'a> {
    mgr: &'a Arc<AppManager>,
    theme: &'a GuiTheme,
    cb_sv: isize,
    cb_mode: isize,
    ed_text: isize,
}

pub unsafe fn show_bulk_import_dialog(parent: isize, mgr: &Arc<AppManager>, theme: &GuiTheme) {
    let mut ctx = BulkCtx { mgr, theme, cb_sv: 0, cb_mode: 0, ed_text: 0 };
    run_modal_window(
        parent,
        "ModX_NRB_DlgImport",
        "Nhập Hàng Loạt Tài Khoản",
        560,
        430,
        bulk_proc,
        &mut ctx as *mut BulkCtx as isize,
        theme.br_bg,
    );
}

unsafe extern "system" fn bulk_proc(hwnd: isize, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_CREATE => {
            let cs = *(lp as *const isize);
            let ctx = &mut *(cs as *mut BulkCtx);
            SetWindowLongPtrW(hwnd, -21, cs);
            let f = ctx.theme.font_ui;
            let fb = ctx.theme.font_bold;

            create_ctrl(
                hwnd, "STATIC",
                "Mỗi dòng 1 acc: taikhoan|matkhau  hoặc  taikhoan|matkhau|serverIndex|proxy",
                SS_LEFT, 0, 16, 14, 520, 20, 0, fb,
            );
            create_ctrl(hwnd, "STATIC", "Server mặc định:", SS_LEFT, 0, 16, 42, 110, 20, 0, f);
            ctx.cb_sv = create_ctrl(hwnd, "COMBOBOX", "", CBS_DROPDOWNLIST | WS_VSCROLL | WS_TABSTOP, 0, 130, 39, 175, 250, 0, f);
            for sv in SERVERS.iter() { cb_add(ctx.cb_sv, sv.name); }
            cb_set_sel(ctx.cb_sv, 0);

            create_ctrl(hwnd, "STATIC", "Chế độ:", SS_LEFT, 0, 320, 42, 55, 20, 0, f);
            ctx.cb_mode = create_ctrl(hwnd, "COMBOBOX", "", CBS_DROPDOWNLIST | WS_TABSTOP, 0, 378, 39, 158, 120, 0, f);
            cb_add(ctx.cb_mode, "Ẩn (Rust IOCP)");
            cb_add(ctx.cb_mode, "Hiện (Win32)");
            cb_set_sel(ctx.cb_mode, 0);

            ctx.ed_text = create_ctrl(
                hwnd, "EDIT", "",
                ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL | ES_WANTRETURN | WS_VSCROLL | WS_TABSTOP,
                WS_EX_CLIENTEDGE,
                16, 74, 520, 260, 0, ctx.theme.font_mono,
            );

            create_ctrl(hwnd, "BUTTON", "Nhập Danh Sách", BS_DEFPUSHBUTTON | WS_TABSTOP, 0, 326, 348, 122, 30, ID_OK, fb);
            create_ctrl(hwnd, "BUTTON", "Đóng", BS_PUSHBUTTON | WS_TABSTOP, 0, 456, 348, 80, 30, ID_CANCEL, f);
            return 0;
        }
        WM_CTLCOLORSTATIC => {
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                let ctx = &*(ptr as *const BulkCtx);
                crate::win32_gui::SetBkMode(wp as isize, 1);
                return ctx.theme.br_bg;
            }
        }
        WM_COMMAND => {
            let id = wp & 0xFFFF;
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                let ctx = &mut *(ptr as *mut BulkCtx);
                if id == ID_OK {
                    let raw = get_text(ctx.ed_text);
                    let def_sv = cb_get_sel(ctx.cb_sv).clamp(0, (SERVERS.len() - 1) as i32);
                    let def_mode = if cb_get_sel(ctx.cb_mode) == 1 { "visible" } else { "hidden" };
                    let added = bulk_import_lines(ctx.mgr, &raw, def_sv, def_mode);
                    msg_box(hwnd, "Nhập Tài Khoản", &format!("Đã thêm {} tài khoản mới.", added), MB_OK | MB_ICONINFO);
                    DestroyWindow(hwnd);
                    PostMessageW(0, WM_USER + 99, 0, 0);
                    return 0;
                } else if id == ID_CANCEL {
                    DestroyWindow(hwnd);
                    PostMessageW(0, WM_USER + 99, 0, 0);
                    return 0;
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

fn bulk_import_lines(mgr: &Arc<AppManager>, raw: &str, def_sv: i32, def_mode: &str) -> usize {
    let mut added = 0usize;
    let today = current_date_ymd();
    if let Ok(mut g) = mgr.inner.lock() {
        let def_nrb = g.data.default_nrb.clone();
        for line in raw.lines() {
            let t = line.trim();
            if t.is_empty() { continue; }
            let parts: Vec<&str> = t.split('|').collect();
            if parts.len() < 2 { continue; }
            let user = parts[0].trim();
            let pass = parts[1].trim();
            if user.is_empty() || pass.is_empty() { continue; }
            let sv = parts
                .get(2)
                .and_then(|s| s.trim().parse::<i32>().ok())
                .unwrap_or(def_sv)
                .clamp(0, (SERVERS.len() - 1) as i32);
            let px_raw = parts.get(3).map(|s| s.trim()).unwrap_or("");
            let proxy_spec = normalize_proxy_spec(px_raw).unwrap_or_default();
            if g.data.accounts.iter().any(|a| a.username == user && a.server_index == sv) {
                continue;
            }
            g.seq_counter = g.seq_counter.saturating_add(1);
            let id = format!("acc_{}_{}", g.seq_counter, added + 1);
            let mut nrb = def_nrb.clone();
            nrb.daily_date = today.clone();
            let entry = AccountEntry {
                id: id.clone(),
                username: user.to_string(),
                password_enc: mgr.store.vault.encrypt(pass),
                server_index: sv,
                proxy_spec,
                launch_mode: def_mode.to_string(),
                nrb,
                ..Default::default()
            };
            g.runtime.insert(id, RuntimeSlot::idle());
            g.data.accounts.push(entry);
            added += 1;
        }
    }
    let _ = mgr.save_current();
    mgr.push_log(format!("[QLTK] Đã nhập {} tài khoản mới", added));
    added
}
