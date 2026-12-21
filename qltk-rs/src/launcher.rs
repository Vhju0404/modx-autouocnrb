//! Process launch / stop / hot-config dispatch helpers extracted from `manager.rs`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::json;

use crate::manager::{server_name_for, AppManager};
use crate::model::{now_unix_ms, AccountEntry, RuntimeSlot};
use crate::proxy::normalize_proxy_spec;
use crate::win32::{bind_kill_on_close_job, kill_process};

impl AppManager {
    pub fn resolve_binary(&self, name: &str) -> Option<PathBuf> {
        let cands = [
            self.base_dir.join("game").join(name),
            self.base_dir.join(name),
            self.base_dir.join("target").join("release").join(name),
        ];
        cands.into_iter().find(|p| p.is_file())
    }

    pub fn ensure_swarm_daemon(&self) -> Result<(), String> {
        let already = self.inner.lock().map(|g| g.daemon_tx.is_some()).unwrap_or(false);
        if already {
            return Ok(());
        }
        let Some(exe) = self.resolve_binary("nro-nrb-swarm.exe") else {
            return Err("Thiếu file game\\nro-nrb-swarm.exe".into());
        };
        let mut cmd = Command::new(&exe);
        cmd.args(["--daemon", "--ctl-port", &self.hub_port.to_string()]);
        let assets = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.data.settings.assets_dir.clone()
        };
        if !assets.trim().is_empty() && Path::new(&assets).exists() {
            cmd.args(["--assets", assets.trim()]);
        }
        cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let child = cmd.spawn().map_err(|e| format!("Không mở được nro-nrb-swarm.exe: {}", e))?;
        let pid = child.id();
        bind_kill_on_close_job(pid);
        if let Ok(mut g) = self.inner.lock() {
            g.daemon_pid = pid;
        }
        self.push_log(format!("[QLTK] Khởi chạy engine ẩn nro-nrb-swarm.exe (PID {})", pid));
        Ok(())
    }

    fn build_launch_json(&self, acc: &AccountEntry, mode: &str) -> Result<String, String> {
        let proxy_norm = normalize_proxy_spec(&acc.proxy_spec)?;
        let password = self.store.vault.decrypt(&acc.password_enc);
        let nrb_json = serde_json::to_string(&acc.nrb).map_err(|e| e.to_string())?;
        let win_title = format!("MODX-NRB | {} | {}", acc.username, server_name_for(acc.server_index));
        Ok(json!({
            "accountId": acc.id,
            "username": acc.username,
            "password": password,
            "serverIndex": acc.server_index,
            "proxy": proxy_norm,
            "ipcPort": self.hub_port,
            "windowTitle": win_title,
            "targetFps": acc.target_fps.clamp(10, 60),
            "gameSpeed": acc.game_speed.clamp(1.0, 4.0),
            "startHidden": mode != "visible",
            "ecoMode": if mode == "visible" { "full" } else { "blackout" },
            "maskCred": true,
            "extra": {
                "nrbConfig": nrb_json,
                "autoRevive": "1"
            }
        })
        .to_string())
    }

    pub fn start_account(&self, account_id: &str, mode_override: Option<&str>) -> Result<(), String> {
        // Stop any existing visible/hidden session for this account first so two engines
        // never fight over the same login and trigger TeaMobi 30s relog cooldown.
        let (prev_pid, prev_gen, prev_daemon, prev_ipc) = {
            let mut g = self.inner.lock().map_err(|_| "lock poisoned".to_string())?;
            let (pid, gen) = if let Some(s) = g.runtime.get_mut(account_id) {
                (std::mem::take(&mut s.child_pid), s.session_gen)
            } else {
                (0, 0)
            };
            (pid, gen, g.daemon_tx.clone(), g.ipc_txs.remove(account_id))
        };
        if let Some(tx) = prev_ipc {
            let _ = tx.try_send(json!({"type": "stop"}).to_string());
        }
        if prev_gen > 0 {
            if let Some(tx) = prev_daemon {
                let _ = tx.try_send(json!({"cmd": "kill", "accountId": account_id, "sessionGen": prev_gen}).to_string());
            }
        }
        if prev_pid > 0 {
            kill_process(prev_pid);
        }

        let (acc, mode, session_gen, daemon_tx_opt, assets_dir, tab_w, tab_h) = {
            let mut g = self.inner.lock().map_err(|_| "lock poisoned".to_string())?;
            let Some(acc) = g.data.accounts.iter().find(|a| a.id == account_id).cloned() else {
                return Err("Không tìm thấy tài khoản".into());
            };
            let mode = mode_override
                .unwrap_or(if acc.launch_mode.is_empty() {
                    g.data.settings.default_mode.as_str()
                } else {
                    acc.launch_mode.as_str()
                })
                .to_string();
            g.seq_counter = g.seq_counter.saturating_add(1);
            let gen = g.seq_counter;
            let slot = g.runtime.entry(acc.id.clone()).or_insert_with(RuntimeSlot::idle);
            slot.desired_run = true;
            slot.session_gen = gen;
            slot.status = "starting".into();
            slot.active_mode = mode.clone();
            slot.is_error = false;
            slot.reason = if mode == "visible" { "Đang mở tab hiện..." } else { "Đang mở phiên ẩn..." }.into();
            slot.last_seen_ms = now_unix_ms();
            (
                acc,
                mode,
                gen,
                g.daemon_tx.clone(),
                g.data.settings.assets_dir.clone(),
                g.data.settings.tab_width,
                g.data.settings.tab_height,
            )
        };

        let launch_json = match self.build_launch_json(&acc, &mode) {
            Ok(j) => j,
            Err(e) => {
                self.mark_non_retryable_error(&acc.id, session_gen, &e);
                return Err(e);
            }
        };

        if mode == "visible" {
            let Some(exe) = self.resolve_binary("nro-nrb-client.exe") else {
                let err = "Thiếu file game\\nro-nrb-client.exe".to_string();
                self.mark_non_retryable_error(&acc.id, session_gen, &err);
                return Err(err);
            };
            let mut cmd = Command::new(&exe);
            cmd.args([
                "--stdin-launch",
                "--width", &tab_w.clamp(320, 1920).to_string(),
                "--height", &tab_h.clamp(240, 1080).to_string(),
                "--ipc-port", &self.hub_port.to_string(),
            ]);
            if !assets_dir.trim().is_empty() && Path::new(&assets_dir).exists() {
                cmd.args(["--assets", assets_dir.trim()]);
            }
            cmd.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: never pop black CMD console
            }
            let mut child = cmd.spawn().map_err(|e| {
                let m = format!("Không mở được nro-nrb-client.exe: {}", e);
                self.mark_non_retryable_error(&acc.id, session_gen, &m);
                m
            })?;
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(launch_json.as_bytes());
            }
            let pid = child.id();
            bind_kill_on_close_job(pid);
            if let Ok(mut g) = self.inner.lock() {
                if let Some(s) = g.runtime.get_mut(&acc.id) {
                    if s.session_gen == session_gen && s.desired_run {
                        s.child_pid = pid;
                    }
                }
            }
            self.push_log(format!("[{}] Mở tab Hiện (PID {})", acc.username, pid));
            return Ok(());
        }

        if let Err(e) = self.ensure_swarm_daemon() {
            self.mark_non_retryable_error(&acc.id, session_gen, &e);
            return Err(e);
        }
        let tx = if let Some(t) = daemon_tx_opt {
            Some(t)
        } else {
            let mut found = None;
            for _ in 0..200 {
                if let Ok(g) = self.inner.lock() {
                    if let Some(t) = g.daemon_tx.clone() {
                        found = Some(t);
                        break;
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            found
        };
        let Some(daemon_tx) = tx else {
            let err = "Engine ẩn nro-nrb-swarm chưa kết nối về Hub".to_string();
            self.mark_non_retryable_error(&acc.id, session_gen, &err);
            return Err(err);
        };
        {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let Some(s) = g.runtime.get(&acc.id) else { return Ok(()); };
            if !s.desired_run || s.session_gen != session_gen {
                return Ok(());
            }
        }
        let pkt = json!({
            "cmd": "spawn",
            "accountId": acc.id,
            "sessionGen": session_gen,
            "launchJson": launch_json
        })
        .to_string();
        let _ = daemon_tx.try_send(pkt);
        self.push_log(format!("[{}] Mở phiên Ẩn (IOCP)", acc.username));
        Ok(())
    }

    pub fn stop_account(&self, account_id: &str) {
        let (gen, pid, daemon_tx, ipc_tx) = {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let Some(s) = g.runtime.get_mut(account_id) else { return; };
            s.desired_run = false;
            if s.status != "done" {
                s.status = "stopped".into();
                s.reason = "Đã dừng".into();
            }
            s.in_game = false;
            let gen = s.session_gen;
            let pid = std::mem::take(&mut s.child_pid);
            (gen, pid, g.daemon_tx.clone(), g.ipc_txs.get(account_id).cloned())
        };
        if let Some(tx) = ipc_tx {
            let _ = tx.try_send(json!({"type": "stop"}).to_string());
        }
        if let Some(tx) = daemon_tx {
            let _ = tx.try_send(json!({"cmd": "kill", "accountId": account_id, "sessionGen": gen}).to_string());
        }
        if pid > 0 {
            kill_process(pid);
        }
    }

    pub fn stop_all(&self) {
        self.stop_batch();
        let ids: Vec<String> = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.data.accounts.iter().map(|a| a.id.clone()).collect()
        };
        for id in ids {
            self.stop_account(&id);
        }
        self.push_log("[QLTK] Đã dừng toàn bộ tab game".into());
    }

    pub fn push_live_config(&self, account_id: &str) {
        let (ipc_tx, nrb_opt) = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let nrb = g.data.accounts.iter().find(|a| a.id == account_id).map(|a| a.nrb.clone());
            (g.ipc_txs.get(account_id).cloned(), nrb)
        };
        if let (Some(tx), Some(nrb)) = (ipc_tx, nrb_opt) {
            if let Ok(raw) = serde_json::to_string(&nrb) {
                let _ = tx.try_send(json!({"type": "nrb_config", "nrbConfig": raw}).to_string());
            }
        }
    }

    pub fn shutdown_all(&self) {
        self.stop_all();
        let (daemon_tx, daemon_pid) = {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            (g.daemon_tx.take(), std::mem::take(&mut g.daemon_pid))
        };
        if let Some(tx) = daemon_tx {
            let _ = tx.try_send(json!({"cmd": "shutdown"}).to_string());
        }
        if daemon_pid > 0 {
            kill_process(daemon_pid);
        }
        let _ = self.save_current();
    }

    pub fn mark_non_retryable_error(&self, account_id: &str, gen: u64, err: &str) {
        if let Ok(mut g) = self.inner.lock() {
            if let Some(s) = g.runtime.get_mut(account_id) {
                if s.session_gen == gen || gen == 0 {
                    s.desired_run = false;
                    s.status = "error".into();
                    s.is_error = true;
                    s.reason = err.to_string();
                }
            }
        }
    }
}
