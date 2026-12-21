#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! `nro-nrb-client.exe`: 100% Pure Rust 1-to-1 TeaMobi v250 Interactive Client (`nro-game` + `cs-rt`)
//! running `NrbWishPlugin` (SSOT with `nro-nrb-swarm.exe`) on a smooth 30 FPS Win32 GDI DIB host.

mod app;
mod mod_bridge;
mod win32_ffi;
mod win32_host;

use std::env;

use app::{run_selftest, ClientApp, ClientCliOptions};
use win32_host::run_win32_window;

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn AttachConsole(dw_process_id: u32) -> i32;
}

#[cfg(windows)]
fn attach_parent_console_if_cli(args: &[String]) {
    let want_console = args.iter().any(|a| {
        matches!(
            a.as_str(),
            "--help" | "-h" | "--selftest" | "--smoke-window-ms"
        )
    }) || env::var("NRO_PERF_LOG").ok().as_deref() == Some("1");
    if want_console {
        unsafe {
            let _ = AttachConsole(0xFFFF_FFFF);
        }
    }
}

fn main() {
    cs_rt::install_silent_try_panic_hook();
    let args: Vec<String> = env::args().collect();
    #[cfg(windows)]
    attach_parent_console_if_cli(&args);

    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("nro-nrb-client v1.0 (1-to-1 Pure Rust v250 Client + Auto Ước NRB)");
        println!("  --server <id|idx>       Select server (e.g. sv7, sv6, 0..20)");
        println!("  --assets <dir>          Assets root directory");
        println!("  --width <px> --height <px>  Window client size (default 480x320)");
        println!("  --zoom <1..4>           Override zoom level (auto 1 for <720x480, else 2)");
        println!("  --eco <mode>            full | lite | grid | blackout");
        println!("  --hidden                Start window hidden");
        println!("  --mask-cred             Mask character name / credentials on HUD");
        println!("  --ipc-port <port>       QLTK IPC Hub port on 127.0.0.1");
        println!("  --stdin-launch          Read launch JSON config from STDIN");
        println!("  --selftest              Run offline self-test and exit");
        println!("  --smoke-window-ms <ms>  Run brief Win32 window + DIB paint smoke test");
        return;
    }

    let opts = ClientCliOptions::parse(&args);

    if opts.selftest {
        match run_selftest(&opts) {
            Ok(msg) => println!("{}", msg),
            Err(err) => {
                eprintln!("NRB_CLIENT_SELFTEST: FAIL - {}", err);
                std::process::exit(1);
            }
        }
        if opts.smoke_window_ms.is_none() {
            return;
        }
    }

    let connect_io = opts.smoke_window_ms.is_none();
    let app = match ClientApp::new(&opts, connect_io) {
        Ok(a) => a,
        Err(err) => {
            eprintln!("nro-nrb-client boot error: {}", err);
            std::process::exit(1);
        }
    };

    match run_win32_window(app, opts.smoke_window_ms) {
        Ok(painted) => {
            if let Some(ms) = opts.smoke_window_ms {
                if !painted {
                    eprintln!("NRB_CLIENT_SMOKE_WINDOW: FAIL (no DIB blit occurred)");
                    std::process::exit(1);
                }
                println!("NRB_CLIENT_SMOKE_WINDOW: PASS ({}ms)", ms);
            }
        }
        Err(err) => {
            eprintln!("nro-nrb-client error: {}", err);
            std::process::exit(1);
        }
    }
}
