//! Native Win32 Proxy Pool Manager dialog (HTTP / SOCKS5 Fail-Closed + async TCP Live check).

#![cfg(windows)]

use std::sync::Arc;

use crate::gui::{run_modal_window, GuiTheme};
use crate::manager::AppManager;
use crate::model::ProxyEntry;
use crate::proxy::{allocate_from_pool_capped, check_proxy_tcp, normalize_proxy_with_scheme};
use crate::win32::{DefWindowProcW, DestroyWindow, PostMessageW};
use crate::win32_gui::{
    cb_add, cb_get_sel, cb_set_sel, create_ctrl, get_text, is_checked, lv_ensure_row, lv_insert_col,
    lv_set_sub, msg_box, rgb, set_text, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_PUSHBUTTON,
    CBS_DROPDOWNLIST, CDDS_ITEMPREPAINT, CDDS_PREPAINT, CDRF_DODEFAULT, CDRF_NEWFONT,
    CDRF_NOTIFYITEMDRAW, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_NUMBER, ES_WANTRETURN,
    GetWindowLongPtrW, LVM_DELETEALLITEMS, LVM_SETEXTENDEDLISTVIEWSTYLE, LVS_EX_DOUBLEBUFFER,
    LVS_EX_FULLROWSELECT, LVS_EX_GRIDLINES, LVS_REPORT, LVS_SHOWSELALWAYS, MB_ICONINFO, MB_OK,
    NMHDR, NMLVCUSTOMDRAW, NM_CUSTOMDRAW, SendMessageW, SetWindowLongPtrW, SS_LEFT, WM_CLOSE,
    WM_COMMAND, WM_CREATE, WM_CTLCOLORSTATIC, WM_NOTIFY, WM_USER, WS_EX_CLIENTEDGE, WS_TABSTOP,
    WS_VSCROLL,
};

struct ProxyDlgCtx<'a> {
    mgr: &'a Arc<AppManager>,
    theme: &'a GuiTheme,
    rt: &'a tokio::runtime::Handle,
    ed_paste: isize,
    cb_scheme: isize,
    ed_max: isize,
    chk_over: isize,
    lv: isize,
    row_states: Vec<i8>,
}

pub unsafe fn show_proxy_dialog(
    parent: isize,
    mgr: &Arc<AppManager>,
    theme: &GuiTheme,
    rt: &tokio::runtime::Handle,
) {
    let mut ctx = ProxyDlgCtx {
        mgr, theme, rt, ed_paste: 0, cb_scheme: 0, ed_max: 0, chk_over: 0, lv: 0, row_states: Vec::new(),
    };
    run_modal_window(
        parent, "ModX_NRB_DlgProxy", "Quản Lý Kho Proxy (HTTP / SOCKS5 Fail-Closed)",
        800, 560, proxy_dlg_proc, &mut ctx as *mut ProxyDlgCtx as isize, theme.br_bg,
    );
}

unsafe extern "system" fn proxy_dlg_proc(hwnd: isize, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_CREATE => {
            let cs = *(lp as *const isize);
            let ctx = &mut *(cs as *mut ProxyDlgCtx);
            SetWindowLongPtrW(hwnd, -21, cs);
            let f = ctx.theme.font_ui;
            let fb = ctx.theme.font_bold;

            create_ctrl(hwnd, "STATIC", "Dán proxy (mỗi dòng 1 proxy: ip:port · ip:port:user:pass · socks5://user:pass@ip:port):", SS_LEFT, 0, 14, 10, 760, 20, 0, fb);
            ctx.ed_paste = create_ctrl(hwnd, "EDIT", "", ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL | ES_WANTRETURN | WS_VSCROLL | WS_TABSTOP, WS_EX_CLIENTEDGE, 14, 32, 758, 90, 0, ctx.theme.font_mono);

            create_ctrl(hwnd, "STATIC", "Giao thức:", SS_LEFT, 0, 14, 132, 68, 20, 0, f);
            ctx.cb_scheme = create_ctrl(hwnd, "COMBOBOX", "", CBS_DROPDOWNLIST | WS_TABSTOP, 0, 84, 129, 92, 100, 0, f);
            cb_add(ctx.cb_scheme, "HTTP");
            cb_add(ctx.cb_scheme, "SOCKS5");
            cb_set_sel(ctx.cb_scheme, 0);

            create_ctrl(hwnd, "BUTTON", "+ Thêm Vào Kho", BS_DEFPUSHBUTTON | WS_TABSTOP, 0, 184, 128, 120, 27, 3001, fb);
            create_ctrl(hwnd, "BUTTON", "Check Live TCP", BS_PUSHBUTTON | WS_TABSTOP, 0, 312, 128, 118, 27, 3002, fb);
            create_ctrl(hwnd, "BUTTON", "Xóa Proxy DIE", BS_PUSHBUTTON | WS_TABSTOP, 0, 438, 128, 108, 27, 3004, f);
            create_ctrl(hwnd, "BUTTON", "Xóa Hết", BS_PUSHBUTTON | WS_TABSTOP, 0, 554, 128, 76, 27, 3005, f);

            create_ctrl(hwnd, "STATIC", "Tối đa acc/proxy (0=đều):", SS_LEFT, 0, 14, 166, 155, 20, 0, f);
            ctx.ed_max = create_ctrl(hwnd, "EDIT", "5", ES_NUMBER | WS_TABSTOP, WS_EX_CLIENTEDGE, 172, 163, 52, 24, 0, f);
            ctx.chk_over = create_ctrl(hwnd, "BUTTON", "Ghi đè cả acc đã có proxy", BS_AUTOCHECKBOX | WS_TABSTOP, 0, 236, 165, 195, 22, 0, f);
            create_ctrl(hwnd, "BUTTON", "Chia Đều Proxy Live Cho Acc", BS_PUSHBUTTON | WS_TABSTOP, 0, 438, 162, 192, 27, 3003, fb);

            ctx.lv = create_ctrl(hwnd, "SysListView32", "", LVS_REPORT | LVS_SHOWSELALWAYS | WS_TABSTOP, WS_EX_CLIENTEDGE, 14, 198, 758, 282, 3010, f);
            SendMessageW(ctx.lv, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_GRIDLINES | LVS_EX_DOUBLEBUFFER) as isize);
            lv_insert_col(ctx.lv, 0, "#", 44);
            lv_insert_col(ctx.lv, 1, "Loại", 74);
            lv_insert_col(ctx.lv, 2, "Địa Chỉ Proxy (đã che auth)", 330);
            lv_insert_col(ctx.lv, 3, "Trạng Thái", 110);
            lv_insert_col(ctx.lv, 4, "Ping", 80);
            lv_insert_col(ctx.lv, 5, "Đang Gắn", 86);

            create_ctrl(hwnd, "BUTTON", "Đóng", BS_PUSHBUTTON | WS_TABSTOP, 0, 682, 488, 90, 28, 3099, f);
            refresh_proxy_list(ctx);
            return 0;
        }
        WM_CTLCOLORSTATIC => {
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                let ctx = &*(ptr as *const ProxyDlgCtx);
                crate::win32_gui::SetBkMode(wp as isize, 1);
                return ctx.theme.br_bg;
            }
        }
        WM_NOTIFY => {
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 && lp != 0 {
                let hdr = &*(lp as *const NMHDR);
                if hdr.id_from == 3010 && hdr.code == NM_CUSTOMDRAW {
                    let cd = &mut *(lp as *mut NMLVCUSTOMDRAW);
                    let ctx = &*(ptr as *const ProxyDlgCtx);
                    if cd.nmcd.dw_draw_stage == CDDS_PREPAINT { return CDRF_NOTIFYITEMDRAW; }
                    if cd.nmcd.dw_draw_stage == CDDS_ITEMPREPAINT {
                        let st = ctx.row_states.get(cd.nmcd.dw_item_spec).copied().unwrap_or(0);
                        if st < 0 {
                            cd.clr_text_bk = rgb(254, 226, 226);
                            cd.clr_text = rgb(185, 28, 28);
                        } else if st > 0 {
                            cd.clr_text_bk = rgb(220, 252, 231);
                            cd.clr_text = rgb(22, 101, 52);
                        }
                        return CDRF_NEWFONT;
                    }
                    return CDRF_DODEFAULT;
                }
            }
        }
        WM_COMMAND => {
            let id = wp & 0xFFFF;
            let ptr = GetWindowLongPtrW(hwnd, -21);
            if ptr != 0 {
                let ctx = &mut *(ptr as *mut ProxyDlgCtx);
                match id {
                    3001 => {
                        let raw = get_text(ctx.ed_paste);
                        let scheme = if cb_get_sel(ctx.cb_scheme) == 1 { "socks5" } else { "http" };
                        let (added, bad) = import_proxy_lines(ctx.mgr, &raw, scheme);
                        set_text(ctx.ed_paste, "");
                        refresh_proxy_list(ctx);
                        msg_box(hwnd, "Kho Proxy", &format!("Đã thêm {} proxy (lỗi {} dòng).", added, bad), MB_OK | MB_ICONINFO);
                    }
                    3002 => {
                        let (total, live, die) = run_tcp_proxy_check(ctx.mgr, ctx.rt);
                        refresh_proxy_list(ctx);
                        msg_box(hwnd, "Kiểm Tra Proxy", &format!("Đã check {} proxy:\nLIVE: {} · DIE: {}", total, live, die), MB_OK | MB_ICONINFO);
                    }
                    3003 => {
                        let cap = get_text(ctx.ed_max).trim().parse::<usize>().unwrap_or(0);
                        let over = is_checked(ctx.chk_over);
                        let n = assign_live_proxies(ctx.mgr, cap, over);
                        refresh_proxy_list(ctx);
                        msg_box(hwnd, "Phân Bổ Proxy", &format!("Đã gán proxy Live cho {} tài khoản.", n), MB_OK | MB_ICONINFO);
                    }
                    3004 => {
                        if let Ok(mut g) = ctx.mgr.inner.lock() { g.data.proxies.retain(|p| p.live || !p.checked); }
                        let _ = ctx.mgr.save_current();
                        refresh_proxy_list(ctx);
                    }
                    3005 => {
                        if let Ok(mut g) = ctx.mgr.inner.lock() { g.data.proxies.clear(); }
                        let _ = ctx.mgr.save_current();
                        refresh_proxy_list(ctx);
                    }
                    3099 => {
                        DestroyWindow(hwnd);
                        PostMessageW(0, WM_USER + 99, 0, 0);
                    }
                    _ => {}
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

unsafe fn refresh_proxy_list(ctx: &mut ProxyDlgCtx) {
    let list = ctx.mgr.snapshot_proxies();
    SendMessageW(ctx.lv, LVM_DELETEALLITEMS, 0, 0);
    ctx.row_states.clear();
    for (i, p) in list.iter().enumerate() {
        let st_code = if !p.checked { 0 } else if p.live { 1 } else { -1 };
        ctx.row_states.push(st_code);
        lv_ensure_row(ctx.lv, i as i32, &(i + 1).to_string(), i as isize);
        lv_set_sub(ctx.lv, i as i32, 1, &p.scheme);
        lv_set_sub(ctx.lv, i as i32, 2, &p.masked);
        let st = if !p.checked { "Chưa check" } else if p.live { "LIVE" } else { "DIE" };
        lv_set_sub(ctx.lv, i as i32, 3, st);
        let ping = if p.checked && p.ping_ms >= 0 { format!("{} ms", p.ping_ms) } else { "-".into() };
        lv_set_sub(ctx.lv, i as i32, 4, &ping);
        lv_set_sub(ctx.lv, i as i32, 5, &format!("{} acc", p.assigned_count));
    }
}

fn import_proxy_lines(mgr: &Arc<AppManager>, raw: &str, scheme: &str) -> (usize, usize) {
    let mut added = 0usize;
    let mut bad = 0usize;
    if let Ok(mut g) = mgr.inner.lock() {
        for line in raw.lines() {
            let t = line.trim();
            if t.is_empty() { continue; }
            match normalize_proxy_with_scheme(t, scheme) {
                Ok(norm) if !norm.is_empty() => {
                    if g.data.proxies.iter().any(|p| p.raw == norm) { continue; }
                    g.seq_counter = g.seq_counter.saturating_add(1);
                    let seq = g.seq_counter;
                    g.data.proxies.push(ProxyEntry {
                        id: format!("px_{}", seq),
                        raw: norm, live: true, checked: false, ping_ms: -1, note: String::new(),
                    });
                    added += 1;
                }
                _ => bad += 1,
            }
        }
    }
    let _ = mgr.save_current();
    (added, bad)
}

fn run_tcp_proxy_check(mgr: &Arc<AppManager>, rt: &tokio::runtime::Handle) -> (usize, usize, usize) {
    let list: Vec<(String, String)> = mgr
        .inner.lock()
        .map(|g| g.data.proxies.iter().map(|p| (p.id.clone(), p.raw.clone())).collect())
        .unwrap_or_default();
    let results = rt.block_on(async move {
        let mut hs = Vec::with_capacity(list.len());
        for (id, raw) in list {
            hs.push(tokio::spawn(async move {
                let (live, ping) = check_proxy_tcp(&raw, 5000).await;
                (id, live, ping)
            }));
        }
        let mut out = Vec::new();
        for h in hs {
            if let Ok(r) = h.await { out.push(r); }
        }
        out
    });
    let mut live_n = 0usize;
    let mut die_n = 0usize;
    if let Ok(mut g) = mgr.inner.lock() {
        for (id, live, ping) in &results {
            if *live { live_n += 1; } else { die_n += 1; }
            if let Some(p) = g.data.proxies.iter_mut().find(|x| &x.id == id) {
                p.live = *live;
                p.checked = true;
                p.ping_ms = *ping;
            }
        }
    }
    let _ = mgr.save_current();
    (results.len(), live_n, die_n)
}

fn assign_live_proxies(mgr: &Arc<AppManager>, cap: usize, overwrite: bool) -> usize {
    let mut assigned = 0usize;
    if let Ok(mut g) = mgr.inner.lock() {
        let pool = g.data.proxies.clone();
        let mut used: Vec<String> = g
            .data.accounts.iter()
            .filter(|a| !overwrite && !a.proxy_spec.is_empty())
            .map(|a| a.proxy_spec.clone())
            .collect();
        for acc in g.data.accounts.iter_mut() {
            if !overwrite && !acc.proxy_spec.trim().is_empty() { continue; }
            if let Some(p) = allocate_from_pool_capped(&pool, &used, cap) {
                acc.proxy_spec = p.clone();
                used.push(p);
                assigned += 1;
            }
        }
    }
    let _ = mgr.save_current();
    assigned
}
