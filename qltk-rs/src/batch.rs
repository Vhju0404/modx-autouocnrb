//! Rolling batch ("cuốn chiếu") scheduler for `ModX_HTeam_AutoUocNRB.exe`.

use std::sync::Arc;
use std::time::Duration;

use crate::manager::AppManager;
use crate::model::{now_unix_ms, BatchSnapshot};

#[derive(Debug, Clone)]
pub struct BatchRuntime {
    pub running: bool,
    pub mode: String, // "hidden" | "visible"
    pub max_threads: usize,
    pub from_idx: usize, // 1-based inclusive
    pub to_idx: usize,   // 0 = to end, else 1-based inclusive
    pub last_launch_ms: i64,
    pub status_text: String,
}

impl Default for BatchRuntime {
    fn default() -> Self {
        Self {
            running: false,
            mode: "hidden".to_string(),
            max_threads: 5,
            from_idx: 1,
            to_idx: 0,
            last_launch_ms: 0,
            status_text: "Đang nghỉ".to_string(),
        }
    }
}

impl BatchRuntime {
    pub fn snapshot(&self, active_count: usize) -> BatchSnapshot {
        BatchSnapshot {
            running: self.running,
            mode: self.mode.clone(),
            max_threads: self.max_threads,
            from_idx: self.from_idx,
            to_idx: self.to_idx,
            active_count,
            status_text: self.status_text.clone(),
        }
    }
}

/// Periodic async loop that keeps up to `max_threads` accounts running in the selected range,
/// rotating automatically as accounts hit `done` or non-retryable `error`.
pub async fn run_batch_scheduler(mgr: Arc<AppManager>) {
    let mut ticker = tokio::time::interval(Duration::from_millis(350));
    loop {
        ticker.tick().await;
        let next_launch: Option<(String, String)> = {
            let mut g = mgr.inner.lock().unwrap_or_else(|e| e.into_inner());
            if !g.batch.running {
                continue;
            }
            let total = g.data.accounts.len();
            if total == 0 {
                g.batch.running = false;
                g.batch.status_text = "Chưa có tài khoản".into();
                continue;
            }
            let start0 = g.batch.from_idx.saturating_sub(1).min(total.saturating_sub(1));
            let end_excl = if g.batch.to_idx == 0 { total } else { g.batch.to_idx.min(total) };
            let end_excl = end_excl.max(start0 + 1).min(total);

            let active_count = g
                .runtime
                .values()
                .filter(|r| matches!(r.status.as_str(), "starting" | "running"))
                .count();
            let cap = g.batch.max_threads.clamp(1, 200);
            let stagger = g.data.settings.stagger_ms.clamp(150, 15_000) as i64;
            let now = now_unix_ms();

            let mut candidate: Option<String> = None;
            let mut remaining_idle = 0usize;
            for acc in &g.data.accounts[start0..end_excl] {
                let st = g.runtime.get(&acc.id).map(|r| r.status.as_str()).unwrap_or("stopped");
                if st == "stopped" {
                    remaining_idle += 1;
                    if candidate.is_none() {
                        candidate = Some(acc.id.clone());
                    }
                }
            }

            if active_count == 0 && remaining_idle == 0 {
                g.batch.running = false;
                g.batch.status_text = "Đã hoàn tất đợt cuốn chiếu".into();
                drop(g);
                mgr.push_log("[BATCH] Đã hoàn tất đợt chạy cuốn chiếu".into());
                continue;
            }

            g.batch.status_text = format!(
                "Cuốn chiếu ({}) · đang chạy {}/{} · chờ {}",
                if g.batch.mode == "visible" { "Hiện" } else { "Ẩn" },
                active_count,
                cap,
                remaining_idle
            );

            if active_count < cap && now.saturating_sub(g.batch.last_launch_ms) >= stagger {
                if let Some(id) = candidate {
                    g.batch.last_launch_ms = now;
                    Some((id, g.batch.mode.clone()))
                } else {
                    None
                }
            } else {
                None
            }
        };

        if let Some((acc_id, mode)) = next_launch {
            let m = Arc::clone(&mgr);
            let _ = tokio::task::spawn_blocking(move || {
                let _ = m.start_account(&acc_id, Some(&mode));
            })
            .await;
        }
    }
}
