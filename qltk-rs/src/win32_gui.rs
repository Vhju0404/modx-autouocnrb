//! Native Win32 GUI FFI bindings and safe widget helpers (`user32`, `gdi32`, `comctl32`).
//! Zero external GUI crates, zero WebView2, zero browser — pure Win Server 2012 R2 -> Win 11.

#![allow(dead_code)]

use std::ffi::c_void;

use crate::win32::{to_wide_null, RECT};

// Window styles
pub const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
pub const WS_POPUP: u32 = 0x8000_0000;
pub const WS_CHILD: u32 = 0x4000_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const WS_DISABLED: u32 = 0x0800_0000;
pub const WS_CLIPCHILDREN: u32 = 0x0200_0000;
pub const WS_CLIPSIBLINGS: u32 = 0x0400_0000;
pub const WS_CAPTION: u32 = 0x00C0_0000;
pub const WS_SYSMENU: u32 = 0x0008_0000;
pub const WS_BORDER: u32 = 0x0080_0000;
pub const WS_VSCROLL: u32 = 0x0020_0000;
pub const WS_HSCROLL: u32 = 0x0010_0000;
pub const WS_GROUP: u32 = 0x0002_0000;
pub const WS_TABSTOP: u32 = 0x0001_0000;
pub const WS_EX_CLIENTEDGE: u32 = 0x0000_0200;
pub const WS_EX_DLGMODALFRAME: u32 = 0x0000_0001;

// Button styles
pub const BS_PUSHBUTTON: u32 = 0x0000_0000;
pub const BS_DEFPUSHBUTTON: u32 = 0x0000_0001;
pub const BS_AUTOCHECKBOX: u32 = 0x0000_0003;
pub const BS_GROUPBOX: u32 = 0x0000_0007;
pub const BS_AUTORADIOBUTTON: u32 = 0x0000_0009;

// Edit styles
pub const ES_LEFT: u32 = 0x0000;
pub const ES_MULTILINE: u32 = 0x0004;
pub const ES_PASSWORD: u32 = 0x0020;
pub const ES_AUTOVSCROLL: u32 = 0x0040;
pub const ES_AUTOHSCROLL: u32 = 0x0080;
pub const ES_READONLY: u32 = 0x0800;
pub const ES_WANTRETURN: u32 = 0x1000;
pub const ES_NUMBER: u32 = 0x2000;

// ComboBox styles
pub const CBS_DROPDOWNLIST: u32 = 0x0003;

// Static styles
pub const SS_LEFT: u32 = 0x0000;
pub const SS_CENTER: u32 = 0x0001;
pub const SS_RIGHT: u32 = 0x0002;
pub const SS_CENTERIMAGE: u32 = 0x0200;
pub const SS_NOPREFIX: u32 = 0x0080;

// ListView styles & messages
pub const LVS_REPORT: u32 = 0x0001;
pub const LVS_SINGLESEL: u32 = 0x0004;
pub const LVS_SHOWSELALWAYS: u32 = 0x0008;
pub const LVS_EX_GRIDLINES: usize = 0x0000_0001;
pub const LVS_EX_CHECKBOXES: usize = 0x0000_0004;
pub const LVS_EX_FULLROWSELECT: usize = 0x0000_0020;
pub const LVS_EX_DOUBLEBUFFER: usize = 0x0001_0000;
pub const LVM_FIRST: u32 = 0x1000;
pub const LVM_GETITEMCOUNT: u32 = LVM_FIRST + 4;
pub const LVM_DELETEITEM: u32 = LVM_FIRST + 8;
pub const LVM_DELETEALLITEMS: u32 = LVM_FIRST + 9;
pub const LVM_GETNEXTITEM: u32 = LVM_FIRST + 12;
pub const LVM_SETITEMSTATE: u32 = LVM_FIRST + 43;
pub const LVM_GETITEMSTATE: u32 = LVM_FIRST + 44;
pub const LVM_SETEXTENDEDLISTVIEWSTYLE: u32 = LVM_FIRST + 54;
pub const LVM_INSERTITEMW: u32 = LVM_FIRST + 77;
pub const LVM_SETITEMTEXTW: u32 = LVM_FIRST + 116;
pub const LVM_INSERTCOLUMNW: u32 = LVM_FIRST + 97;
pub const LVM_SETCOLUMNWIDTH: u32 = LVM_FIRST + 30;
pub const LVNI_SELECTED: usize = 0x0002;
pub const LVIS_STATEIMAGEMASK: u32 = 0xF000;

// Window Messages
pub const WM_CREATE: u32 = 0x0001;
pub const WM_DESTROY: u32 = 0x0002;
pub const WM_SIZE: u32 = 0x0005;
pub const WM_SETREDRAW: u32 = 0x000B;
pub const WM_PAINT: u32 = 0x000F;
pub const WM_CLOSE: u32 = 0x0010;
pub const WM_ERASEBKGND: u32 = 0x0014;
pub const WM_GETMINMAXINFO: u32 = 0x0024;
pub const WM_SETFONT: u32 = 0x0030;
pub const WM_NOTIFY: u32 = 0x004E;
pub const WM_COMMAND: u32 = 0x0111;
pub const WM_TIMER: u32 = 0x0113;
pub const WM_CTLCOLORSTATIC: u32 = 0x0138;
pub const WM_CTLCOLORBTN: u32 = 0x0135;
pub const WM_USER: u32 = 0x0400;

pub const BM_GETCHECK: u32 = 0x00F0;
pub const BM_SETCHECK: u32 = 0x00F1;
pub const BST_UNCHECKED: usize = 0;
pub const BST_CHECKED: usize = 1;

pub const CB_ADDSTRING: u32 = 0x0143;
pub const CB_GETCURSEL: u32 = 0x0147;
pub const CB_SETCURSEL: u32 = 0x014E;
pub const CB_RESETCONTENT: u32 = 0x014B;

pub const BN_CLICKED: u16 = 0;
pub const EN_CHANGE: u16 = 0x0300;
pub const CBN_SELCHANGE: u16 = 1;
pub const NM_DBLCLK: u32 = 0u32.wrapping_sub(3);
pub const NM_CUSTOMDRAW: u32 = 0u32.wrapping_sub(12);
pub const CDDS_PREPAINT: u32 = 0x0000_0001;
pub const CDDS_ITEMPREPAINT: u32 = 0x0001_0001;
pub const CDRF_DODEFAULT: isize = 0x0000_0000;
pub const CDRF_NEWFONT: isize = 0x0000_0002;
pub const CDRF_NOTIFYITEMDRAW: isize = 0x0000_0020;

pub const MB_OK: u32 = 0x0000_0000;
pub const MB_YESNO: u32 = 0x0000_0004;
pub const MB_ICONWARNING: u32 = 0x0000_0030;
pub const MB_ICONINFO: u32 = 0x0000_0040;
pub const MB_ICONERROR: u32 = 0x0000_0010;
pub const IDYES: i32 = 6;

pub const DT_LEFT: u32 = 0x0000;
pub const DT_RIGHT: u32 = 0x0002;
pub const DT_VCENTER: u32 = 0x0004;
pub const DT_SINGLELINE: u32 = 0x0020;
pub const DT_NOPREFIX: u32 = 0x0800;

pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

#[repr(C)]
pub struct INITCOMMONCONTROLSEX {
    pub dw_size: u32,
    pub dw_icc: u32,
}

#[repr(C)]
pub struct LVCOLUMNW {
    pub mask: u32,
    pub fmt: i32,
    pub cx: i32,
    pub psz_text: *mut u16,
    pub cch_text_max: i32,
    pub i_sub_item: i32,
    pub i_image: i32,
    pub i_order: i32,
    pub cx_min: i32,
    pub cx_default: i32,
    pub cx_ideal: i32,
}

#[repr(C)]
pub struct LVITEMW {
    pub mask: u32,
    pub i_item: i32,
    pub i_sub_item: i32,
    pub state: u32,
    pub state_mask: u32,
    pub psz_text: *mut u16,
    pub cch_text_max: i32,
    pub i_image: i32,
    pub l_param: isize,
    pub i_indent: i32,
    pub i_group_id: i32,
    pub c_columns: u32,
    pub pu_columns: *mut u32,
    pub pi_col_fmt: *mut i32,
    pub i_group: i32,
}

#[repr(C)]
pub struct NMHDR {
    pub hwnd_from: isize,
    pub id_from: usize,
    pub code: u32,
}

#[repr(C)]
pub struct NMCUSTOMDRAW {
    pub hdr: NMHDR,
    pub dw_draw_stage: u32,
    pub hdc: isize,
    pub rc: RECT,
    pub dw_item_spec: usize,
    pub u_item_state: u32,
    pub l_item_lparam: isize,
}

#[repr(C)]
pub struct NMLVCUSTOMDRAW {
    pub nmcd: NMCUSTOMDRAW,
    pub clr_text: u32,
    pub clr_text_bk: u32,
    pub i_sub_item: i32,
    pub dw_item_type: u32,
    pub clr_face: u32,
    pub i_icon_effect: i32,
    pub i_icon_phase: i32,
    pub i_part_id: i32,
    pub i_state_id: i32,
    pub rc_text: RECT,
    pub u_align: u32,
}

#[repr(C)]
pub struct PAINTSTRUCT {
    pub hdc: isize,
    pub f_erase: i32,
    pub rc_paint: RECT,
    pub f_restore: i32,
    pub f_inc_update: i32,
    pub rgb_reserved: [u8; 32],
}

#[repr(C)]
pub struct MINMAXINFO {
    pub pt_reserved: [i32; 2],
    pub pt_max_size: [i32; 2],
    pub pt_max_position: [i32; 2],
    pub pt_min_track_size: [i32; 2],
    pub pt_max_track_size: [i32; 2],
}

#[cfg(windows)]
#[link(name = "comctl32")]
extern "system" {
    pub fn InitCommonControlsEx(icc: *const INITCOMMONCONTROLSEX) -> i32;
}

#[cfg(windows)]
#[link(name = "gdi32")]
extern "system" {
    pub fn CreateFontW(
        h: i32, w: i32, esc: i32, ori: i32, weight: i32,
        italic: u32, under: u32, strike: u32, charset: u32,
        out_prec: u32, clip_prec: u32, quality: u32, pitch: u32, face: *const u16,
    ) -> isize;
    pub fn CreateSolidBrush(color: u32) -> isize;
    pub fn DeleteObject(obj: isize) -> i32;
    pub fn SelectObject(hdc: isize, obj: isize) -> isize;
    pub fn SetTextColor(hdc: isize, color: u32) -> u32;
    pub fn SetBkColor(hdc: isize, color: u32) -> u32;
    pub fn SetBkMode(hdc: isize, mode: i32) -> i32;
}

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    pub fn SendMessageW(hwnd: isize, msg: u32, wp: usize, lp: isize) -> isize;
    pub fn GetClientRect(hwnd: isize, rc: *mut RECT) -> i32;
    pub fn SetWindowTextW(hwnd: isize, text: *const u16) -> i32;
    pub fn GetWindowTextLengthW(hwnd: isize) -> i32;
    pub fn GetWindowTextW(hwnd: isize, buf: *mut u16, max: i32) -> i32;
    pub fn EnableWindow(hwnd: isize, enable: i32) -> i32;
    pub fn SetTimer(hwnd: isize, id: usize, ms: u32, proc: *const c_void) -> usize;
    pub fn KillTimer(hwnd: isize, id: usize) -> i32;
    pub fn LoadCursorW(inst: isize, name: *const u16) -> isize;
    pub fn MessageBoxW(hwnd: isize, text: *const u16, cap: *const u16, utype: u32) -> i32;
    pub fn BeginPaint(hwnd: isize, ps: *mut PAINTSTRUCT) -> isize;
    pub fn EndPaint(hwnd: isize, ps: *const PAINTSTRUCT) -> i32;
    pub fn FillRect(hdc: isize, rc: *const RECT, hbr: isize) -> i32;
    pub fn DrawTextW(hdc: isize, s: *const u16, n: i32, rc: *mut RECT, fmt: u32) -> i32;
    pub fn InvalidateRect(hwnd: isize, rc: *const RECT, erase: i32) -> i32;
    pub fn UpdateWindow(hwnd: isize) -> i32;
    pub fn FindWindowW(cls: *const u16, title: *const u16) -> isize;
    pub fn GetSystemMetrics(idx: i32) -> i32;
    pub fn SetWindowLongPtrW(hwnd: isize, idx: i32, val: isize) -> isize;
    pub fn GetWindowLongPtrW(hwnd: isize, idx: i32) -> isize;
}

#[cfg(windows)]
pub unsafe fn init_common_controls() {
    let icc = INITCOMMONCONTROLSEX {
        dw_size: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
        dw_icc: 0x0000_0004 | 0x0000_0008 | 0x0000_4000, // LISTVIEW | TREEVIEW | STANDARD
    };
    InitCommonControlsEx(&icc);
}

#[cfg(windows)]
pub unsafe fn make_font(name: &str, px: i32, bold: bool) -> isize {
    let w = to_wide_null(name);
    CreateFontW(
        -px, 0, 0, 0, if bold { 700 } else { 400 },
        0, 0, 0, 1, 0, 0, 5, 0, // DEFAULT_CHARSET, CLEARTYPE_QUALITY
        w.as_ptr(),
    )
}

#[cfg(windows)]
pub unsafe fn create_ctrl(
    parent: isize,
    cls: &str,
    text: &str,
    style: u32,
    ex_style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: usize,
    font: isize,
) -> isize {
    let cw = to_wide_null(cls);
    let tw = to_wide_null(text);
    let inst = crate::win32::GetModuleHandleW(std::ptr::null());
    let hwnd = crate::win32::CreateWindowExW(
        ex_style, cw.as_ptr(), tw.as_ptr(), WS_CHILD | WS_VISIBLE | style,
        x, y, w, h, parent, id as isize, inst, std::ptr::null(),
    );
    if hwnd != 0 && font != 0 {
        SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
    }
    hwnd
}

#[cfg(windows)]
pub unsafe fn set_text(hwnd: isize, s: &str) {
    if hwnd == 0 { return; }
    let w = to_wide_null(s);
    SetWindowTextW(hwnd, w.as_ptr());
}

#[cfg(windows)]
pub unsafe fn get_text(hwnd: isize) -> String {
    if hwnd == 0 { return String::new(); }
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 { return String::new(); }
    let mut buf = vec![0u16; (len as usize) + 2];
    let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    String::from_utf16_lossy(&buf[..(n.max(0) as usize)])
}

#[cfg(windows)]
pub unsafe fn is_checked(hwnd: isize) -> bool {
    SendMessageW(hwnd, BM_GETCHECK, 0, 0) as usize == BST_CHECKED
}

#[cfg(windows)]
pub unsafe fn set_checked(hwnd: isize, on: bool) {
    SendMessageW(hwnd, BM_SETCHECK, if on { BST_CHECKED } else { BST_UNCHECKED }, 0);
}

#[cfg(windows)]
pub unsafe fn cb_clear(hwnd: isize) {
    SendMessageW(hwnd, CB_RESETCONTENT, 0, 0);
}

#[cfg(windows)]
pub unsafe fn cb_add(hwnd: isize, s: &str) {
    let w = to_wide_null(s);
    SendMessageW(hwnd, CB_ADDSTRING, 0, w.as_ptr() as isize);
}

#[cfg(windows)]
pub unsafe fn cb_get_sel(hwnd: isize) -> i32 {
    SendMessageW(hwnd, CB_GETCURSEL, 0, 0) as i32
}

#[cfg(windows)]
pub unsafe fn cb_set_sel(hwnd: isize, idx: i32) {
    SendMessageW(hwnd, CB_SETCURSEL, idx.max(0) as usize, 0);
}

#[cfg(windows)]
pub unsafe fn lv_insert_col(lv: isize, idx: i32, title: &str, width: i32) {
    let mut w = to_wide_null(title);
    let col = LVCOLUMNW {
        mask: 0x0001 | 0x0002 | 0x0004, // LVCF_FMT | LVCF_WIDTH | LVCF_TEXT
        fmt: 0,
        cx: width,
        psz_text: w.as_mut_ptr(),
        cch_text_max: w.len() as i32,
        i_sub_item: idx,
        i_image: 0,
        i_order: 0,
        cx_min: 0,
        cx_default: 0,
        cx_ideal: 0,
    };
    SendMessageW(lv, LVM_INSERTCOLUMNW, idx as usize, &col as *const _ as isize);
}

#[cfg(windows)]
pub unsafe fn lv_ensure_row(lv: isize, row: i32, col0: &str, lparam: isize) {
    let count = SendMessageW(lv, LVM_GETITEMCOUNT, 0, 0) as i32;
    let mut w = to_wide_null(col0);
    let item = LVITEMW {
        mask: 0x0001 | 0x0004, // LVIF_TEXT | LVIF_PARAM
        i_item: row,
        i_sub_item: 0,
        state: 0,
        state_mask: 0,
        psz_text: w.as_mut_ptr(),
        cch_text_max: w.len() as i32,
        i_image: 0,
        l_param: lparam,
        i_indent: 0,
        i_group_id: 0,
        c_columns: 0,
        pu_columns: std::ptr::null_mut(),
        pi_col_fmt: std::ptr::null_mut(),
        i_group: 0,
    };
    if row >= count {
        SendMessageW(lv, LVM_INSERTITEMW, 0, &item as *const _ as isize);
    } else {
        lv_set_sub(lv, row, 0, col0);
    }
}

#[cfg(windows)]
pub unsafe fn lv_set_sub(lv: isize, row: i32, sub: i32, text: &str) {
    let mut w = to_wide_null(text);
    let item = LVITEMW {
        mask: 0x0001,
        i_item: row,
        i_sub_item: sub,
        state: 0,
        state_mask: 0,
        psz_text: w.as_mut_ptr(),
        cch_text_max: w.len() as i32,
        i_image: 0,
        l_param: 0,
        i_indent: 0,
        i_group_id: 0,
        c_columns: 0,
        pu_columns: std::ptr::null_mut(),
        pi_col_fmt: std::ptr::null_mut(),
        i_group: 0,
    };
    SendMessageW(lv, LVM_SETITEMTEXTW, row as usize, &item as *const _ as isize);
}

#[cfg(windows)]
pub unsafe fn lv_get_checked(lv: isize, row: i32) -> bool {
    let st = SendMessageW(lv, LVM_GETITEMSTATE, row as usize, LVIS_STATEIMAGEMASK as isize) as u32;
    ((st >> 12) & 0xF) == 2
}

#[cfg(windows)]
pub unsafe fn lv_set_checked(lv: isize, row: i32, checked: bool) {
    let item = LVITEMW {
        mask: 0x0008, // LVIF_STATE
        i_item: row,
        i_sub_item: 0,
        state: if checked { 2u32 << 12 } else { 1u32 << 12 },
        state_mask: LVIS_STATEIMAGEMASK,
        psz_text: std::ptr::null_mut(),
        cch_text_max: 0,
        i_image: 0,
        l_param: 0,
        i_indent: 0,
        i_group_id: 0,
        c_columns: 0,
        pu_columns: std::ptr::null_mut(),
        pi_col_fmt: std::ptr::null_mut(),
        i_group: 0,
    };
    SendMessageW(lv, LVM_SETITEMSTATE, row as usize, &item as *const _ as isize);
}

#[cfg(windows)]
pub unsafe fn lv_selected_idx(lv: isize) -> i32 {
    SendMessageW(lv, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize) as i32
}

#[cfg(windows)]
pub unsafe fn msg_box(parent: isize, title: &str, text: &str, flags: u32) -> i32 {
    let tw = to_wide_null(text);
    let cw = to_wide_null(title);
    MessageBoxW(parent, tw.as_ptr(), cw.as_ptr(), flags)
}
