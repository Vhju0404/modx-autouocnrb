//! Extra REST API handlers: single account add/edit, batch runner, proxy pool ops, history CSV, system utils.

use std::sync::Arc;

use nro_state::SERVERS;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::manager::AppManager;
use crate::model::{current_date_ymd, AccountEntry, ProxyEntry, RuntimeSlot};
use crate::proxy::{allocate_from_pool_capped, check_proxy_tcp, normalize_proxy_spec, normalize_proxy_with_scheme};

pub fn dispatch_extra_api(
    mgr: &Arc<AppManager>,
    method: &str,
    path: &str,
    body: &[u8],
) -> Option<(u16, String)> {
    match (method, path) {
        ("POST", "/api/accounts/add") => Some(handle_add_account(mgr, body)),
        ("POST", "/api/accounts/edit") => Some(handle_edit_account(mgr, body)),
        ("POST", "/api/accounts/clear_warn") => Some(handle_clear_warn(mgr, body)),
        ("POST", "/api/accounts/reset_daily") => Some(handle_reset_daily(mgr, body)),
        ("POST", "/api/batch/start") => Some(handle_batch_start(mgr, body)),
        ("POST", "/api/batch/stop") => {
            mgr.stop_batch();
            Some(ok(json!({"ok": true})))
        }
        ("POST", "/api/proxies/import") => Some(handle_import_proxies(mgr, body)),
        ("POST", "/api/proxies/delete") => Some(handle_delete_proxies(mgr, body)),
        ("POST", "/api/proxies/delete_die") => Some(handle_delete_die_proxies(mgr)),
        ("POST", "/api/proxies/assign") => Some(handle_assign_proxies(mgr, body)),
        ("POST", "/api/history/clear") => {
            if let Ok(mut g) = mgr.inner.lock() {
                g.data.history.clear();
            }
            let _ = mgr.save_current();
            Some(ok(json!({"ok": true})))
        }
        ("POST", "/api/logs/clear") => {
            mgr.clear_logs();
            Some(ok(json!({"ok": true})))
        }
        ("POST", "/api/system/trim_ram") => {
            let (before, after) = mgr.trim_ram();
            Some(ok(json!({"ok": true, "beforeMb": before, "afterMb": after})))
        }
        ("POST", "/api/system/arrange") => {
            let arranged = mgr.arrange_windows();
            Some(ok(json!({"ok": true, "arranged": arranged})))
        }
        ("POST", "/api/captcha/check") => Some(handle_check_captcha(mgr, body)),
        _ => None,
    }
}

pub fn build_history_csv(mgr: &Arc<AppManager>) -> Vec<u8> {
    let mut out = String::from("\u{FEFF}ThoiGian,TaiKhoan,Server,DieuUoc,TrangThai,ChiTiet\r\n");
    if let Ok(g) = mgr.inner.lock() {
        for h in &g.data.history {
            out.push_str(&format!(
                "{},{},{},Uoc {},{},{}\r\n",
                csv_esc(&h.time),
                csv_esc(&h.account),
                csv_esc(&h.server_name),
                h.wish_mode,
                csv_esc(&h.status),
                csv_esc(&h.detail)
            ));
        }
    }
    out.into_bytes()
}

/// Async handler for `POST /api/proxies/check` (real TCP connect ping across pool).
pub async fn handle_check_proxies_async(mgr: &Arc<AppManager>) -> (u16, String) {
    let list: Vec<(String, String)> = {
        let g = mgr.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.data.proxies.iter().map(|p| (p.id.clone(), p.raw.clone())).collect()
    };
    let mut handles = Vec::with_capacity(list.len());
    for (id, raw) in list {
        handles.push(tokio::spawn(async move {
            let (live, ping_ms) = check_proxy_tcp(&raw, 3500).await;
            (id, live, ping_ms)
        }));
    }
    let mut results = Vec::with_capacity(handles.len());
    for h in handles {
        if let Ok(r) = h.await {
            results.push(r);
        }
    }
    let mut live_n = 0usize;
    let mut die_n = 0usize;
    if let Ok(mut g) = mgr.inner.lock() {
        for (id, live, ping_ms) in &results {
            if *live { live_n += 1; } else { die_n += 1; }
            if let Some(p) = g.data.proxies.iter_mut().find(|x| &x.id == id) {
                p.live = *live;
                p.checked = true;
                p.ping_ms = *ping_ms;
            }
        }
    }
    let _ = mgr.save_current();
    mgr.push_log(format!("[PROXY] Kiểm tra xong {} proxy: {} LIVE · {} DIE", results.len(), live_n, die_n));
    ok(json!({"ok": true, "total": results.len(), "live": live_n, "die": die_n}))
}

fn handle_add_account(mgr: &Arc<AppManager>, body: &[u8]) -> (u16, String) {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Req {
        username: String,
        password: String,
        #[serde(default)]
        server_index: i32,
        #[serde(default)]
        proxy_spec: String,
        #[serde(default)]
        note: String,
        #[serde(default)]
        launch_mode: String,
    }
    let Ok(req) = serde_json::from_slice::<Req>(body) else { return bad("Dữ liệu tài khoản không hợp lệ"); };
    let user = req.username.trim();
    let pass = req.password.trim();
    if user.is_empty() || pass.is_empty() {
        return bad("Cần nhập đủ tài khoản và mật khẩu");
    }
    let proxy_norm = match normalize_proxy_spec(&req.proxy_spec) {
        Ok(p) => p,
        Err(e) => return bad(&e),
    };
    let sv = req.server_index.clamp(0, (SERVERS.len() - 1) as i32);
    let today = current_date_ymd();
    let mut created_id = String::new();
    if let Ok(mut g) = mgr.inner.lock() {
        if g.data.accounts.iter().any(|a| a.username == user && a.server_index == sv) {
            return bad("Tài khoản đã tồn tại ở Server này");
        }
        g.seq_counter = g.seq_counter.saturating_add(1);
        let id = format!("acc_{}", g.seq_counter);
        let mut nrb = g.data.default_nrb.clone();
        nrb.daily_date = today;
        let mode = if req.launch_mode == "visible" || req.launch_mode == "hidden" {
            req.launch_mode.clone()
        } else {
            g.data.settings.default_mode.clone()
        };
        let entry = AccountEntry {
            id: id.clone(),
            username: user.to_string(),
            password_enc: mgr.store.vault.encrypt(pass),
            server_index: sv,
            note: req.note.trim().to_string(),
            proxy_spec: proxy_norm,
            launch_mode: mode,
            nrb,
            ..Default::default()
        };
        g.runtime.insert(id.clone(), RuntimeSlot::idle());
        g.data.accounts.push(entry);
        created_id = id;
    }
    let _ = mgr.save_current();
    mgr.push_log(format!("[QLTK] Đã thêm tài khoản {}", user));
    ok(json!({"ok": true, "id": created_id}))
}

fn handle_edit_account(mgr: &Arc<AppManager>, body: &[u8]) -> (u16, String) {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Req {
        id: String,
        username: String,
        #[serde(default)]
        password: String,
        #[serde(default)]
        server_index: i32,
        #[serde(default)]
        proxy_spec: String,
        #[serde(default)]
        keep_proxy: bool,
        #[serde(default)]
        note: String,
        #[serde(default)]
        launch_mode: String,
        #[serde(default = "def_fps")]
        target_fps: i32,
        #[serde(default = "def_spd")]
        game_speed: f64,
    }
    fn def_fps() -> i32 { 15 }
    fn def_spd() -> f64 { 1.0 }

    let Ok(req) = serde_json::from_slice::<Req>(body) else { return bad("Dữ liệu cập nhật không hợp lệ"); };
    let user = req.username.trim();
    if user.is_empty() {
        return bad("Tài khoản không được để trống");
    }
    let proxy_norm = if req.keep_proxy {
        None
    } else {
        match normalize_proxy_spec(&req.proxy_spec) {
            Ok(p) => Some(p),
            Err(e) => return bad(&e),
        }
    };
    let sv = req.server_index.clamp(0, (SERVERS.len() - 1) as i32);
    if let Ok(mut g) = mgr.inner.lock() {
        let Some(acc) = g.data.accounts.iter_mut().find(|a| a.id == req.id) else {
            return bad("Không tìm thấy tài khoản");
        };
        acc.username = user.to_string();
        if !req.password.trim().is_empty() {
            acc.password_enc = mgr.store.vault.encrypt(req.password.trim());
        }
        acc.server_index = sv;
        if let Some(p) = proxy_norm {
            acc.proxy_spec = p;
        }
        acc.note = req.note.trim().to_string();
        if req.launch_mode == "hidden" || req.launch_mode == "visible" {
            acc.launch_mode = req.launch_mode;
        }
        acc.target_fps = req.target_fps.clamp(10, 60);
        acc.game_speed = req.game_speed.clamp(1.0, 4.0);
    }
    let _ = mgr.save_current();
    ok(json!({"ok": true}))
}

fn handle_clear_warn(mgr: &Arc<AppManager>, body: &[u8]) -> (u16, String) {
    #[derive(Deserialize, Default)]
    struct Req { #[serde(default)] ids: Vec<String> }
    let req = serde_json::from_slice::<Req>(body).unwrap_or_default();
    mgr.clear_warnings(&req.ids);
    ok(json!({"ok": true}))
}

fn handle_reset_daily(mgr: &Arc<AppManager>, body: &[u8]) -> (u16, String) {
    #[derive(Deserialize, Default)]
    struct Req { #[serde(default)] ids: Vec<String> }
    let req = serde_json::from_slice::<Req>(body).unwrap_or_default();
    mgr.reset_daily(&req.ids);
    ok(json!({"ok": true}))
}

fn handle_batch_start(mgr: &Arc<AppManager>, body: &[u8]) -> (u16, String) {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Req {
        #[serde(default)]
        mode: String,
        #[serde(default = "def_thr")]
        max_threads: usize,
        #[serde(default = "def_from")]
        from_idx: usize,
        #[serde(default)]
        to_idx: usize,
    }
    fn def_thr() -> usize { 5 }
    fn def_from() -> usize { 1 }
    let Ok(req) = serde_json::from_slice::<Req>(body) else { return bad("Tham số cuốn chiếu không hợp lệ"); };
    mgr.start_batch(&req.mode, req.max_threads, req.from_idx, req.to_idx);
    ok(json!({"ok": true}))
}

fn handle_import_proxies(mgr: &Arc<AppManager>, body: &[u8]) -> (u16, String) {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Req {
        text: String,
        #[serde(default)]
        default_scheme: String,
    }
    let Ok(req) = serde_json::from_slice::<Req>(body) else { return bad("Payload proxy lỗi"); };
    let scheme = if req.default_scheme.eq_ignore_ascii_case("socks5") { "socks5" } else { "http" };
    let mut added = 0usize;
    let mut bad_lines = 0usize;
    if let Ok(mut g) = mgr.inner.lock() {
        for line in req.text.lines() {
            let t = line.trim();
            if t.is_empty() { continue; }
            match normalize_proxy_with_scheme(t, scheme) {
                Ok(norm) if !norm.is_empty() => {
                    if g.data.proxies.iter().any(|p| p.raw == norm) {
                        continue;
                    }
                    g.seq_counter = g.seq_counter.saturating_add(1);
                    let seq = g.seq_counter;
                    g.data.proxies.push(ProxyEntry {
                        id: format!("px_{}", seq),
                        raw: norm,
                        live: true,
                        checked: false,
                        ping_ms: -1,
                        note: String::new(),
                    });
                    added += 1;
                }
                _ => bad_lines += 1,
            }
        }
    }
    let _ = mgr.save_current();
    mgr.push_log(format!("[PROXY] Đã thêm {} proxy (lỗi {} dòng)", added, bad_lines));
    ok(json!({"ok": true, "added": added, "badLines": bad_lines}))
}

fn handle_delete_proxies(mgr: &Arc<AppManager>, body: &[u8]) -> (u16, String) {
    #[derive(Deserialize)]
    struct Req { ids: Vec<String> }
    let Ok(req) = serde_json::from_slice::<Req>(body) else { return bad("Payload lỗi"); };
    if let Ok(mut g) = mgr.inner.lock() {
        if req.ids.is_empty() {
            g.data.proxies.clear();
        } else {
            g.data.proxies.retain(|p| !req.ids.contains(&p.id));
        }
    }
    let _ = mgr.save_current();
    ok(json!({"ok": true}))
}

fn handle_delete_die_proxies(mgr: &Arc<AppManager>) -> (u16, String) {
    let mut removed = 0usize;
    if let Ok(mut g) = mgr.inner.lock() {
        let before = g.data.proxies.len();
        g.data.proxies.retain(|p| p.live || !p.checked);
        removed = before.saturating_sub(g.data.proxies.len());
    }
    let _ = mgr.save_current();
    mgr.push_log(format!("[PROXY] Đã xóa {} proxy DIE", removed));
    ok(json!({"ok": true, "removed": removed}))
}

fn handle_assign_proxies(mgr: &Arc<AppManager>, body: &[u8]) -> (u16, String) {
    #[derive(Deserialize, Default)]
    #[serde(rename_all = "camelCase")]
    struct Req {
        #[serde(default)]
        ids: Vec<String>,
        #[serde(default)]
        max_per_proxy: usize,
        #[serde(default)]
        overwrite: bool,
    }
    let req = serde_json::from_slice::<Req>(body).unwrap_or_default();
    let mut assigned = 0usize;
    if let Ok(mut g) = mgr.inner.lock() {
        let pool = g.data.proxies.clone();
        let mut used: Vec<String> = g
            .data
            .accounts
            .iter()
            .filter(|a| !req.overwrite && !a.proxy_spec.is_empty())
            .map(|a| a.proxy_spec.clone())
            .collect();
        for acc in g.data.accounts.iter_mut() {
            if !req.ids.is_empty() && !req.ids.contains(&acc.id) {
                continue;
            }
            if !req.overwrite && !acc.proxy_spec.trim().is_empty() {
                continue;
            }
            if let Some(p) = allocate_from_pool_capped(&pool, &used, req.max_per_proxy) {
                acc.proxy_spec = p.clone();
                used.push(p);
                assigned += 1;
            }
        }
    }
    let _ = mgr.save_current();
    mgr.push_log(format!("[PROXY] Đã phân bổ proxy Live cho {} tài khoản", assigned));
    ok(json!({"ok": true, "assigned": assigned}))
}

fn csv_esc(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn ok(v: Value) -> (u16, String) { (200, v.to_string()) }
fn bad(msg: &str) -> (u16, String) { (400, json!({"ok": false, "err": msg}).to_string()) }

fn handle_check_captcha(mgr: &Arc<AppManager>, body: &[u8]) -> (u16, String) {
    #[derive(Deserialize, Default)]
    #[serde(rename_all = "camelCase")]
    struct Req {
        #[serde(default)]
        url: String,
        #[serde(default)]
        api_key: String,
    }
    let req = serde_json::from_slice::<Req>(body).unwrap_or_default();
    let res = mgr.check_captcha_key(&req.url, &req.api_key);
    ok(json!({
        "ok": true,
        "alive": res.alive,
        "status": res.status,
        "message": res.message,
        "detail": res.detail,
        "latencyMs": res.latency_ms,
        "protocol": res.protocol
    }))
}
