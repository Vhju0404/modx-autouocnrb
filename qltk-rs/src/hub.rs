//! `127.0.0.1:20344` NDJSON TCP Hub handling both `nro-nrb-swarm` daemon control and per-account `ModIpc`.

use std::sync::Arc;

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

use crate::manager::AppManager;
use crate::model::now_unix_ms;

pub async fn run_hub(mgr: Arc<AppManager>) {
    let addr = format!("127.0.0.1:{}", mgr.hub_port);
    let Ok(ln) = TcpListener::bind(&addr).await else {
        mgr.push_log(format!("[HUB] Không bind được {}", addr));
        return;
    };
    mgr.push_log(format!("[HUB] Lắng nghe IPC tại {}", addr));
    while let Ok((sock, _)) = ln.accept().await {
        let m = Arc::clone(&mgr);
        tokio::spawn(handle_conn(m, sock));
    }
}

async fn handle_conn(mgr: Arc<AppManager>, sock: TcpStream) {
    let _ = sock.set_nodelay(true);
    let (rd, mut wr) = sock.into_split();
    let (tx, mut rx) = mpsc::channel::<String>(256);

    let writer = tokio::spawn(async move {
        while let Some(line) = rx.recv().await {
            if wr.write_all(line.as_bytes()).await.is_err() { break; }
            if wr.write_all(b"\n").await.is_err() { break; }
            if wr.flush().await.is_err() { break; }
        }
    });

    let mut lines = BufReader::new(rd).lines();
    let mut is_daemon = false;
    let mut bound_acc_id: Option<String> = None;

    while let Ok(Some(line)) = lines.next_line().await {
        if line.len() > 131_072 || line.trim().is_empty() {
            continue;
        }
        let Ok(val) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        let msg_type = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
        match msg_type {
            "daemon_hello" => {
                is_daemon = true;
                let pid = val.get("pid").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                if let Ok(mut g) = mgr.inner.lock() {
                    g.daemon_tx = Some(tx.clone());
                    if pid > 0 { g.daemon_pid = pid; }
                }
                mgr.push_log(format!("[HUB] Engine ẩn nro-nrb-swarm đã kết nối (PID {})", pid));
            }
            "session_exit" => handle_session_exit(&mgr, &val),
            "hello" => {
                let aid = val.get("accountId").and_then(|v| v.as_str()).unwrap_or("").to_string();
                if !aid.is_empty() {
                    bound_acc_id = Some(aid.clone());
                    if let Ok(mut g) = mgr.inner.lock() {
                        g.ipc_txs.insert(aid.clone(), tx.clone());
                        if let Some(s) = g.runtime.get_mut(&aid) {
                            // Never flip a manually stopped account back to running.
                            if s.desired_run {
                                s.status = "running".into();
                                s.last_seen_ms = now_unix_ms();
                            }
                        }
                    }
                }
            }
            "state" => handle_state(&mgr, &val),
            "captcha" => {
                let aid = val.get("accountId").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let img = val
                    .get("imageBase64")
                    .or_else(|| val.get("image_base64"))
                    .or_else(|| val.get("image"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let ch = val.get("challenge").and_then(|v| v.as_str()).unwrap_or("").to_string();
                if !aid.is_empty() && !img.is_empty() {
                    mgr.handle_captcha(&aid, img, ch);
                }
            }
            "nrb_progress" => handle_nrb_progress(&mgr, &val),
            "nrb_done" => handle_nrb_done(&mgr, &val),
            "nrb_error" => handle_nrb_error(&mgr, &val),
            "nrb_intrinsic" => {
                let aid = val.get("accountId").and_then(|v| v.as_str()).unwrap_or("");
                let info = val.get("info").and_then(|v| v.as_str()).unwrap_or("");
                let is_reroll = val.get("isReroll").and_then(|v| v.as_bool()).unwrap_or(false);
                mgr.record_intrinsic(aid, info, is_reroll);
            }
            "nrb_pet" => {
                let aid = val.get("accountId").and_then(|v| v.as_str()).unwrap_or("");
                let skills: Vec<i16> = val
                    .get("skills")
                    .and_then(|v| v.as_array())
                    .map(|arr| arr.iter().filter_map(|x| x.as_i64().map(|n| n as i16)).collect())
                    .unwrap_or_default();
                if let Ok(mut g) = mgr.inner.lock() {
                    if let Some(s) = g.runtime.get_mut(aid) {
                        s.pet_skills = skills;
                    }
                }
            }
            "nrb_menu_dump" => {
                let aid = val.get("accountId").and_then(|v| v.as_str()).unwrap_or("");
                let dump = val.to_string();
                mgr.push_log(format!("[MENU_DUMP][{}] {}", aid, dump));
                if let Ok(mut g) = mgr.inner.lock() {
                    if let Some(s) = g.runtime.get_mut(aid) {
                        s.last_menu_dump = dump;
                    }
                }
            }
            "event" => {
                let code = val.get("code").and_then(|v| v.as_str()).unwrap_or("");
                let detail = val.get("detail").and_then(|v| v.as_str()).unwrap_or("");
                let aid = val.get("accountId").and_then(|v| v.as_str()).unwrap_or("").to_string();
                if !aid.is_empty() {
                    match code {
                        "NRB_EXIT_READY" => {
                            let auto_close = mgr
                                .inner
                                .lock()
                                .map(|g| g.data.settings.auto_close_on_done)
                                .unwrap_or(false);
                            if auto_close {
                                let m = Arc::clone(&mgr);
                                tokio::task::spawn_blocking(move || m.stop_account(&aid));
                            }
                        }
                        "FATAL_ERROR" => {
                            if let Ok(mut g) = mgr.inner.lock() {
                                if let Some(s) = g.runtime.get_mut(&aid) {
                                    s.status = "error".into();
                                    s.is_error = true;
                                    s.in_game = false;
                                    s.reason = format!("Lỗi đăng nhập: {}", detail);
                                }
                            }
                            mgr.push_log(format!("[AUTH][{}] {}", aid, detail));
                        }
                        "MAINTENANCE" => {
                            if let Ok(mut g) = mgr.inner.lock() {
                                if let Some(s) = g.runtime.get_mut(&aid) {
                                    s.in_game = false;
                                    s.reason = format!("Bảo trì: {}", detail);
                                }
                            }
                            mgr.push_log(format!("[MAINT][{}] {}", aid, detail));
                        }
                        "DISCONNECTED" => {
                            mgr.clear_captcha_state(&aid);
                            if let Ok(mut g) = mgr.inner.lock() {
                                if let Some(s) = g.runtime.get_mut(&aid) {
                                    s.in_game = false;
                                    if matches!(s.status.as_str(), "starting" | "running") {
                                        s.reason = format!("Mất kết nối ({}) — đang kết nối lại", detail);
                                    }
                                }
                            }
                        }
                        "CAPTCHA_DONE" => mgr.handle_captcha_result(&aid, "ok"),
                        "CAPTCHA_WRONG" => mgr.handle_captcha_result(&aid, "wrong"),
                        "CAPTCHA_MANUAL" => mgr.handle_captcha_result(&aid, "manual"),
                        _ => {}
                    }
                }
            }
            "log" => {
                let aid = val.get("accountId").and_then(|v| v.as_str()).unwrap_or("");
                let msg = val.get("msg").and_then(|v| v.as_str()).unwrap_or("");
                if !msg.is_empty() {
                    mgr.push_log(format!("[{}] {}", aid, msg));
                }
            }
            _ => {}
        }
    }

    // Cleanup on EOF/crash so accounts NEVER stay stuck in fake "running".
    if is_daemon {
        if let Ok(mut g) = mgr.inner.lock() {
            g.daemon_tx = None;
            g.daemon_pid = 0;
            for s in g.runtime.values_mut() {
                if s.active_mode != "visible" && matches!(s.status.as_str(), "starting" | "running") {
                    s.desired_run = false;
                    s.status = "stopped".into();
                    s.in_game = false;
                    s.reason = "Engine ẩn ngắt kết nối".into();
                }
            }
        }
        mgr.push_log("[HUB] Engine ẩn nro-nrb-swarm đã ngắt kết nối".into());
    } else if let Some(aid) = bound_acc_id {
        mgr.clear_captcha_state(&aid);
        if let Ok(mut g) = mgr.inner.lock() {
            g.ipc_txs.remove(&aid);
            if let Some(s) = g.runtime.get_mut(&aid) {
                if s.active_mode == "visible" && matches!(s.status.as_str(), "starting" | "running") {
                    s.desired_run = false;
                    s.status = "stopped".into();
                    s.in_game = false;
                    s.reason = "Tab game đã đóng".into();
                }
            }
        }
    }

    drop(tx);
    let _ = writer.await;
}

fn handle_session_exit(mgr: &Arc<AppManager>, val: &Value) {
    let aid = val.get("accountId").and_then(|v| v.as_str()).unwrap_or("");
    if !aid.is_empty() {
        mgr.clear_captcha_state(aid);
    }
    let gen = val.get("sessionGen").and_then(|v| v.as_u64()).unwrap_or(0);
    let kind = val.get("kind").and_then(|v| v.as_str()).unwrap_or("stopped");
    let detail = val.get("detail").and_then(|v| v.as_str()).unwrap_or("");
    if let Ok(mut g) = mgr.inner.lock() {
        if let Some(s) = g.runtime.get_mut(aid) {
            if gen != 0 && s.session_gen != gen {
                return; // stale exit event from superseded generation
            }
            s.desired_run = false;
            s.in_game = false;
            if matches!(s.status.as_str(), "done") {
                return;
            }
            if kind == "fatal_auth" || kind == "error" {
                s.status = "error".into();
                s.is_error = true;
            } else {
                s.status = "stopped".into();
            }
            if !detail.is_empty() {
                s.reason = detail.to_string();
            }
        }
    }
}

fn handle_state(mgr: &Arc<AppManager>, val: &Value) {
    let aid = val.get("accountId").and_then(|v| v.as_str()).unwrap_or("");
    if aid.is_empty() { return; }
    if let Ok(mut g) = mgr.inner.lock() {
        if let Some(s) = g.runtime.get_mut(aid) {
            if !s.desired_run && matches!(s.status.as_str(), "stopped" | "done" | "error") {
                return;
            }
            s.last_seen_ms = now_unix_ms();
            s.in_game = val.get("inGame").and_then(|v| v.as_bool()).unwrap_or(false);
            let hud_st = val.get("status").and_then(|v| v.as_str()).unwrap_or("").trim();
            if s.in_game {
                s.char_name = val.get("charName").and_then(|v| v.as_str()).unwrap_or("").to_string();
                s.map_id = val.get("mapId").and_then(|v| v.as_i64()).unwrap_or(-1) as i32;
                s.map_name = val.get("mapName").and_then(|v| v.as_str()).unwrap_or("").to_string();
                s.zone_id = val.get("zoneId").and_then(|v| v.as_i64()).unwrap_or(-1) as i8;
                s.power = val.get("power").and_then(|v| v.as_i64()).unwrap_or(0);
                if s.nrb_state.is_empty() && !hud_st.is_empty() {
                    s.reason = hud_st.to_string();
                }
            } else {
                s.char_name.clear();
                s.map_id = -1;
                s.map_name.clear();
                s.zone_id = -1;
                if !hud_st.is_empty() && !matches!(s.status.as_str(), "done" | "error") {
                    s.reason = hud_st.to_string();
                }
            }
            if s.desired_run && s.status == "starting" {
                s.status = "running".into();
            }
        }
    }
}

fn handle_nrb_progress(mgr: &Arc<AppManager>, val: &Value) {
    let aid = val.get("accountId").and_then(|v| v.as_str()).unwrap_or("");
    let intr = val.get("intrinsic").and_then(|v| v.as_str()).unwrap_or("").trim();
    let last_wish_num = val.get("lastWishNum").and_then(|v| v.as_u64()).unwrap_or(0) as u8;
    if !intr.is_empty() {
        mgr.record_intrinsic(aid, intr, last_wish_num == 2);
    }
    let mut need_save = false;
    let mut wish_incremented: Option<String> = None;
    if let Ok(mut g) = mgr.inner.lock() {
        let mut live_intr = intr.to_string();
        if let Some(s) = g.runtime.get_mut(aid) {
            s.nrb_state = val.get("state").and_then(|v| v.as_str()).unwrap_or("").to_string();
            s.reason = val.get("reason").and_then(|v| v.as_str()).unwrap_or("").to_string();
            s.is_error = val.get("isError").and_then(|v| v.as_bool()).unwrap_or(false);
            s.pouch_qty = val.get("pouchQty").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            s.free_slots = val.get("freeSlots").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            s.session_wishes = val.get("sessionWishes").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            if !intr.is_empty() {
                s.intrinsic = intr.to_string();
            } else if !s.intrinsic.is_empty() {
                live_intr = s.intrinsic.clone();
            }
        }
        if let Some(acc) = g.data.accounts.iter_mut().find(|a| a.id == aid) {
            if live_intr.is_empty() && !acc.last_intrinsic.is_empty() {
                live_intr = acc.last_intrinsic.clone();
            }
            let daily = val.get("dailyWishes").and_then(|v| v.as_u64()).unwrap_or(acc.nrb.daily_wishes as u64) as u32;
            let total = val.get("totalWishes").and_then(|v| v.as_u64()).unwrap_or(acc.nrb.total_wishes as u64) as u32;
            let w6 = val.get("wish6Done").and_then(|v| v.as_bool()).unwrap_or(acc.nrb.wish6_done);
            let next_cd = val.get("nextWishAtMs").and_then(|v| v.as_i64()).unwrap_or(acc.nrb.next_wish_at_ms);
            if daily != acc.nrb.daily_wishes
                || total != acc.nrb.total_wishes
                || w6 != acc.nrb.wish6_done
                || next_cd != acc.nrb.next_wish_at_ms
            {
                if total > acc.nrb.total_wishes {
                    let is_intr_wish = last_wish_num == 2 || (last_wish_num == 0 && acc.nrb.wish_mode == 2);
                    let detail = if is_intr_wish && !live_intr.is_empty() {
                        format!("Ước lượt #{} (hôm nay: {}) · Nội tại: {}", total, daily, live_intr)
                    } else {
                        format!("Ước lượt #{} (hôm nay: {})", total, daily)
                    };
                    wish_incremented = Some(detail);
                }
                acc.nrb.daily_wishes = daily;
                acc.nrb.total_wishes = total;
                acc.nrb.wish6_done = w6;
                acc.nrb.next_wish_at_ms = next_cd;
                need_save = true;
            }
        }
    }
    if let Some(detail) = wish_incremented {
        mgr.record_history(aid, "WISH", &detail);
    }
    if need_save {
        let _ = mgr.save_current();
    }
}

fn handle_nrb_done(mgr: &Arc<AppManager>, val: &Value) {
    let aid = val.get("accountId").and_then(|v| v.as_str()).unwrap_or("");
    let reason = val.get("reason").and_then(|v| v.as_str()).unwrap_or("Hoàn tất");
    let intr = val.get("intrinsic").and_then(|v| v.as_str()).unwrap_or("").trim();
    if !intr.is_empty() {
        mgr.record_intrinsic(aid, intr, false);
    }
    if let Ok(mut g) = mgr.inner.lock() {
        if let Some(s) = g.runtime.get_mut(aid) {
            s.status = "done".into();
            s.is_error = false;
            s.nrb_state = "DONE".into();
            s.reason = reason.to_string();
        }
    }
    mgr.record_history(aid, "DONE", reason);
    let _ = mgr.save_current();
    mgr.push_log(format!("[DONE][{}] {}", aid, reason));
}

fn handle_nrb_error(mgr: &Arc<AppManager>, val: &Value) {
    let aid = val.get("accountId").and_then(|v| v.as_str()).unwrap_or("");
    let code = val.get("code").and_then(|v| v.as_str()).unwrap_or("ERR");
    let reason = val.get("reason").and_then(|v| v.as_str()).unwrap_or("Lỗi");
    if let Ok(mut g) = mgr.inner.lock() {
        if let Some(s) = g.runtime.get_mut(aid) {
            s.status = "error".into();
            s.is_error = true;
            s.nrb_state = "ERROR".into();
            s.reason = format!("[{}] {}", code, reason);
        }
    }
    mgr.record_history(aid, "ERROR", &format!("[{}] {}", code, reason));
    mgr.push_log(format!("[ERR][{}] {} - {}", aid, code, reason));
}
