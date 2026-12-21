//! Control daemon connecting to QLTK Hub (`127.0.0.1:<ctl_port>`) over bounded NDJSON.
//! Manages concurrent Tokio session tasks with strict `sessionGen` cancellation & exit reporting.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use nro_core::SessionOutcome;
use nro_modkit::ModConfig;
use nro_world::SharedWorld;
use serde::Deserialize;
use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot, watch};

use crate::runner::run_nrb_session;

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum DaemonCmd {
    Spawn {
        #[serde(rename = "accountId")]
        account_id: String,
        #[serde(rename = "sessionGen")]
        session_gen: u64,
        #[serde(rename = "launchJson")]
        launch_json: String,
    },
    Kill {
        #[serde(rename = "accountId")]
        account_id: String,
        #[serde(rename = "sessionGen", default)]
        session_gen: u64,
    },
    Shutdown,
}

struct ActiveSession {
    gen: u64,
    stop_tx: oneshot::Sender<()>,
}

pub async fn run_daemon(ctl_port: u16, assets_dir: PathBuf) -> Result<(), String> {
    // Load SharedWorld asynchronously so TCP Hub `daemon_hello` completes in <10ms
    // instead of hitting QLTK's startup wait timeout on cold disk reads.
    let (world_tx, world_rx) = watch::channel::<Option<Arc<SharedWorld>>>(None);
    tokio::task::spawn_blocking(move || {
        let loaded = SharedWorld::load(&assets_dir);
        let _ = world_tx.send(Some(loaded));
    });

    let addr = format!("127.0.0.1:{}", ctl_port);
    let stream = TcpStream::connect(&addr)
        .await
        .map_err(|e| format!("connect ctl {}: {}", addr, e))?;
    let _ = stream.set_nodelay(true);
    let (rd, mut wr) = stream.into_split();

    let (ev_tx, mut ev_rx) = mpsc::channel::<String>(256);
    let hello = json!({
        "type": "daemon_hello",
        "pid": std::process::id(),
        "engine": "nrb-swarm"
    })
    .to_string();
    let _ = ev_tx.send(hello).await;

    let writer_task = tokio::spawn(async move {
        while let Some(line) = ev_rx.recv().await {
            if wr.write_all(line.as_bytes()).await.is_err() { break; }
            if wr.write_all(b"\n").await.is_err() { break; }
            if wr.flush().await.is_err() { break; }
        }
    });

    let mut lines = BufReader::new(rd).lines();
    let mut sessions: HashMap<String, ActiveSession> = HashMap::new();

    while let Ok(Some(line)) = lines.next_line().await {
        if line.len() > 32_768 || line.trim().is_empty() {
            continue;
        }
        let Ok(cmd) = serde_json::from_str::<DaemonCmd>(line.trim()) else {
            continue;
        };
        match cmd {
            DaemonCmd::Spawn { account_id, session_gen, launch_json } => {
                if let Some(prev) = sessions.remove(&account_id) {
                    let _ = prev.stop_tx.send(());
                }
                let mut cfg = ModConfig::new();
                if !cfg.parse_launch_json(&launch_json) {
                    let _ = ev_tx
                        .send(
                            json!({
                                "type": "session_exit",
                                "accountId": account_id,
                                "sessionGen": session_gen,
                                "kind": "error",
                                "nonRetryable": true,
                                "detail": "launch JSON không hợp lệ"
                            })
                            .to_string(),
                        )
                        .await;
                    continue;
                }
                cfg.account_id = account_id.clone();
                let (stop_tx, stop_rx) = oneshot::channel();
                sessions.insert(account_id.clone(), ActiveSession { gen: session_gen, stop_tx });

                let mut w_rx = world_rx.clone();
                let tx = ev_tx.clone();
                let aid = account_id;
                tokio::spawn(async move {
                    let mut stop_rx = stop_rx;
                    let w = loop {
                        if let Some(loaded) = w_rx.borrow().clone() {
                            break loaded;
                        }
                        tokio::select! {
                            biased;
                            _ = &mut stop_rx => {
                                let _ = tx.send(json!({
                                    "type": "session_exit",
                                    "accountId": aid,
                                    "sessionGen": session_gen,
                                    "kind": "stopped",
                                    "nonRetryable": true,
                                    "detail": "Đã dừng"
                                }).to_string()).await;
                                return;
                            }
                            changed = w_rx.changed() => {
                                if changed.is_err() {
                                    let _ = tx.send(json!({
                                        "type": "session_exit",
                                        "accountId": aid,
                                        "sessionGen": session_gen,
                                        "kind": "error",
                                        "nonRetryable": true,
                                        "detail": "Không nạp được SharedWorld assets"
                                    }).to_string()).await;
                                    return;
                                }
                            }
                        }
                    };
                    let outcome = run_nrb_session(w, cfg, stop_rx, false, None).await;
                    let (kind, non_retryable, detail) = match outcome {
                        SessionOutcome::FatalAuth(r) => ("fatal_auth", true, r),
                        SessionOutcome::Maintenance(r) => ("maintenance", false, r),
                        SessionOutcome::StoppedByControl => ("stopped", true, "Đã dừng".into()),
                        SessionOutcome::Error(r) => {
                            let nr = r.to_ascii_lowercase().contains("proxy");
                            ("error", nr, r)
                        }
                        SessionOutcome::Timeout => ("timeout", false, "Hết thời gian".into()),
                        SessionOutcome::InWorld { .. } => ("stopped", false, "Hoàn tất".into()),
                    };
                    let _ = tx
                        .send(
                            json!({
                                "type": "session_exit",
                                "accountId": aid,
                                "sessionGen": session_gen,
                                "kind": kind,
                                "nonRetryable": non_retryable,
                                "detail": detail
                            })
                            .to_string(),
                        )
                        .await;
                });
            }
            DaemonCmd::Kill { account_id, session_gen } => {
                if let Some(cur) = sessions.get(&account_id) {
                    if session_gen == 0 || cur.gen == session_gen {
                        if let Some(s) = sessions.remove(&account_id) {
                            let _ = s.stop_tx.send(());
                        }
                    }
                }
            }
            DaemonCmd::Shutdown => break,
        }
    }

    for (_, s) in sessions.drain() {
        let _ = s.stop_tx.send(());
    }
    drop(ev_tx);
    let _ = writer_task.await;
    Ok(())
}
