//! Central supervisor owning accounts, runtime slots, batch state, history, logs, and system metrics.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use nro_state::ServerList;
use tokio::sync::mpsc;

use crate::batch::BatchRuntime;
use crate::captcha_ops::CaptchaGate;
use crate::items::{load_item_catalog, ItemCatalogEntry};
use crate::model::{
    current_date_ymd, format_vn_hms, format_vn_ymdhms, mask_proxy, BatchSnapshot, PersistedState,
    ProxyView, RuntimeAccountView, RuntimeSlot, WishHistoryEntry,
};
use crate::proxy::proxy_scheme_label;
use crate::store::StateStore;
use crate::win32::{
    arrange_client_grid, process_working_set_kb, self_working_set_kb, trim_working_sets,
};

const MAX_LOGS: usize = 350;
const MAX_HISTORY: usize = 500;

pub struct ManagerInner {
    pub data: PersistedState,
    pub runtime: HashMap<String, RuntimeSlot>,
    pub logs: VecDeque<String>,
    pub daemon_tx: Option<mpsc::Sender<String>>,
    pub daemon_pid: u32,
    pub ipc_txs: HashMap<String, mpsc::Sender<String>>,
    pub seq_counter: u64,
    pub batch: BatchRuntime,
}

pub struct AppManager {
    pub base_dir: PathBuf,
    pub hub_port: u16,
    pub http_port: u16,
    pub store: StateStore,
    pub items: Vec<ItemCatalogEntry>,
    pub captcha_gate: CaptchaGate,
    pub inner: Mutex<ManagerInner>,
}

impl AppManager {
    pub fn new(base_dir: PathBuf, hub_port: u16, http_port: u16) -> Arc<Self> {
        let store = StateStore::open(&base_dir);
        let data = store.load();
        let items = load_item_catalog(&base_dir);
        let mut runtime = HashMap::new();
        let mut max_seq: u64 = 1;
        for acc in &data.accounts {
            runtime.insert(acc.id.clone(), RuntimeSlot::idle());
            if let Some(n) = extract_id_seq(&acc.id) {
                max_seq = max_seq.max(n);
            }
        }
        for px in &data.proxies {
            if let Some(n) = extract_id_seq(&px.id) {
                max_seq = max_seq.max(n);
            }
        }
        let default_threads = data.settings.max_threads.clamp(1, 200);
        let default_mode = data.settings.default_mode.clone();
        Arc::new(Self {
            base_dir,
            hub_port,
            http_port,
            store,
            items,
            captcha_gate: CaptchaGate::default(),
            inner: Mutex::new(ManagerInner {
                data,
                runtime,
                logs: VecDeque::with_capacity(64),
                daemon_tx: None,
                daemon_pid: 0,
                ipc_txs: HashMap::new(),
                seq_counter: max_seq,
                batch: BatchRuntime {
                    max_threads: default_threads,
                    mode: default_mode,
                    ..Default::default()
                },
            }),
        })
    }

    pub fn push_log(&self, line: String) {
        let stamped = format!("[{}] {}", format_vn_hms(), line);
        if let Ok(mut g) = self.inner.lock() {
            if g.logs.len() >= MAX_LOGS {
                g.logs.pop_front();
            }
            g.logs.push_back(stamped);
        }
    }

    pub fn clear_logs(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.logs.clear();
        }
    }

    pub fn record_history(&self, account_id: &str, status: &str, detail: &str) {
        let mut need_save = false;
        if let Ok(mut g) = self.inner.lock() {
            if let Some(acc) = g.data.accounts.iter().find(|a| a.id == account_id) {
                let sv = server_name_for(acc.server_index);
                let entry = WishHistoryEntry {
                    time: format_vn_ymdhms(),
                    account: acc.username.clone(),
                    server_name: sv,
                    wish_mode: acc.nrb.wish_mode,
                    status: status.to_string(),
                    detail: detail.to_string(),
                };
                g.data.history.insert(0, entry);
                if g.data.history.len() > MAX_HISTORY {
                    g.data.history.truncate(MAX_HISTORY);
                }
                need_save = true;
            }
        }
        if need_save {
            let _ = self.save_current();
        }
    }

    pub fn record_intrinsic(&self, account_id: &str, raw_info: &str, is_reroll: bool) {
        let info = raw_info.trim();
        if account_id.is_empty() || info.is_empty() {
            return;
        }
        let mut need_save = false;
        let mut log_line: Option<String> = None;
        if let Ok(mut g) = self.inner.lock() {
            if let Some(s) = g.runtime.get_mut(account_id) {
                s.intrinsic = info.to_string();
            }
            if let Some(acc) = g.data.accounts.iter_mut().find(|a| a.id == account_id) {
                if acc.last_intrinsic != info {
                    let prev = acc.last_intrinsic.clone();
                    acc.last_intrinsic = info.to_string();
                    need_save = true;
                    log_line = Some(if !prev.is_empty() {
                        format!("[NỘI TẠI MỚI][{}] {} -> {}", acc.username, prev, info)
                    } else if is_reroll {
                        format!("[NỘI TẠI MỚI][{}] {}", acc.username, info)
                    } else {
                        format!("[NỘI TẠI][{}] {}", acc.username, info)
                    });
                }
            }
        }
        if need_save {
            let _ = self.save_current();
        }
        if let Some(line) = log_line {
            self.push_log(line);
        }
    }

    pub fn save_current(&self) -> Result<(), String> {
        let snap = {
            let g = self.inner.lock().map_err(|_| "lock poisoned".to_string())?;
            g.data.clone()
        };
        self.store.save(&snap)
    }

    pub fn snapshot_accounts(&self) -> Vec<RuntimeAccountView> {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.data
            .accounts
            .iter()
            .map(|a| {
                let r = g.runtime.get(&a.id).cloned().unwrap_or_else(RuntimeSlot::idle);
                RuntimeAccountView {
                    id: a.id.clone(),
                    username: a.username.clone(),
                    server_index: a.server_index,
                    server_name: server_name_for(a.server_index),
                    note: a.note.clone(),
                    proxy_masked: mask_proxy(&a.proxy_spec),
                    has_proxy: !a.proxy_spec.trim().is_empty(),
                    target_fps: a.target_fps,
                    game_speed: a.game_speed,
                    launch_mode: a.launch_mode.clone(),
                    status: r.status,
                    desired_run: r.desired_run,
                    active_mode: r.active_mode,
                    in_game: r.in_game,
                    char_name: r.char_name,
                    map_id: r.map_id,
                    map_name: r.map_name,
                    zone_id: r.zone_id,
                    power: r.power,
                    nrb_state: r.nrb_state,
                    reason: r.reason,
                    is_error: r.is_error,
                    pouch_qty: r.pouch_qty,
                    free_slots: r.free_slots,
                    session_wishes: r.session_wishes,
                    daily_wishes: a.nrb.daily_wishes,
                    total_wishes: a.nrb.total_wishes,
                    wish6_done: a.nrb.wish6_done,
                    next_wish_at_ms: a.nrb.next_wish_at_ms,
                    intrinsic: if !r.intrinsic.is_empty() { r.intrinsic } else { a.last_intrinsic.clone() },
                    pet_skills: r.pet_skills,
                    nrb: a.nrb.clone(),
                }
            })
            .collect()
    }

    pub fn snapshot_proxies(&self) -> Vec<ProxyView> {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.data
            .proxies
            .iter()
            .map(|p| {
                let assigned = g.data.accounts.iter().filter(|a| a.proxy_spec == p.raw).count();
                ProxyView {
                    id: p.id.clone(),
                    scheme: proxy_scheme_label(&p.raw),
                    masked: mask_proxy(&p.raw),
                    raw: p.raw.clone(),
                    live: p.live,
                    checked: p.checked,
                    ping_ms: p.ping_ms,
                    assigned_count: assigned,
                    note: p.note.clone(),
                }
            })
            .collect()
    }

    pub fn snapshot_batch(&self) -> BatchSnapshot {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let active = g
            .runtime
            .values()
            .filter(|r| matches!(r.status.as_str(), "starting" | "running"))
            .count();
        g.batch.snapshot(active)
    }

    pub fn start_batch(&self, mode: &str, max_threads: usize, from_idx: usize, to_idx: usize) {
        let clean_mode = if mode == "visible" { "visible" } else { "hidden" };
        let cap = max_threads.clamp(1, 200);
        let from = from_idx.max(1);
        if let Ok(mut g) = self.inner.lock() {
            g.batch.running = true;
            g.batch.mode = clean_mode.into();
            g.batch.max_threads = cap;
            g.batch.from_idx = from;
            g.batch.to_idx = to_idx;
            g.batch.last_launch_ms = 0;
            g.batch.status_text = format!("Đang khởi chạy cuốn chiếu ({} luồng)...", cap);
            g.data.settings.max_threads = cap;
        }
        let _ = self.save_current();
        self.push_log(format!(
            "[BATCH] Bật cuốn chiếu ({}) · {} luồng · dải #{}..#{}",
            clean_mode, cap, from, to_idx
        ));
    }

    pub fn stop_batch(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.batch.running = false;
            g.batch.status_text = "Đã tắt tự mở thêm".into();
        }
        self.push_log("[BATCH] Đã tắt chế độ chạy cuốn chiếu".into());
    }

    pub fn clear_warnings(&self, ids: &[String]) {
        if let Ok(mut g) = self.inner.lock() {
            for (aid, slot) in g.runtime.iter_mut() {
                if !ids.is_empty() && !ids.contains(aid) {
                    continue;
                }
                if matches!(slot.status.as_str(), "error" | "done") {
                    slot.status = "stopped".into();
                    slot.is_error = false;
                    slot.nrb_state.clear();
                    slot.reason = "Đã xóa cờ — sẵn sàng chạy lại".into();
                }
            }
        }
    }

    pub fn reset_daily(&self, ids: &[String]) {
        let today = current_date_ymd();
        if let Ok(mut g) = self.inner.lock() {
            let inner = &mut *g;
            for acc in inner.data.accounts.iter_mut() {
                if !ids.is_empty() && !ids.contains(&acc.id) {
                    continue;
                }
                acc.nrb.daily_wishes = 0;
                acc.nrb.next_wish_at_ms = 0;
                acc.nrb.daily_date = today.clone();
                if let Some(slot) = inner.runtime.get_mut(&acc.id) {
                    if matches!(slot.status.as_str(), "error" | "done") {
                        slot.status = "stopped".into();
                        slot.is_error = false;
                        slot.reason = "Đã reset bộ đếm ngày".into();
                    }
                }
            }
        }
        let _ = self.save_current();
        self.push_log("[QLTK] Đã reset bộ đếm lượt ước ngày & cooldown".into());
    }

    fn collect_child_pids(&self) -> Vec<u32> {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut pids = Vec::new();
        if g.daemon_pid > 0 {
            pids.push(g.daemon_pid);
        }
        for s in g.runtime.values() {
            if s.child_pid > 0 {
                pids.push(s.child_pid);
            }
        }
        pids
    }

    pub fn total_ram_mb(&self) -> u32 {
        let mut kb = self_working_set_kb();
        for pid in self.collect_child_pids() {
            kb = kb.saturating_add(process_working_set_kb(pid));
        }
        ((kb + 512) / 1024) as u32
    }

    pub fn trim_ram(&self) -> (u32, u32) {
        let before = self.total_ram_mb();
        let pids = self.collect_child_pids();
        trim_working_sets(&pids);
        let after = self.total_ram_mb();
        self.push_log(format!("[SYS] Đã dọn RAM: {} MB -> {} MB", before, after));
        (before, after)
    }

    pub fn arrange_windows(&self) -> usize {
        let (pids, w, h) = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let pids: Vec<u32> = g.runtime.values().filter(|s| s.child_pid > 0).map(|s| s.child_pid).collect();
            (pids, g.data.settings.tab_width, g.data.settings.tab_height)
        };
        let count = arrange_client_grid(&pids, w, h);
        self.push_log(format!("[SYS] Đã xếp gọn {} cửa sổ game hiện", count));
        count
    }
}

pub fn server_name_for(server_index: i32) -> String {
    if server_index >= 0 && (server_index as usize) < ServerList::len() {
        nro_state::SERVERS[server_index as usize].name.to_string()
    } else {
        format!("SV{}", server_index + 1)
    }
}

fn extract_id_seq(id: &str) -> Option<u64> {
    id.split('_').nth(1).and_then(|s| s.parse::<u64>().ok())
}
