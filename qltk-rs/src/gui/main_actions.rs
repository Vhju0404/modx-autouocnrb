//! Toolbar & selection command handlers extracted from `main_win.rs`.

#![cfg(windows)]

use std::sync::Arc;

use crate::gui::dlg_accounts::{show_add_edit_account_dialog, show_bulk_import_dialog};
use crate::gui::dlg_nrb_config::show_nrb_config_dialog;
use crate::gui::dlg_proxy::show_proxy_dialog;
use crate::gui::dlg_tools::{show_history_dialog, show_item_picker_dialog, show_settings_dialog};
use crate::gui::main_render::refresh_main_ui;
use crate::gui::main_win::{
    MainWinState, ID_BTN_ADD, ID_BTN_ARRANGE, ID_BTN_BATCH, ID_BTN_CFG,
    ID_BTN_CLEAR_LOG, ID_BTN_CLEAR_WARN, ID_BTN_DEL, ID_BTN_EDIT, ID_BTN_HIST, ID_BTN_IMPORT,
    ID_BTN_ITEMS, ID_BTN_PROXY, ID_BTN_RESET_DAY, ID_BTN_SET, ID_BTN_START_HID, ID_BTN_START_VIS,
    ID_BTN_STOP_ALL, ID_BTN_STOP_SEL, ID_BTN_TRIM_RAM, ID_CHK_PRIVACY,
};
use crate::win32_gui::{
    cb_get_sel, get_text, is_checked, lv_get_checked, lv_selected_idx, msg_box, IDYES, MB_ICONINFO,
    MB_ICONWARNING, MB_OK, MB_YESNO,
};

pub unsafe fn checked_or_selected_ids(st: &MainWinState) -> Vec<String> {
    let mut out = Vec::new();
    for (i, id) in st.row_ids.iter().enumerate() {
        if lv_get_checked(st.lv, i as i32) {
            out.push(id.clone());
        }
    }
    if out.is_empty() {
        let sel = lv_selected_idx(st.lv);
        if sel >= 0 && (sel as usize) < st.row_ids.len() {
            out.push(st.row_ids[sel as usize].clone());
        }
    }
    out
}

pub unsafe fn handle_main_command(hwnd: isize, st: &mut MainWinState, id: usize) {
    match id {
        ID_BTN_ADD => {
            show_add_edit_account_dialog(hwnd, &st.mgr, &st.theme, None);
            refresh_main_ui(hwnd, st);
        }
        ID_BTN_IMPORT => {
            show_bulk_import_dialog(hwnd, &st.mgr, &st.theme);
            refresh_main_ui(hwnd, st);
        }
        ID_BTN_EDIT => {
            let ids = checked_or_selected_ids(st);
            if let Some(first) = ids.first() {
                show_add_edit_account_dialog(hwnd, &st.mgr, &st.theme, Some(first));
                refresh_main_ui(hwnd, st);
            } else {
                msg_box(hwnd, "Sửa Tài Khoản", "Hãy chọn 1 tài khoản trong bảng trước.", MB_OK | MB_ICONINFO);
            }
        }
        ID_BTN_DEL => {
            let ids = checked_or_selected_ids(st);
            if ids.is_empty() { return; }
            let ans = msg_box(hwnd, "Xóa Tài Khoản", &format!("Xóa {} tài khoản đã chọn?", ids.len()), MB_YESNO | MB_ICONWARNING);
            if ans == IDYES {
                for aid in &ids { st.mgr.stop_account(aid); }
                if let Ok(mut g) = st.mgr.inner.lock() {
                    g.data.accounts.retain(|a| !ids.contains(&a.id));
                    for aid in &ids { g.runtime.remove(aid); }
                }
                let _ = st.mgr.save_current();
                refresh_main_ui(hwnd, st);
            }
        }
        ID_BTN_START_HID | ID_BTN_START_VIS => {
            let ids = checked_or_selected_ids(st);
            if ids.is_empty() {
                msg_box(hwnd, "Chạy Tài Khoản", "Hãy tick hoặc chọn ít nhất 1 tài khoản.", MB_OK | MB_ICONINFO);
                return;
            }
            let mode = if id == ID_BTN_START_VIS { "visible" } else { "hidden" };
            let mgr = Arc::clone(&st.mgr);
            st.rt.spawn_blocking(move || {
                for aid in ids {
                    let _ = mgr.start_account(&aid, Some(mode));
                }
            });
            refresh_main_ui(hwnd, st);
        }
        ID_BTN_STOP_SEL => {
            for aid in checked_or_selected_ids(st) { st.mgr.stop_account(&aid); }
            refresh_main_ui(hwnd, st);
        }
        ID_BTN_STOP_ALL => {
            st.mgr.stop_all();
            refresh_main_ui(hwnd, st);
        }
        ID_BTN_CFG => {
            let ids = checked_or_selected_ids(st);
            show_nrb_config_dialog(hwnd, &st.mgr, &st.theme, ids);
            refresh_main_ui(hwnd, st);
        }
        ID_BTN_PROXY => {
            show_proxy_dialog(hwnd, &st.mgr, &st.theme, &st.rt);
            refresh_main_ui(hwnd, st);
        }
        ID_BTN_HIST => {
            show_history_dialog(hwnd, &st.mgr, &st.theme);
            refresh_main_ui(hwnd, st);
        }
        ID_BTN_ITEMS => {
            let _ = show_item_picker_dialog(hwnd, &st.mgr, &st.theme, None);
        }
        ID_BTN_SET => {
            show_settings_dialog(hwnd, &st.mgr, &st.theme);
            refresh_main_ui(hwnd, st);
        }
        ID_BTN_BATCH => {
            if st.mgr.snapshot_batch().running {
                st.mgr.stop_batch();
            } else {
                let mode = if cb_get_sel(st.cb_batch_mode) == 1 { "visible" } else { "hidden" };
                let thr = get_text(st.ed_threads).trim().parse::<usize>().unwrap_or(5);
                let from = get_text(st.ed_from).trim().parse::<usize>().unwrap_or(1);
                let to = get_text(st.ed_to).trim().parse::<usize>().unwrap_or(0);
                st.mgr.start_batch(mode, thr, from, to);
            }
            refresh_main_ui(hwnd, st);
        }
        ID_BTN_CLEAR_WARN => {
            st.mgr.clear_warnings(&checked_or_selected_ids(st));
            refresh_main_ui(hwnd, st);
        }
        ID_BTN_RESET_DAY => {
            st.mgr.reset_daily(&checked_or_selected_ids(st));
            refresh_main_ui(hwnd, st);
        }
        ID_BTN_ARRANGE => {
            let n = st.mgr.arrange_windows();
            msg_box(hwnd, "Xếp Cửa Sổ", &format!("Đã xếp gọn {} cửa sổ game Hiện.", n), MB_OK | MB_ICONINFO);
        }
        ID_BTN_TRIM_RAM => {
            let (before, after) = st.mgr.trim_ram();
            refresh_main_ui(hwnd, st);
            msg_box(hwnd, "Dọn RAM", &format!("Working Set RAM: {} MB -> {} MB", before, after), MB_OK | MB_ICONINFO);
        }
        ID_CHK_PRIVACY => {
            st.privacy = is_checked(st.chk_privacy);
            refresh_main_ui(hwnd, st);
        }
        ID_BTN_CLEAR_LOG => {
            st.mgr.clear_logs();
            st.last_log_hash = usize::MAX;
            refresh_main_ui(hwnd, st);
        }
        _ => {}
    }
}
