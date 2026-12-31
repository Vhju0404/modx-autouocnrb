//! REST API routes for `ModX_HTeam_AutoUocNRB.exe`.

use std::sync::Arc;

use nrb_plugin::{NrbConfig, INTRINSIC_CATALOG, PET_SKILL_3_CHOICES, PET_SKILL_4_CHOICES};
use nro_state::SERVERS;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::http_api_extra::dispatch_extra_api;
use crate::items::search_items;
use crate::manager::AppManager;
use crate::model::{current_date_ymd, AccountEntry, GlobalSettings, ProxyEntry, RuntimeSlot};
use crate::proxy::{allocate_from_pool, normalize_proxy_spec};

pub fn dispatch_api(
    mgr: &Arc<AppManager>,
    method: &str,
    path: &str,
    query: &str,
    body: &[u8],
) -> (u16, String) {
    if let Some(res) = dispatch_extra_api(mgr, method, path, body) {
        return res;
    }
    match (method, path) {
        ("GET", "/api/state") => {
            let accounts = mgr.snapshot_accounts();
            let proxies = mgr.snapshot_proxies();
            let batch = mgr.snapshot_batch();
            let ram_mb = mgr.total_ram_mb();
            let (settings, default_nrb, logs, history) = {
                let g = mgr.inner.lock().unwrap_or_else(|e| e.into_inner());
                let logs: Vec<String> = g.logs.iter().cloned().collect();
                (
                    g.data.settings.clone(),
                    g.data.default_nrb.clone(),
                    logs,
                    g.data.history.clone(),
                )
            };
            ok(json!({
                "ok": true,
                "accounts": accounts,
                "proxies": proxies,
                "settings": settings,
                "defaultNrb": default_nrb,
                "logs": logs,
                "history": history,
                "batch": batch,
                "system": {
                    "ramMb": ram_mb,
                    "httpPort": mgr.http_port,
                    "hubPort": mgr.hub_port,
                    "today": current_date_ymd(),
                    "version": crate::updater::APP_VERSION
                }
            }))
        }
        ("GET", "/api/update/check") => match crate::updater::fetch_latest_release() {
            Ok(info) => {
                let has_update = crate::updater::is_newer_version(
                    crate::updater::APP_VERSION,
                    &info.latest_tag,
                );
                ok(json!({
                    "ok": true,
                    "currentVersion": crate::updater::APP_VERSION,
                    "latestTag": info.latest_tag,
                    "hasUpdate": has_update,
                    "downloadUrl": info.download_url,
                    "sizeMb": info.size_mb,
                    "notes": info.notes
                }))
            }
            Err(e) => ok(json!({
                "ok": false,
                "currentVersion": crate::updater::APP_VERSION,
                "error": e
            })),
        },
        ("GET", "/api/catalogs") => {
            let servers: Vec<Value> = SERVERS
                .iter()
                .enumerate()
                .map(|(i, s)| json!({"index": i, "id": s.id, "name": s.name}))
                .collect();
            let s3: Vec<Value> = PET_SKILL_3_CHOICES
                .iter()
                .map(|c| json!({"tplId": c.tpl_id, "label": c.label}))
                .collect();
            let s4: Vec<Value> = PET_SKILL_4_CHOICES
                .iter()
                .map(|c| json!({"tplId": c.tpl_id, "label": c.label}))
                .collect();
            let intrinsics: Vec<Value> = INTRINSIC_CATALOG
                .iter()
                .map(|c| json!({"key": c.key, "label": c.label, "planet": c.planet}))
                .collect();
            ok(json!({
                "ok": true,
                "servers": servers,
                "petSkill3": s3,
                "petSkill4": s4,
                "intrinsics": intrinsics
            }))
        }
        ("GET", "/api/items") => {
            let q = query_param(query, "q").unwrap_or_default();
            let hits = search_items(&mgr.items, &q, 60);
            ok(json!({"ok": true, "items": hits}))
        }
        ("POST", "/api/accounts/import") => handle_import_accounts(mgr, body),
        ("POST", "/api/accounts/delete") => handle_delete_accounts(mgr, body),
        ("POST", "/api/accounts/config") => handle_save_config(mgr, body),
        ("POST", "/api/proxies/save") => handle_save_proxies(mgr, body),
        ("POST", "/api/settings") => handle_save_settings(mgr, body),
        ("POST", "/api/run/start") => handle_run_start(mgr, body),
        ("POST", "/api/run/stop") => handle_run_stop(mgr, body),
        ("POST", "/api/run/stop_all") => {
            mgr.stop_all();
            ok(json!({"ok": true}))
        }
        ("POST", "/api/run/scan_intrinsic") => handle_scan_intrinsic(mgr, body),
        _ => (404, json!({"ok": false, "err": "unknown route"}).to_string()),
    }
}

fn handle_import_accounts(mgr: &Arc<AppManager>, body: &[u8]) -> (u16, String) {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Req {
        text: String,
        #[serde(default)]
        server_index: i32,
        #[serde(default)]
        launch_mode: String,
    }
    let Ok(req) = serde_json::from_slice::<Req>(body) else {
        return bad("Payload không hợp lệ");
    };
    let mut added = 0usize;
    let today = current_date_ymd();
    if let Ok(mut g) = mgr.inner.lock() {
        let def_nrb = g.data.default_nrb.clone();
        let def_mode = if req.launch_mode.is_empty() {
            g.data.settings.default_mode.clone()
        } else {
            req.launch_mode.clone()
        };
        for line in req.text.lines() {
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
                .unwrap_or(req.server_index)
                .clamp(0, (SERVERS.len() - 1) as i32);
            let proxy_raw = parts.get(3).map(|s| s.trim()).unwrap_or("");
            let proxy_spec = normalize_proxy_spec(proxy_raw).unwrap_or_default();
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
                launch_mode: def_mode.clone(),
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
    ok(json!({"ok": true, "added": added}))
}

fn handle_delete_accounts(mgr: &Arc<AppManager>, body: &[u8]) -> (u16, String) {
    #[derive(Deserialize)]
    struct Req { ids: Vec<String> }
    let Ok(req) = serde_json::from_slice::<Req>(body) else { return bad("Payload lỗi"); };
    for id in &req.ids {
        mgr.stop_account(id);
    }
    if let Ok(mut g) = mgr.inner.lock() {
        g.data.accounts.retain(|a| !req.ids.contains(&a.id));
        for id in &req.ids {
            g.runtime.remove(id);
        }
    }
    let _ = mgr.save_current();
    ok(json!({"ok": true}))
}

fn handle_save_config(mgr: &Arc<AppManager>, body: &[u8]) -> (u16, String) {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Req {
        ids: Vec<String>,
        nrb: NrbConfig,
        target_fps: i32,
        game_speed: f64,
        launch_mode: Option<String>,
        #[serde(default)]
        apply_proxy: bool,
        #[serde(default)]
        proxy_mode: String, // "pool" | "custom"
        #[serde(default)]
        custom_proxy: String,
    }
    let Ok(mut req) = serde_json::from_slice::<Req>(body) else {
        return bad("Cấu hình không hợp lệ");
    };
    req.nrb.normalize();
    let custom_norm = if req.apply_proxy && req.proxy_mode == "custom" {
        match normalize_proxy_spec(&req.custom_proxy) {
            Ok(p) => Some(p),
            Err(e) => return bad(&e),
        }
    } else {
        None
    };

    if let Ok(mut g) = mgr.inner.lock() {
        if req.ids.is_empty() {
            g.data.default_nrb = req.nrb.clone();
        } else {
            let pool = g.data.proxies.clone();
            let mut used: Vec<String> = g.data.accounts.iter().map(|a| a.proxy_spec.clone()).collect();
            for acc in g.data.accounts.iter_mut() {
                if !req.ids.contains(&acc.id) { continue; }
                let keep_daily = acc.nrb.daily_wishes;
                let keep_total = acc.nrb.total_wishes;
                let keep_w6 = acc.nrb.wish6_done;
                let keep_cd = acc.nrb.next_wish_at_ms;
                let keep_date = acc.nrb.daily_date.clone();
                acc.nrb = req.nrb.clone();
                acc.nrb.daily_wishes = keep_daily;
                acc.nrb.total_wishes = keep_total;
                acc.nrb.wish6_done = keep_w6;
                acc.nrb.next_wish_at_ms = keep_cd;
                acc.nrb.daily_date = keep_date;
                acc.target_fps = req.target_fps.clamp(10, 60);
                acc.game_speed = req.game_speed.clamp(1.0, 4.0);
                if let Some(ref m) = req.launch_mode {
                    if m == "hidden" || m == "visible" {
                        acc.launch_mode = m.clone();
                    }
                }
                if req.apply_proxy {
                    if let Some(ref p) = custom_norm {
                        acc.proxy_spec = p.clone();
                    } else if req.proxy_mode == "pool" {
                        if let Some(picked) = allocate_from_pool(&pool, &used) {
                            acc.proxy_spec = picked.clone();
                            used.push(picked);
                        }
                    }
                }
            }
        }
    }
    let _ = mgr.save_current();
    for id in &req.ids {
        mgr.push_live_config(id);
    }
    ok(json!({"ok": true}))
}

fn handle_save_proxies(mgr: &Arc<AppManager>, body: &[u8]) -> (u16, String) {
    #[derive(Deserialize)]
    struct Req { text: String }
    let Ok(req) = serde_json::from_slice::<Req>(body) else { return bad("Payload lỗi"); };
    let mut entries = Vec::new();
    let mut bad_lines = 0usize;
    for (i, line) in req.text.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() { continue; }
        match normalize_proxy_spec(t) {
            Ok(norm) => entries.push(ProxyEntry {
                id: format!("px_{}", i + 1),
                raw: norm,
                live: true,
                checked: false,
                ping_ms: -1,
                note: String::new(),
            }),
            Err(_) => bad_lines += 1,
        }
    }
    if let Ok(mut g) = mgr.inner.lock() {
        g.data.proxies = entries;
    }
    let _ = mgr.save_current();
    ok(json!({"ok": true, "badLines": bad_lines}))
}

fn handle_save_settings(mgr: &Arc<AppManager>, body: &[u8]) -> (u16, String) {
    let Ok(mut s) = serde_json::from_slice::<GlobalSettings>(body) else {
        return bad("Cài đặt chung không hợp lệ");
    };
    s.max_threads = s.max_threads.clamp(1, 200);
    s.stagger_ms = s.stagger_ms.clamp(100, 15_000);
    s.captcha_url = crate::captcha::effective_url(&s.captcha_url);
    s.captcha_api_key = s.captcha_api_key.trim().to_string();
    if let Ok(mut g) = mgr.inner.lock() {
        g.data.settings = s;
    }
    let _ = mgr.save_current();
    mgr.retry_pending_captchas();
    ok(json!({"ok": true}))
}

fn handle_run_start(mgr: &Arc<AppManager>, body: &[u8]) -> (u16, String) {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Req {
        ids: Vec<String>,
        #[serde(default)]
        mode: String,
    }
    let Ok(req) = serde_json::from_slice::<Req>(body) else { return bad("Payload lỗi"); };
    let mode_opt = if req.mode == "hidden" || req.mode == "visible" {
        Some(req.mode.as_str())
    } else {
        None
    };
    let mut started = 0usize;
    let mut errors = Vec::new();
    for id in &req.ids {
        match mgr.start_account(id, mode_opt) {
            Ok(()) => started += 1,
            Err(e) => errors.push(format!("{}: {}", id, e)),
        }
    }
    ok(json!({"ok": errors.is_empty(), "started": started, "errors": errors}))
}

fn handle_run_stop(mgr: &Arc<AppManager>, body: &[u8]) -> (u16, String) {
    #[derive(Deserialize)]
    struct Req { ids: Vec<String> }
    let Ok(req) = serde_json::from_slice::<Req>(body) else { return bad("Payload lỗi"); };
    for id in &req.ids {
        mgr.stop_account(id);
    }
    ok(json!({"ok": true}))
}

fn handle_scan_intrinsic(mgr: &Arc<AppManager>, body: &[u8]) -> (u16, String) {
    #[derive(Deserialize)]
    struct Req { id: String }
    let Ok(req) = serde_json::from_slice::<Req>(body) else { return bad("Payload lỗi"); };
    let tx_opt = mgr.inner.lock().ok().and_then(|g| g.ipc_txs.get(&req.id).cloned());
    if let Some(tx) = tx_opt {
        let _ = tx.try_send(json!({"type": "nrb_scan_intrinsic"}).to_string());
        ok(json!({"ok": true}))
    } else {
        bad("Tài khoản chưa chạy")
    }
}

fn ok(v: Value) -> (u16, String) { (200, v.to_string()) }
fn bad(msg: &str) -> (u16, String) { (400, json!({"ok": false, "err": msg}).to_string()) }

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(url_decode(v));
            }
        }
    }
    None
}

fn url_decode(s: &str) -> String {
    let mut out = Vec::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => { out.push(b' '); i += 1; }
            b'%' if i + 2 < b.len() => {
                if let (Some(h), Some(l)) = (hex_val(b[i + 1]), hex_val(b[i + 2])) {
                    out.push((h << 4) | l);
                    i += 3;
                } else {
                    out.push(b[i]); i += 1;
                }
            }
            c => { out.push(c); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
