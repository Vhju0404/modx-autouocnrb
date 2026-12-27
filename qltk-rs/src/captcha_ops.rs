//! Closed-loop Captcha AI v2 solver & `/api/feedback` tracker for Auto Uoc NRB QLTK.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::json;

use crate::captcha::{
    self, CaptchaFeedbackTracker, CheckResult, SolvedCaptchaRecord, DEFAULT_API_URL,
};
use crate::manager::AppManager;

#[derive(Clone)]
struct PendingCaptcha {
    image_b64: String,
    challenge: String,
    saved_at: Instant,
}

#[derive(Default)]
struct GateInner {
    in_flight: HashSet<String>,
    last_at: HashMap<String, Instant>,
    last_warn: HashMap<String, Instant>,
    pending: HashMap<String, PendingCaptcha>,
}

#[derive(Default)]
pub struct CaptchaGate {
    gate: Mutex<GateInner>,
    feedback: CaptchaFeedbackTracker,
}

impl AppManager {
    pub fn handle_captcha(self: &Arc<Self>, account_id: &str, image_b64: String, challenge: String) {
        let (uname, auto_solve, api_url_raw, api_key_raw) = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let Some(acc) = g.data.accounts.iter().find(|a| a.id == account_id) else {
                return;
            };
            (
                acc.username.clone(),
                g.data.settings.captcha_auto_solve,
                g.data.settings.captcha_url.clone(),
                g.data.settings.captcha_api_key.clone(),
            )
        };

        if !image_b64.trim().is_empty() {
            let mut g = self.captcha_gate.gate.lock().unwrap_or_else(|e| e.into_inner());
            g.pending.insert(
                account_id.to_string(),
                PendingCaptcha {
                    image_b64: image_b64.clone(),
                    challenge: challenge.clone(),
                    saved_at: Instant::now(),
                },
            );
        }

        if !auto_solve {
            return;
        }

        // Different captcha image arriving within 45s after previous AI answer => previous answer was wrong
        if let Some(prev) = self
            .captcha_gate
            .feedback
            .take_replaced_wrong(account_id, &image_b64)
        {
            spawn_feedback(prev, false);
        }

        let api_key = api_key_raw.trim().to_string();
        let api_url = captcha::effective_url(&api_url_raw);
        if api_key.is_empty() && api_url.eq_ignore_ascii_case(DEFAULT_API_URL) {
            let should_warn = {
                let mut g = self.captcha_gate.gate.lock().unwrap_or_else(|e| e.into_inner());
                let warn = g
                    .last_warn
                    .get(account_id)
                    .map(|t| t.elapsed() >= Duration::from_secs(15))
                    .unwrap_or(true);
                if warn {
                    g.last_warn.insert(account_id.to_string(), Instant::now());
                }
                warn
            };
            if should_warn {
                self.push_log(format!(
                    "[CAPTCHA][{}] Gặp Captcha nhưng chưa nhập API Key ở Cài Đặt! (Dán key & Lưu sẽ tự giải ngay)",
                    uname
                ));
            }
            return;
        }

        {
            let mut g = self.captcha_gate.gate.lock().unwrap_or_else(|e| e.into_inner());
            let recently = g
                .last_at
                .get(account_id)
                .map(|t| t.elapsed() < Duration::from_millis(2500))
                .unwrap_or(false);
            if g.in_flight.contains(account_id) || recently {
                return;
            }
            g.in_flight.insert(account_id.to_string());
            g.last_at.insert(account_id.to_string(), Instant::now());
        }

        let mgr = Arc::clone(self);
        let aid = account_id.to_string();
        std::thread::spawn(move || {
            let res = captcha::solve_base64_with_meta(&api_url, &api_key, &image_b64);
            {
                let mut g = mgr.captcha_gate.gate.lock().unwrap_or_else(|e| e.into_inner());
                g.in_flight.remove(&aid);
            }
            match res {
                Err((err, ms)) => {
                    mgr.push_log(format!(
                        "[CAPTCHA][{}] Giải Captcha lỗi ({}ms): {}",
                        uname, ms, err
                    ));
                }
                Ok(meta) => {
                    {
                        let mut g = mgr.captcha_gate.gate.lock().unwrap_or_else(|e| e.into_inner());
                        g.pending.remove(&aid);
                    }
                    mgr.captcha_gate.feedback.record_solved(
                        &aid,
                        SolvedCaptchaRecord {
                            sample_id: meta.sample_id,
                            answer: meta.answer.clone(),
                            image_b64,
                            api_url,
                            api_key,
                            solved_at: Instant::now(),
                        },
                    );
                    mgr.push_log(format!(
                        "[CAPTCHA][{}] Đã giải Captcha: {} ({}ms)",
                        uname, meta.answer, meta.latency_ms
                    ));
                    let tx_opt = mgr
                        .inner
                        .lock()
                        .ok()
                        .and_then(|g| g.ipc_txs.get(&aid).cloned());
                    if let Some(tx) = tx_opt {
                        let _ = tx.try_send(
                            json!({
                                "type": "captcha_answer",
                                "code": meta.answer,
                                "answer": meta.answer
                            })
                            .to_string(),
                        );
                    }
                }
            }
        });
    }

    pub fn handle_captcha_result(&self, account_id: &str, result: &str) {
        match result.trim().to_ascii_lowercase().as_str() {
            "ok" => {
                if let Some(rec) = self.captcha_gate.feedback.take_for_outcome(account_id) {
                    spawn_feedback(rec, true);
                }
            }
            "wrong" => {
                if let Some(rec) = self.captcha_gate.feedback.take_for_outcome(account_id) {
                    spawn_feedback(rec, false);
                }
            }
            "manual" => {
                self.captcha_gate.feedback.clear(account_id);
            }
            _ => {}
        }
    }

    pub fn clear_captcha_state(&self, account_id: &str) {
        {
            let mut g = self.captcha_gate.gate.lock().unwrap_or_else(|e| e.into_inner());
            g.pending.remove(account_id);
            g.in_flight.remove(account_id);
        }
        self.captcha_gate.feedback.clear(account_id);
    }

    pub fn retry_pending_captchas(self: &Arc<Self>) {
        let (auto_solve, api_url_raw, api_key_raw) = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            (
                g.data.settings.captcha_auto_solve,
                g.data.settings.captcha_url.clone(),
                g.data.settings.captcha_api_key.clone(),
            )
        };
        if !auto_solve {
            return;
        }
        let api_key = api_key_raw.trim();
        let api_url = captcha::effective_url(&api_url_raw);
        if api_key.is_empty() && api_url.eq_ignore_ascii_case(DEFAULT_API_URL) {
            return;
        }

        let items: Vec<(String, PendingCaptcha)> = {
            let mut g = self.captcha_gate.gate.lock().unwrap_or_else(|e| e.into_inner());
            g.pending
                .retain(|_, pc| pc.saved_at.elapsed() <= Duration::from_secs(240));
            let in_fl = g.in_flight.clone();
            let list: Vec<(String, PendingCaptcha)> = g
                .pending
                .iter()
                .filter(|(aid, _)| !in_fl.contains(*aid))
                .map(|(aid, pc)| (aid.clone(), pc.clone()))
                .collect();
            for (aid, _) in &list {
                g.last_at.remove(aid);
            }
            list
        };
        for (aid, pc) in items {
            let connected = self
                .inner
                .lock()
                .map(|g| g.ipc_txs.contains_key(&aid))
                .unwrap_or(false);
            if connected {
                self.handle_captcha(&aid, pc.image_b64, pc.challenge);
            }
        }
    }

    pub fn check_captcha_key(&self, raw_url: &str, api_key: &str) -> CheckResult {
        captcha::check_key(raw_url, api_key)
    }
}

fn spawn_feedback(rec: SolvedCaptchaRecord, ok: bool) {
    std::thread::spawn(move || {
        let _ = captcha::send_feedback(&rec, ok);
    });
}
