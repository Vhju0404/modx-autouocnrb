//! Pure Win32 helpers: Single-instance Mutex, Job Object kill-on-close, RAM metrics, grid arrange.

#![allow(dead_code)]

use std::ffi::c_void;
use std::path::Path;
use std::process::Command;

pub fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn from_wide_buf(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct MSG {
    pub hwnd: isize,
    pub message: u32,
    pub wparam: usize,
    pub lparam: isize,
    pub time: u32,
    pub pt: POINT,
}

#[repr(C)]
pub struct PROCESS_MEMORY_COUNTERS {
    pub cb: u32,
    pub page_fault_count: u32,
    pub peak_working_set_size: usize,
    pub working_set_size: usize,
    pub quota_peak_paged_pool_usage: usize,
    pub quota_paged_pool_usage: usize,
    pub quota_peak_non_paged_pool_usage: usize,
    pub quota_non_paged_pool_usage: usize,
    pub pagefile_usage: usize,
    pub peak_pagefile_usage: usize,
}

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cb_size: u32,
    pub style: u32,
    pub lpfn_wnd_proc: Option<unsafe extern "system" fn(isize, u32, usize, isize) -> isize>,
    pub cb_cls_extra: i32,
    pub cb_wnd_extra: i32,
    pub h_instance: isize,
    pub h_icon: isize,
    pub h_cursor: isize,
    pub hbr_background: isize,
    pub lpsz_menu_name: *const u16,
    pub lpsz_class_name: *const u16,
    pub h_icon_sm: isize,
}

#[repr(C)]
pub struct NOTIFYICONDATAW {
    pub cb_size: u32,
    pub hwnd: isize,
    pub u_id: u32,
    pub u_flags: u32,
    pub u_callback_message: u32,
    pub h_icon: isize,
    pub sz_tip: [u16; 128],
    pub dw_state: u32,
    pub dw_state_mask: u32,
    pub sz_info: [u16; 256],
    pub u_version: u32,
    pub sz_info_title: [u16; 64],
    pub dw_info_flags: u32,
    pub guid_item: [u8; 16],
    pub h_balloon_icon: isize,
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    pub fn CreateMutexW(lp_attr: *const c_void, b_owner: i32, lp_name: *const u16) -> isize;
    pub fn CloseHandle(h: isize) -> i32;
    pub fn GetLastError() -> u32;
    pub fn GetModuleHandleW(lp_name: *const u16) -> isize;
    pub fn GetCurrentProcess() -> isize;
    pub fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    pub fn TerminateProcess(h: isize, code: u32) -> i32;
    pub fn CreateJobObjectW(attr: *const c_void, name: *const u16) -> isize;
    pub fn SetInformationJobObject(h: isize, cls: u32, info: *const c_void, len: u32) -> i32;
    pub fn AssignProcessToJobObject(h_job: isize, h_proc: isize) -> i32;
}

#[cfg(windows)]
#[link(name = "psapi")]
extern "system" {
    pub fn GetProcessMemoryInfo(h: isize, pmc: *mut PROCESS_MEMORY_COUNTERS, cb: u32) -> i32;
    pub fn EmptyWorkingSet(h: isize) -> i32;
}

#[cfg(windows)]
#[link(name = "shell32")]
extern "system" {
    pub fn Shell_NotifyIconW(msg: u32, data: *const NOTIFYICONDATAW) -> i32;
}

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassExW(w: *const WNDCLASSEXW) -> u16;
    pub fn CreateWindowExW(
        ex: u32, cls: *const u16, title: *const u16, style: u32,
        x: i32, y: i32, w: i32, h: i32,
        parent: isize, menu: isize, inst: isize, param: *const c_void,
    ) -> isize;
    pub fn DefWindowProcW(hwnd: isize, msg: u32, wp: usize, lp: isize) -> isize;
    pub fn GetMessageW(m: *mut MSG, hwnd: isize, min: u32, max: u32) -> i32;
    pub fn TranslateMessage(m: *const MSG) -> i32;
    pub fn DispatchMessageW(m: *const MSG) -> isize;
    pub fn PostQuitMessage(code: i32);
    pub fn DestroyWindow(hwnd: isize) -> i32;
    pub fn PostMessageW(hwnd: isize, msg: u32, wp: usize, lp: isize) -> i32;
    pub fn SetForegroundWindow(hwnd: isize) -> i32;
    pub fn CreatePopupMenu() -> isize;
    pub fn AppendMenuW(menu: isize, flags: u32, id: usize, text: *const u16) -> i32;
    pub fn TrackPopupMenu(menu: isize, flags: u32, x: i32, y: i32, r: i32, hwnd: isize, rc: *const c_void) -> i32;
    pub fn DestroyMenu(menu: isize) -> i32;
    pub fn GetCursorPos(pt: *mut POINT) -> i32;
    pub fn LoadIconW(inst: isize, name: *const u16) -> isize;
    pub fn GetWindowRect(hwnd: isize, rc: *mut RECT) -> i32;
    pub fn MoveWindow(hwnd: isize, x: i32, y: i32, w: i32, h: i32, repaint: i32) -> i32;
    pub fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    pub fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
    pub fn IsWindow(hwnd: isize) -> i32;
    pub fn IsWindowVisible(hwnd: isize) -> i32;
    pub fn IsIconic(hwnd: isize) -> i32;
    pub fn GetClassNameW(hwnd: isize, buf: *mut u16, max: i32) -> i32;
    pub fn EnumWindows(cb: unsafe extern "system" fn(isize, isize) -> i32, lp: isize) -> i32;
    pub fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
    pub fn SystemParametersInfoW(action: u32, param: u32, pv: *mut c_void, win_ini: u32) -> i32;
}

pub fn acquire_single_instance(name: &str) -> (isize, bool) {
    #[cfg(windows)]
    unsafe {
        let w = to_wide_null(name);
        let h = CreateMutexW(std::ptr::null(), 0, w.as_ptr());
        if h == 0 {
            return (0, true);
        }
        if GetLastError() == 183 {
            CloseHandle(h);
            return (0, false);
        }
        (h, true)
    }
    #[cfg(not(windows))]
    { let _ = name; (0, true) }
}

pub fn release_single_instance(h: isize) {
    #[cfg(windows)]
    if h != 0 { unsafe { CloseHandle(h); } }
}

pub fn kill_process(pid: u32) {
    if pid == 0 { return; }
    #[cfg(windows)]
    unsafe {
        let h = OpenProcess(0x0001, 0, pid);
        if h != 0 {
            TerminateProcess(h, 1);
            CloseHandle(h);
        }
    }
}

pub fn self_working_set_kb() -> u64 {
    #[cfg(windows)]
    unsafe {
        let h = GetCurrentProcess();
        let mut pmc: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if GetProcessMemoryInfo(h, &mut pmc, pmc.cb) != 0 {
            return (pmc.working_set_size / 1024) as u64;
        }
        0
    }
    #[cfg(not(windows))]
    { 0 }
}

pub fn process_working_set_kb(pid: u32) -> u64 {
    if pid == 0 { return 0; }
    #[cfg(windows)]
    unsafe {
        let h = OpenProcess(0x0410, 0, pid); // PROCESS_QUERY_INFORMATION | PROCESS_VM_READ
        if h == 0 { return 0; }
        let mut pmc: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let ok = GetProcessMemoryInfo(h, &mut pmc, pmc.cb);
        CloseHandle(h);
        if ok != 0 { (pmc.working_set_size / 1024) as u64 } else { 0 }
    }
    #[cfg(not(windows))]
    { 0 }
}

pub fn trim_working_sets(pids: &[u32]) {
    #[cfg(windows)]
    unsafe {
        let cur = GetCurrentProcess();
        if cur != 0 {
            EmptyWorkingSet(cur);
        }
        for &pid in pids {
            if pid == 0 { continue; }
            let h = OpenProcess(0x0500, 0, pid); // QUERY_INFORMATION | SET_QUOTA
            if h != 0 {
                EmptyWorkingSet(h);
                CloseHandle(h);
            }
        }
    }
    #[cfg(not(windows))]
    { let _ = pids; }
}

#[cfg(windows)]
struct FindCtx {
    target_pid: u32,
    found: isize,
}

#[cfg(windows)]
unsafe extern "system" fn enum_find_proc(hwnd: isize, lparam: isize) -> i32 {
    let ctx = &mut *(lparam as *mut FindCtx);
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid != ctx.target_pid {
        return 1;
    }
    let mut cls_buf = [0u16; 128];
    let n = GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32);
    let cls = if n > 0 { from_wide_buf(&cls_buf[..n as usize]) } else { String::new() };
    if cls == "NroClient_HostClass" {
        ctx.found = hwnd;
        return 0;
    }
    if IsWindowVisible(hwnd) != 0 && ctx.found == 0 {
        let mut rc = RECT::default();
        if GetWindowRect(hwnd, &mut rc) != 0 && (rc.right - rc.left) >= 120 && (rc.bottom - rc.top) >= 90 {
            ctx.found = hwnd;
        }
    }
    1
}

pub fn arrange_client_grid(pids: &[u32], target_w: i32, target_h: i32) -> usize {
    #[cfg(windows)]
    unsafe {
        let mut hwnds = Vec::new();
        for &pid in pids {
            if pid == 0 { continue; }
            let mut ctx = FindCtx { target_pid: pid, found: 0 };
            EnumWindows(enum_find_proc, &mut ctx as *mut FindCtx as isize);
            if ctx.found != 0 && IsWindow(ctx.found) != 0 {
                hwnds.push(ctx.found);
            }
        }
        if hwnds.is_empty() {
            return 0;
        }
        let mut wa = RECT { left: 0, top: 0, right: 1920, bottom: 1032 };
        let _ = SystemParametersInfoW(0x0030, 0, &mut wa as *mut RECT as *mut c_void, 0);
        let area_w = (wa.right - wa.left).max(400);
        let area_h = (wa.bottom - wa.top).max(300);
        let def_w = target_w.clamp(240, area_w);
        let def_h = target_h.clamp(180, area_h);

        let mut x = wa.left;
        let mut y = wa.top;
        let mut row_h = 0i32;
        let mut arranged = 0usize;

        for h in hwnds {
            if IsIconic(h) != 0 {
                ShowWindow(h, 9); // SW_RESTORE
            } else if IsWindowVisible(h) == 0 {
                ShowWindow(h, 4); // SW_SHOWNOACTIVATE
            }
            let mut rc = RECT::default();
            let (w, ht) = if GetWindowRect(h, &mut rc) != 0 {
                let rw = rc.right - rc.left;
                let rh = rc.bottom - rc.top;
                if rw > 120 && rh > 90 && rw <= area_w && rh <= area_h { (rw, rh) } else { (def_w, def_h) }
            } else {
                (def_w, def_h)
            };
            if x > wa.left && x + w > wa.right {
                x = wa.left;
                y += row_h;
                row_h = 0;
            }
            if y + ht > wa.bottom {
                y = wa.top;
            }
            MoveWindow(h, x, y, w, ht, 1);
            let fl = 0x0001 | 0x0002 | 0x0010 | 0x0040;
            SetWindowPos(h, -1, 0, 0, 0, 0, fl);
            SetWindowPos(h, -2, 0, 0, 0, 0, fl);
            x += w;
            if ht > row_h { row_h = ht; }
            arranged += 1;
        }
        arranged
    }
    #[cfg(not(windows))]
    { let _ = (pids, target_w, target_h); 0 }
}

pub fn bind_kill_on_close_job(pid: u32) {
    #[cfg(windows)]
    {
        use std::sync::OnceLock;
        #[repr(C)] struct IoCounters { _d: [u64; 6] }
        #[repr(C)] struct BasicLimit { _t: [i64; 2], flags: u32, _w: [usize; 2], _p: u32, _a: usize, _pc: u32, _sc: u32 }
        #[repr(C)] struct ExtLimit { basic: BasicLimit, io: IoCounters, _m: [usize; 4] }

        static JOB: OnceLock<isize> = OnceLock::new();
        let h_job = *JOB.get_or_init(|| unsafe {
            let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if h != 0 {
                let mut info: ExtLimit = std::mem::zeroed();
                info.basic.flags = 0x2000;
                SetInformationJobObject(h, 9, &info as *const _ as *const c_void, std::mem::size_of::<ExtLimit>() as u32);
            }
            h
        });
        if h_job != 0 && pid > 0 {
            unsafe {
                let hp = OpenProcess(0x0101, 0, pid);
                if hp != 0 {
                    AssignProcessToJobObject(h_job, hp);
                    CloseHandle(hp);
                }
            }
        }
    }
    #[cfg(not(windows))]
    { let _ = pid; }
}

pub fn open_app_window(url: &str) {
    let pf = std::env::var("ProgramFiles").unwrap_or_default();
    let pf86 = std::env::var("ProgramFiles(x86)").unwrap_or_default();
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let cands = [
        format!(r"{}\Microsoft\Edge\Application\msedge.exe", pf86),
        format!(r"{}\Microsoft\Edge\Application\msedge.exe", pf),
        format!(r"{}\Google\Chrome\Application\chrome.exe", pf),
        format!(r"{}\Google\Chrome\Application\chrome.exe", pf86),
        format!(r"{}\Google\Chrome\Application\chrome.exe", local),
    ];
    let prof = std::env::temp_dir().join("ModX_AutoUocNRB_UI");
    for exe in cands {
        if Path::new(&exe).is_file() {
            if Command::new(&exe)
                .args([
                    &format!("--app={}", url),
                    &format!("--user-data-dir={}", prof.display()),
                    "--window-size=1380,860",
                    "--disable-extensions",
                    "--no-first-run",
                    "--no-default-browser-check",
                    "--disable-sync",
                    "--disk-cache-size=1",
                ])
                .spawn()
                .is_ok()
            {
                return;
            }
        }
    }
    let _ = Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", url]).spawn();
}
