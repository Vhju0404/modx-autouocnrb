#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! `nro-nrb-swarm.exe`: Multi-session headless IOCP daemon running `nro-core` + `NrbWishPlugin`.

mod daemon;
mod runner;

use std::env;
use std::path::PathBuf;

use daemon::run_daemon;
use runner::{resolve_assets_dir, run_selftest};

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn AttachConsole(dw_process_id: u32) -> i32;
}

#[cfg(windows)]
fn attach_console_for_cli(args: &[String]) {
    if args.iter().any(|a| matches!(a.as_str(), "--help" | "-h" | "--selftest")) {
        unsafe {
            let _ = AttachConsole(0xFFFF_FFFF);
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    #[cfg(windows)]
    attach_console_for_cli(&args);
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("nro-nrb-swarm v1.0 (Pure Rust NRB Headless IOCP Engine)");
        println!("  --daemon               Run daemon connected to QLTK control port");
        println!("  --ctl-port <port>      QLTK TCP control/IPC hub port on 127.0.0.1");
        println!("  --assets <dir>         Shared assets root directory");
        println!("  --selftest             Run offline loopback multi-session self-test");
        return;
    }

    let mut is_daemon = false;
    let mut is_selftest = false;
    let mut ctl_port: u16 = 0;
    let mut assets_dir: Option<PathBuf> = None;

    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--daemon" => is_daemon = true,
            "--selftest" => is_selftest = true,
            "--ctl-port" => {
                if i + 1 < args.len() {
                    i += 1;
                    ctl_port = args[i].trim().parse::<u16>().unwrap_or(0);
                }
            }
            "--assets" => {
                if i + 1 < args.len() {
                    i += 1;
                    if !args[i].trim().is_empty() {
                        assets_dir = Some(PathBuf::from(args[i].trim()));
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");

    if is_selftest {
        match rt.block_on(run_selftest()) {
            Ok(msg) => println!("{}", msg),
            Err(e) => {
                eprintln!("NRB_SWARM_SELFTEST: FAIL - {}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    if is_daemon {
        if ctl_port == 0 {
            eprintln!("error: --daemon requires --ctl-port <port>");
            std::process::exit(2);
        }
        let assets = resolve_assets_dir(assets_dir.as_ref());
        if let Err(e) = rt.block_on(run_daemon(ctl_port, assets)) {
            eprintln!("nrb-swarm daemon exit: {}", e);
            std::process::exit(1);
        }
        return;
    }

    eprintln!("Use --daemon --ctl-port <port> or --selftest (see --help)");
    std::process::exit(2);
}
