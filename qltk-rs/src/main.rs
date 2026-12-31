#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! `ModX_HTeam_AutoUocNRB.exe`: 100% Pure Rust Native Win32 QLTK for Auto Ước Ngọc Rồng Băng.
//! Runs directly on bare Windows Server 2012 R2 -> Windows 11 with ZERO browser / ZERO WebView2 / ZERO .NET.

mod batch;
mod captcha;
mod captcha_ops;
mod gui;
mod http;
mod http_api;
mod http_api_extra;
mod hub;
mod items;
mod launcher;
mod manager;
mod model;
mod proxy;
mod store;
mod updater;
mod win32;
mod win32_gui;
mod winhttp;

#[cfg(test)]
mod contract_tests;

use std::env;
use std::path::PathBuf;
use std::sync::Arc;

use batch::run_batch_scheduler;
use http::run_http_server;
use hub::run_hub;
use manager::AppManager;
use win32::{acquire_single_instance, release_single_instance};

const DEFAULT_HUB_PORT: u16 = 20344;
const DEFAULT_HTTP_PORT: u16 = 20345;
const MUTEX_NAME: &str = "Local\\ModXHTeamAutoUocNRB_Instance";

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "ModX_HTeam_AutoUocNRB v{} (100% Pure Rust Native Win32 QLTK · Win2012R2+)",
            updater::APP_VERSION
        );
        println!("  --headless             Run headless HTTP + Hub service (no Win32 window)");
        println!("  --http-port <port>     Optional background HTTP API port (default 20345)");
        println!("  --hub-port <port>      IPC Hub port (default 20344)");
        println!("  --smoke-ms <ms>        Start background services briefly and exit");
        println!("  --smoke-gui-ms <ms>    Create & paint native Win32 GUI briefly and exit");
        return;
    }

    let mut http_port = DEFAULT_HTTP_PORT;
    let mut hub_port = DEFAULT_HUB_PORT;
    let mut headless = false;
    let mut smoke_ms: Option<u64> = None;
    let mut smoke_gui_ms: Option<u64> = None;
    let mut open_cfg = false;

    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--headless" | "--no-gui" => headless = true,
            "--open-cfg" => open_cfg = true,
            "--http-port" => if i + 1 < args.len() { i += 1; http_port = args[i].parse().unwrap_or(DEFAULT_HTTP_PORT); },
            "--hub-port" => if i + 1 < args.len() { i += 1; hub_port = args[i].parse().unwrap_or(DEFAULT_HUB_PORT); },
            "--smoke-ms" => if i + 1 < args.len() { i += 1; smoke_ms = Some(args[i].parse().unwrap_or(800).clamp(200, 15_000)); },
            "--smoke-gui-ms" => if i + 1 < args.len() { i += 1; smoke_gui_ms = Some(args[i].parse().unwrap_or(800).clamp(200, 15_000)); },
            _ => {}
        }
        i += 1;
    }

    let is_smoke = smoke_ms.is_some() || smoke_gui_ms.is_some();
    let (mutex_h, is_first) = if is_smoke {
        (0, true)
    } else {
        acquire_single_instance(MUTEX_NAME)
    };
    if !is_first {
        #[cfg(windows)]
        gui::main_win::bring_existing_window_to_front();
        return;
    }

    let base_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));

    let mgr = AppManager::new(base_dir, hub_port, http_port);

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");

    let mgr_hub = Arc::clone(&mgr);
    let mgr_http = Arc::clone(&mgr);
    let mgr_batch = Arc::clone(&mgr);
    let _hub_task = rt.spawn(async move { run_hub(mgr_hub).await });
    let _http_task = rt.spawn(async move { run_http_server(mgr_http).await });
    let _batch_task = rt.spawn(async move { run_batch_scheduler(mgr_batch).await });

    if let Some(ms) = smoke_ms {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        mgr.shutdown_all();
        drop(rt);
        return;
    }

    if headless {
        let _ = rt.block_on(tokio::signal::ctrl_c());
        mgr.shutdown_all();
        drop(rt);
        release_single_instance(mutex_h);
        return;
    }

    #[cfg(windows)]
    {
        gui::main_win::run_native_main_window(
            Arc::clone(&mgr),
            rt.handle().clone(),
            smoke_gui_ms,
            open_cfg,
        );
    }

    mgr.shutdown_all();
    drop(rt);
    release_single_instance(mutex_h);
}
