//! Main Native Win32 QLTK Window for `ModX_HTeam_AutoUocNRB.exe` (Zero Browser, Win Server 2012 R2 -> Win 11).

#![cfg(windows)]

use std::sync::{Arc, Mutex};

use crate::gui::dlg_nrb_config::show_nrb_config_dialog;
use crate::gui::main_actions::{handle_main_command, handle_update_available};
use crate::gui::main_render::{handle_lv_customdraw, paint_header_banner, refresh_main_ui};
use crate::gui::GuiTheme;
use crate::manager::AppManager;
use crate::updater::{self, UpdateInfo};
use crate::win32::{
    to_wide_null, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetModuleHandleW, MoveWindow, PostMessageW, PostQuitMessage, RegisterClassExW,
    SetForegroundWindow, ShowWindow, TranslateMessage, MSG, RECT, WNDCLASSEXW,
};
use crate::win32_gui::{
    cb_add, cb_set_sel, create_ctrl, init_common_controls, lv_insert_col, lv_selected_idx,
    msg_box, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CBS_DROPDOWNLIST, ES_AUTOVSCROLL,
    ES_MULTILINE, ES_NUMBER, ES_READONLY, FindWindowW, GetClientRect, GetSystemMetrics,
    GetWindowLongPtrW, IDYES, InvalidateRect, KillTimer, LVM_SETCOLUMNWIDTH,
    LVM_SETEXTENDEDLISTVIEWSTYLE, LVS_EX_CHECKBOXES, LVS_EX_DOUBLEBUFFER, LVS_EX_FULLROWSELECT,
    LVS_EX_GRIDLINES, LVS_REPORT, LVS_SHOWSELALWAYS, LoadCursorW, MB_ICONWARNING, MB_YESNO,
    MINMAXINFO, NMHDR, NM_CUSTOMDRAW, NM_DBLCLK, SendMessageW, SetBkMode, SetTimer,
    SetWindowLongPtrW, SS_LEFT, UpdateWindow, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLORSTATIC,
    WM_DESTROY, WM_GETMINMAXINFO, WM_NOTIFY, WM_PAINT, WM_SIZE, WM_TIMER, WM_USER,
    WS_CLIPCHILDREN, WS_EX_CLIENTEDGE, WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

pub const MAIN_CLASS_NAME: &str = "ModX_NRB_MainClass";

pub const HEADER_H: i32 = 54;
const ROW1_Y: i32 = 62;
const ROW2_Y: i32 = 96;
const LV_TOP: i32 = 132;
const LOG_H: i32 = 112;

pub const ID_BTN_ADD: usize = 101;
pub const ID_BTN_IMPORT: usize = 102;
pub const ID_BTN_EDIT: usize = 103;
pub const ID_BTN_DEL: usize = 104;
pub const ID_BTN_START_HID: usize = 105;
pub const ID_BTN_START_VIS: usize = 106;
pub const ID_BTN_STOP_SEL: usize = 107;
pub const ID_BTN_STOP_ALL: usize = 108;
pub const ID_BTN_CFG: usize = 109;
pub const ID_BTN_PROXY: usize = 110;
pub const ID_BTN_HIST: usize = 111;
pub const ID_BTN_SET: usize = 112;

pub const ID_BTN_BATCH: usize = 201;
pub const ID_BTN_CLEAR_WARN: usize = 202;
pub const ID_BTN_RESET_DAY: usize = 203;
pub const ID_BTN_ARRANGE: usize = 204;
pub const ID_BTN_TRIM_RAM: usize = 205;
pub const ID_CHK_PRIVACY: usize = 206;
pub const ID_BTN_ITEMS: usize = 207;
pub const ID_BTN_CLEAR_LOG: usize = 208;
pub const ID_BTN_UPDATE: usize = 209;
const ID_LV_ACC: usize = 301;

const TIMER_REFRESH: usize = 1;
const TIMER_SMOKE_EXIT: usize = 2;
pub const WM_UPDATE_AVAILABLE: u32 = WM_USER + 42;

pub struct MainWinState {
    pub mgr: Arc<AppManager>,
    pub rt: tokio::runtime::Handle,
    pub theme: GuiTheme,
    pub privacy: bool,
    pub btn_batch: isize,
    pub cb_batch_mode: isize,
    pub ed_threads: isize,
    pub ed_from: isize,
    pub ed_to: isize,
    pub lbl_batch: isize,
    pub btn_update: isize,
    pub chk_privacy: isize,
    pub lv: isize,
    pub lbl_log_hdr: isize,
    pub btn_clear_log: isize,
    pub ed_log: isize,
    pub row_ids: Vec<String>,
    pub row_kinds: Vec<u8>,
    pub header_stats: String,
    pub last_log_hash: usize,
    pub pending_update: Arc<Mutex<Option<UpdateInfo>>>,
}

pub fn bring_existing_window_to_front() {
    unsafe {
        let cls = to_wide_null(MAIN_CLASS_NAME);
        let hwnd = FindWindowW(cls.as_ptr(), std::ptr::null());
        if hwnd != 0 {
            ShowWindow(hwnd, 9);
            SetForegroundWindow(hwnd);
        }
    }
}

pub fn run_native_main_window(
    mgr: Arc<AppManager>,
    rt: tokio::runtime::Handle,
    smoke_gui_ms: Option<u64>,
    open_cfg_for_smoke: bool,
) {
    unsafe {
        init_common_controls();
        let theme = GuiTheme::new();
        let h_inst = GetModuleHandleW(std::ptr::null());
        let cls = to_wide_null(MAIN_CLASS_NAME);
        let title = to_wide_null(&format!(
            "MOD X · H TEAM — Auto Ước Ngọc Rồng Băng v{} (100% Pure Rust · Win2012R2–Win11)",
            updater::APP_VERSION
        ));

        let wc = WNDCLASSEXW {
            cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0x0003,
            lpfn_wnd_proc: Some(main_wnd_proc),
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: h_inst,
            h_icon: 0,
            h_cursor: LoadCursorW(0, 32512usize as *const u16),
            hbr_background: theme.br_bg,
            lpsz_menu_name: std::ptr::null(),
            lpsz_class_name: cls.as_ptr(),
            h_icon_sm: 0,
        };
        RegisterClassExW(&wc);

        let mut st = Box::new(MainWinState {
            mgr, rt, theme, privacy: false,
            btn_batch: 0, cb_batch_mode: 0, ed_threads: 0, ed_from: 0, ed_to: 0,
            lbl_batch: 0, btn_update: 0, chk_privacy: 0, lv: 0, lbl_log_hdr: 0, btn_clear_log: 0, ed_log: 0,
            row_ids: Vec::new(), row_kinds: Vec::new(),
            header_stats: String::new(), last_log_hash: usize::MAX,
            pending_update: Arc::new(Mutex::new(None)),
        });

        let (w, h) = (1360, 760);
        let scr_w = GetSystemMetrics(0).max(1024);
        let scr_h = GetSystemMetrics(1).max(720);
        let w = w.min(scr_w.saturating_sub(24).max(1040));
        let x = ((scr_w - w) / 2).max(10);
        let y = ((scr_h - h) / 2).max(10);

        let raw_ptr = &mut *st as *mut MainWinState as isize;
        let hwnd = CreateWindowExW(
            0, cls.as_ptr(), title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_VISIBLE,
            x, y, w, h, 0, 0, h_inst, raw_ptr as *const std::ffi::c_void,
        );
        if hwnd == 0 { return; }
        ShowWindow(hwnd, 5);
        UpdateWindow(hwnd);

        SetTimer(hwnd, TIMER_REFRESH, 700, std::ptr::null());
        if let Some(ms) = smoke_gui_ms {
            SetTimer(hwnd, TIMER_SMOKE_EXIT, ms.clamp(200, 15_000) as u32, std::ptr::null());
        } else {
            let upd_slot = Arc::clone(&st.pending_update);
            let mgr_upd = Arc::clone(&st.mgr);
            std::thread::spawn(move || {
                if let Ok(Some(info)) = updater::check_for_update() {
                    mgr_upd.push_log(format!(
                        "[UPDATE] Có bản mới {} (đang dùng v{}) — bấm Cập Nhật hoặc đồng ý để tự cập nhật bằng update.exe",
                        info.latest_tag, updater::APP_VERSION
                    ));
                    if let Ok(mut g) = upd_slot.lock() {
                        *g = Some(info);
                    }
                    PostMessageW(hwnd, WM_UPDATE_AVAILABLE, 0, 0);
                }
            });
        }
        if open_cfg_for_smoke {
            show_nrb_config_dialog(hwnd, &st.mgr, &st.theme, Vec::new());
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        drop(st);
    }
}

unsafe extern "system" fn main_wnd_proc(hwnd: isize, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_CREATE => {
            let cs = *(lp as *const isize);
            let st = &mut *(cs as *mut MainWinState);
            SetWindowLongPtrW(hwnd, -21, cs);
            build_main_controls(hwnd, st);
            layout_main_controls(hwnd, st);
            refresh_main_ui(hwnd, st);
            return 0;
        }
        WM_GETMINMAXINFO => {
            let mmi = &mut *(lp as *mut MINMAXINFO);
            mmi.pt_min_track_size = [1040, 620];
            return 0;
        }
        WM_SIZE => {
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                let st = &mut *(ptr as *mut MainWinState);
                layout_main_controls(hwnd, st);
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            return 0;
        }
        WM_PAINT => {
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                paint_header_banner(hwnd, &*(ptr as *const MainWinState));
                return 0;
            }
        }
        WM_CTLCOLORSTATIC | crate::win32_gui::WM_CTLCOLORBTN => {
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                let st = &*(ptr as *const MainWinState);
                SetBkMode(wp as isize, 1);
                return st.theme.br_bg;
            }
        }
        WM_TIMER => {
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                let st = &mut *(ptr as *mut MainWinState);
                if wp == TIMER_REFRESH {
                    refresh_main_ui(hwnd, st);
                } else if wp == TIMER_SMOKE_EXIT {
                    KillTimer(hwnd, TIMER_SMOKE_EXIT);
                    DestroyWindow(hwnd);
                }
            }
            return 0;
        }
        WM_NOTIFY => {
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 && lp != 0 {
                let hdr = &*(lp as *const NMHDR);
                if hdr.id_from == ID_LV_ACC {
                    if hdr.code == NM_CUSTOMDRAW {
                        return handle_lv_customdraw(&*(ptr as *const MainWinState), lp);
                    }
                    if hdr.code == NM_DBLCLK {
                        let st = &mut *(ptr as *mut MainWinState);
                        let sel = lv_selected_idx(st.lv);
                        if sel >= 0 && (sel as usize) < st.row_ids.len() {
                            let id = st.row_ids[sel as usize].clone();
                            show_nrb_config_dialog(hwnd, &st.mgr, &st.theme, vec![id]);
                            refresh_main_ui(hwnd, st);
                        }
                        return 0;
                    }
                }
            }
        }
        WM_COMMAND => {
            let id = wp & 0xFFFF;
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                handle_main_command(hwnd, &mut *(ptr as *mut MainWinState), id);
                return 0;
            }
        }
        WM_UPDATE_AVAILABLE => {
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                handle_update_available(hwnd, &mut *(ptr as *mut MainWinState));
                return 0;
            }
        }
        WM_CLOSE => {
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                let st = &*(ptr as *const MainWinState);
                let active = st.mgr.snapshot_batch().active_count;
                if active > 0 {
                    let ans = msg_box(
                        hwnd,
                        "Thoát MOD X Auto Ước NRB",
                        &format!("Đang có {} tab game chạy. Thoát và dừng toàn bộ?", active),
                        MB_YESNO | MB_ICONWARNING,
                    );
                    if ans != IDYES { return 0; }
                }
            }
            DestroyWindow(hwnd);
            return 0;
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_REFRESH);
            KillTimer(hwnd, TIMER_SMOKE_EXIT);
            PostQuitMessage(0);
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

unsafe fn build_main_controls(hwnd: isize, st: &mut MainWinState) {
    let f = st.theme.font_ui;
    let fb = st.theme.font_bold;

    let mut x = 12;
    let btns: [(&str, i32, usize, bool, i32); 13] = [
        ("+ Thêm Acc", 88, ID_BTN_ADD, true, 0),
        ("+ Nhập Nhiều", 98, ID_BTN_IMPORT, false, 0),
        ("Sửa Acc", 70, ID_BTN_EDIT, false, 0),
        ("Xóa Chọn", 76, ID_BTN_DEL, false, 10),
        ("Chạy Ẩn", 74, ID_BTN_START_HID, true, 0),
        ("Chạy Hiện", 80, ID_BTN_START_VIS, false, 0),
        ("Dừng Chọn", 80, ID_BTN_STOP_SEL, false, 0),
        ("Dừng Hết", 74, ID_BTN_STOP_ALL, false, 10),
        ("Cài Đặt Ước NRB", 128, ID_BTN_CFG, true, 0),
        ("Kho Proxy", 82, ID_BTN_PROXY, false, 0),
        ("Lịch Sử", 68, ID_BTN_HIST, false, 0),
        ("Tìm ID RMS", 84, ID_BTN_ITEMS, false, 0),
        ("Cài Đặt VPS", 88, ID_BTN_SET, false, 0),
    ];
    for (label, w, id, bold, extra_gap) in btns {
        create_ctrl(hwnd, "BUTTON", label, BS_PUSHBUTTON | WS_TABSTOP, 0, x, ROW1_Y, w, 28, id, if bold { fb } else { f });
        x += w + 6 + extra_gap;
    }

    st.btn_batch = create_ctrl(hwnd, "BUTTON", "Bật Cuốn Chiếu", BS_DEFPUSHBUTTON | WS_TABSTOP, 0, 12, ROW2_Y, 114, 27, ID_BTN_BATCH, fb);
    st.cb_batch_mode = create_ctrl(hwnd, "COMBOBOX", "", CBS_DROPDOWNLIST | WS_TABSTOP, 0, 132, ROW2_Y + 1, 122, 100, 0, f);
    cb_add(st.cb_batch_mode, "Ẩn (Rust IOCP)");
    cb_add(st.cb_batch_mode, "Hiện (Win32)");
    cb_set_sel(st.cb_batch_mode, 0);

    let init_thr = st.mgr.inner.lock().map(|g| g.data.settings.max_threads).unwrap_or(5);
    create_ctrl(hwnd, "STATIC", "Luồng:", SS_LEFT, 0, 262, ROW2_Y + 5, 44, 20, 0, fb);
    st.ed_threads = create_ctrl(hwnd, "EDIT", &init_thr.to_string(), ES_NUMBER | WS_TABSTOP, WS_EX_CLIENTEDGE, 308, ROW2_Y + 2, 42, 23, 0, f);
    create_ctrl(hwnd, "STATIC", "Từ #:", SS_LEFT, 0, 356, ROW2_Y + 5, 36, 20, 0, f);
    st.ed_from = create_ctrl(hwnd, "EDIT", "1", ES_NUMBER | WS_TABSTOP, WS_EX_CLIENTEDGE, 394, ROW2_Y + 2, 40, 23, 0, f);
    create_ctrl(hwnd, "STATIC", "Đến #:", SS_LEFT, 0, 440, ROW2_Y + 5, 44, 20, 0, f);
    st.ed_to = create_ctrl(hwnd, "EDIT", "0", ES_NUMBER | WS_TABSTOP, WS_EX_CLIENTEDGE, 486, ROW2_Y + 2, 40, 23, 0, f);

    st.lbl_batch = create_ctrl(hwnd, "STATIC", "Cuốn chiếu: Đang nghỉ", SS_LEFT, 0, 536, ROW2_Y + 5, 210, 20, 0, fb);

    create_ctrl(hwnd, "BUTTON", "Xóa Cờ", BS_PUSHBUTTON | WS_TABSTOP, 0, 752, ROW2_Y, 62, 27, ID_BTN_CLEAR_WARN, f);
    create_ctrl(hwnd, "BUTTON", "Reset Ngày", BS_PUSHBUTTON | WS_TABSTOP, 0, 820, ROW2_Y, 80, 27, ID_BTN_RESET_DAY, f);
    create_ctrl(hwnd, "BUTTON", "Xếp Tab", BS_PUSHBUTTON | WS_TABSTOP, 0, 906, ROW2_Y, 66, 27, ID_BTN_ARRANGE, f);
    create_ctrl(hwnd, "BUTTON", "Dọn RAM", BS_PUSHBUTTON | WS_TABSTOP, 0, 978, ROW2_Y, 70, 27, ID_BTN_TRIM_RAM, f);
    st.btn_update = create_ctrl(hwnd, "BUTTON", "Cập Nhật", BS_PUSHBUTTON | WS_TABSTOP, 0, 1054, ROW2_Y, 86, 27, ID_BTN_UPDATE, fb);
    st.chk_privacy = create_ctrl(hwnd, "BUTTON", "Ẩn Tên", BS_AUTOCHECKBOX | WS_TABSTOP, 0, 1146, ROW2_Y + 3, 74, 22, ID_CHK_PRIVACY, f);

    st.lv = create_ctrl(
        hwnd, "SysListView32", "",
        LVS_REPORT | LVS_SHOWSELALWAYS | WS_TABSTOP,
        WS_EX_CLIENTEDGE, 12, LV_TOP, 1240, 460, ID_LV_ACC, f,
    );
    SendMessageW(
        st.lv, LVM_SETEXTENDEDLISTVIEWSTYLE, 0,
        (LVS_EX_FULLROWSELECT | LVS_EX_GRIDLINES | LVS_EX_CHECKBOXES | LVS_EX_DOUBLEBUFFER) as isize,
    );
    let cols = [
        ("#", 40), ("Tài Khoản", 124), ("Server", 78), ("Nhân Vật · SM", 118),
        ("Map · Khu", 104), ("Điều Ước & Điều Kiện", 168), ("Nội Tại Nhận Được", 195),
        ("Túi [1958] · Ô", 112), ("Ngày / Tổng", 96), ("Proxy", 104), ("Trạng Thái Live", 180),
    ];
    for (i, (title, w)) in cols.iter().enumerate() {
        lv_insert_col(st.lv, i as i32, title, *w);
    }

    st.lbl_log_hdr = create_ctrl(hwnd, "STATIC", "Nhật Ký Hệ Thống (double-click 1 dòng phía trên để mở Cài Đặt Ước NRB nhanh cho nick đó):", SS_LEFT, 0, 12, 600, 700, 20, 0, fb);
    st.btn_clear_log = create_ctrl(hwnd, "BUTTON", "Xóa Log", BS_PUSHBUTTON | WS_TABSTOP, 0, 1170, 597, 80, 24, ID_BTN_CLEAR_LOG, f);
    st.ed_log = create_ctrl(
        hwnd, "EDIT", "",
        ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY | WS_VSCROLL,
        WS_EX_CLIENTEDGE, 12, 622, 1240, LOG_H, 0, st.theme.font_mono,
    );
}

unsafe fn layout_main_controls(hwnd: isize, st: &MainWinState) {
    let mut rc = RECT::default();
    GetClientRect(hwnd, &mut rc);
    let cw = (rc.right - rc.left).max(900);
    let ch = (rc.bottom - rc.top).max(520);

    let log_y = ch - LOG_H - 10;
    let log_hdr_y = log_y - 24;
    let lv_h = (log_hdr_y - LV_TOP - 6).max(160);

    MoveWindow(st.lv, 12, LV_TOP, cw - 24, lv_h, 1);
    MoveWindow(st.lbl_log_hdr, 12, log_hdr_y + 2, (cw - 120).max(200), 20, 1);
    MoveWindow(st.btn_clear_log, cw - 92, log_hdr_y - 1, 80, 23, 1);
    MoveWindow(st.ed_log, 12, log_y, cw - 24, LOG_H, 1);

    let fixed_cols = 40 + 124 + 78 + 118 + 104 + 168 + 195 + 112 + 96 + 104 + 26;
    let last_w = (cw - 24 - fixed_cols).max(165);
    SendMessageW(st.lv, LVM_SETCOLUMNWIDTH, 10, last_w as isize);
}
