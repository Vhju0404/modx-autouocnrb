//! Native Win32 GUI module for `ModX_HTeam_AutoUocNRB.exe` (100% Pure Rust, Win Server 2012 R2 -> Win 11).

pub mod dlg_accounts;
pub mod dlg_nrb_config;
pub mod dlg_nrb_save;
pub mod dlg_proxy;
pub mod dlg_tools;
pub mod main_actions;
pub mod main_render;
pub mod main_win;

use nrb_plugin::{NrbConfig, INTRINSIC_CATALOG, PET_SKILL_3_CHOICES, PET_SKILL_4_CHOICES};

use crate::model::now_unix_ms;
#[cfg(windows)]
use crate::win32::{
    to_wide_null, CreateWindowExW, DispatchMessageW, GetMessageW, GetModuleHandleW,
    RegisterClassExW, SetForegroundWindow, ShowWindow, TranslateMessage, MSG, WNDCLASSEXW,
};
#[cfg(windows)]
use crate::win32_gui::{
    make_font, rgb, CreateSolidBrush, DeleteObject, EnableWindow, GetSystemMetrics, LoadCursorW,
    SetWindowLongPtrW, WS_CAPTION, WS_EX_DLGMODALFRAME, WS_POPUP, WS_SYSMENU, WS_VISIBLE,
};

pub struct GuiTheme {
    pub font_ui: isize,
    pub font_bold: isize,
    pub font_title: isize,
    pub font_sub: isize,
    pub font_mono: isize,
    pub br_bg: isize,
    pub br_header: isize,
    pub br_card: isize,
    pub br_line: isize,
}

impl GuiTheme {
    #[cfg(windows)]
    pub unsafe fn new() -> Self {
        Self {
            font_ui: make_font("Segoe UI", 14, false),
            font_bold: make_font("Segoe UI", 14, true),
            font_title: make_font("Segoe UI", 18, true),
            font_sub: make_font("Segoe UI", 12, false),
            font_mono: make_font("Consolas", 13, false),
            br_bg: CreateSolidBrush(rgb(244, 246, 249)),
            br_header: CreateSolidBrush(rgb(15, 23, 42)),
            br_card: CreateSolidBrush(rgb(255, 255, 255)),
            br_line: CreateSolidBrush(rgb(203, 213, 225)),
        }
    }

    #[cfg(not(windows))]
    pub unsafe fn new() -> Self {
        Self {
            font_ui: 0, font_bold: 0, font_title: 0, font_sub: 0, font_mono: 0,
            br_bg: 0, br_header: 0, br_card: 0, br_line: 0,
        }
    }
}

impl Drop for GuiTheme {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            for obj in [
                self.font_ui, self.font_bold, self.font_title, self.font_sub, self.font_mono,
                self.br_bg, self.br_header, self.br_card, self.br_line,
            ] {
                if obj != 0 {
                    DeleteObject(obj);
                }
            }
        }
    }
}

/// Runs a modal Win32 dialog window centered on screen until closed.
#[cfg(windows)]
pub unsafe fn run_modal_window(
    parent: isize,
    cls_name: &str,
    title: &str,
    w: i32,
    h: i32,
    wnd_proc: unsafe extern "system" fn(isize, u32, usize, isize) -> isize,
    user_ptr: isize,
    bg_brush: isize,
) {
    let h_inst = GetModuleHandleW(std::ptr::null());
    let cls_w = to_wide_null(cls_name);
    let title_w = to_wide_null(title);
    let wc = WNDCLASSEXW {
        cb_size: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: 0x0003,
        lpfn_wnd_proc: Some(wnd_proc),
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance: h_inst,
        h_icon: 0,
        h_cursor: LoadCursorW(0, 32512usize as *const u16),
        hbr_background: bg_brush,
        lpsz_menu_name: std::ptr::null(),
        lpsz_class_name: cls_w.as_ptr(),
        h_icon_sm: 0,
    };
    RegisterClassExW(&wc);

    let scr_w = GetSystemMetrics(0).max(800);
    let scr_h = GetSystemMetrics(1).max(600);
    let x = ((scr_w - w) / 2).max(16);
    let y = ((scr_h - h) / 2).max(16);

    if parent != 0 {
        EnableWindow(parent, 0);
    }

    let hwnd = CreateWindowExW(
        WS_EX_DLGMODALFRAME,
        cls_w.as_ptr(),
        title_w.as_ptr(),
        WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
        x, y, w, h,
        parent,
        0,
        h_inst,
        user_ptr as *const std::ffi::c_void,
    );

    if hwnd != 0 {
        SetWindowLongPtrW(hwnd, -21, user_ptr); // GWLP_USERDATA
        ShowWindow(hwnd, 5);
        SetForegroundWindow(hwnd);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            if msg.message == crate::win32_gui::WM_USER + 99 {
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    if parent != 0 {
        EnableWindow(parent, 1);
        SetForegroundWindow(parent);
    }
}

pub fn format_power(p: i64) -> String {
    if p >= 1_000_000_000 {
        format!("{:.2} Tỉ", (p as f64) / 1e9)
    } else if p >= 1_000_000 {
        format!("{:.1} Tr", (p as f64) / 1e6)
    } else if p >= 1_000 {
        format!("{} K", p / 1_000)
    } else {
        p.to_string()
    }
}

pub fn format_cooldown(next_at_ms: i64) -> String {
    let rem_s = (next_at_ms - now_unix_ms() + 999) / 1000;
    if rem_s <= 0 {
        return String::new();
    }
    format!("{}:{:02}", rem_s / 60, rem_s % 60)
}

pub fn mask_user(u: &str, privacy: bool) -> String {
    if !privacy || u.chars().count() <= 3 {
        return u.to_string();
    }
    let chs: Vec<char> = u.chars().collect();
    format!("{}{}***{}{}", chs[0], chs[1], chs[chs.len() - 2], chs[chs.len() - 1])
}

pub fn format_wish_short(nrb: &NrbConfig) -> String {
    match nrb.wish_mode {
        1 => {
            let mut parts = Vec::new();
            if nrb.pet_keep_s3_on {
                let lbl = PET_SKILL_3_CHOICES.iter().find(|c| c.tpl_id == nrb.pet_keep_s3_tpl).map(|c| c.label).unwrap_or("S3");
                parts.push(format!("S3:{}", lbl));
            }
            if nrb.pet_keep_s4_on {
                let lbl = PET_SKILL_4_CHOICES.iter().find(|c| c.tpl_id == nrb.pet_keep_s4_tpl).map(|c| c.label).unwrap_or("S4");
                parts.push(format!("S4:{}", lbl));
            }
            if parts.is_empty() { "Ước 1: Chiêu 3&4 Đệ".into() } else { format!("Ước 1: {}", parts.join(" + ")) }
        }
        2 => {
            let short = INTRINSIC_CATALOG
                .iter()
                .find(|c| c.key == nrb.intrinsic_target)
                .map(|c| c.label.split('+').next().unwrap_or(c.label).trim())
                .unwrap_or("Nội tại");
            format!("Ước 2: {} >= {}%", short, nrb.intrinsic_min_pct)
        }
        3 => "Ước 3: CT Siêu Thần (90d)".into(),
        4 => "Ước 4: Black Gohan Rose (90d)".into(),
        5 => "Ước 5: Đeo lưng Kẹo Noel".into(),
        7 => {
            if nrb.wish7_stop_power_b > 0 {
                format!("Ước 7: Giảm 200tr SM (<= {} tỉ)", nrb.wish7_stop_power_b)
            } else {
                "Ước 7: Giảm 200tr SM (> 40 tỉ)".into()
            }
        }
        _ => "Ước 3: CT Siêu Thần (90d)".into(),
    }
}
