//! Shared `SessionRuntime` builder wiring `ModRegistry::register_core` + `NrbWishPlugin`,
//! plus offline loopback self-test verifying multi-session `SharedWorld` warmup.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use nrb_plugin::NrbWishPlugin;
use nro_core::{RuntimeOptions, SessionOutcome, SessionRuntime};
use nro_modkit::{EcoMode, ModConfig, ProxyConfig};
use nro_proto::cmd::{Cmd, SubCmd, SubNotLogin, SubNotMap};
use nro_proto::codec::{encode_frame, BinaryWriter, Packet};
use nro_proto::NroCipher;
use nro_world::SharedWorld;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::time::sleep;

pub fn resolve_assets_dir(explicit: Option<&PathBuf>) -> PathBuf {
    if let Some(p) = explicit {
        if p.exists() {
            return p.clone();
        }
    }
    let mut cands = vec![
        PathBuf::from("game/assets"),
        PathBuf::from("assets"),
        PathBuf::from("../assets"),
        PathBuf::from("nro-client-v250-base/assets"),
        PathBuf::from("../nro-client-v250-base/assets"),
        PathBuf::from("../../nro-client-v250-base/assets"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        let mut cur = exe.parent();
        for _ in 0..4 {
            if let Some(d) = cur {
                cands.push(d.join("assets"));
                cands.push(d.join("game/assets"));
                cands.push(d.join("nro-client-v250-base/assets"));
                cur = d.parent();
            } else {
                break;
            }
        }
    }
    for c in cands {
        if c.join("files/res/info").is_file() || c.join("info").is_file() {
            return c;
        }
    }
    PathBuf::from("assets")
}

pub fn build_nrb_runtime(
    world: Arc<SharedWorld>,
    mut mod_cfg: ModConfig,
) -> Result<SessionRuntime, String> {
    if !mod_cfg.proxy_spec.trim().is_empty() {
        ProxyConfig::parse(&mod_cfg.proxy_spec)
            .map_err(|e| format!("fail-closed proxy error: {}", e))?;
    }
    mod_cfg.managed_mode = true;
    mod_cfg.start_hidden = true;
    mod_cfg.show_hud = false;
    mod_cfg.mask_credentials = true;
    mod_cfg.initial_eco_mode = EcoMode::Blackout;

    let mut rt = SessionRuntime::new(Arc::clone(&world), mod_cfg, RuntimeOptions::swarm_headless());
    rt.register_core_plugins();
    rt.host.register(Box::new(NrbWishPlugin::with_world(world)));
    Ok(rt)
}

pub async fn run_nrb_session(
    world: Arc<SharedWorld>,
    mod_cfg: ModConfig,
    stop_rx: oneshot::Receiver<()>,
    stop_on_world: bool,
    max_duration: Option<Duration>,
) -> SessionOutcome {
    let mut rt = match build_nrb_runtime(world, mod_cfg) {
        Ok(r) => r,
        Err(e) => return SessionOutcome::Error(e),
    };
    rt.run_session_loop(max_duration, Some(stop_rx), stop_on_world)
        .await
}

fn encode_server_big_frame(cipher: &mut NroCipher, cmd: i8, payload: &[u8]) -> Vec<u8> {
    let len = payload.len();
    let n0 = ((len & 0xFF) as i32 - 128) as i8 as u8;
    let n1 = (((len >> 8) & 0xFF) as i32 - 128) as i8 as u8;
    let n2 = (((len >> 16) & 0xFF) as i32 - 128) as i8 as u8;
    let mut out = Vec::with_capacity(4 + len);
    out.push(cipher.enc(cmd as u8));
    out.push(cipher.enc(n0));
    out.push(cipher.enc(n1));
    out.push(cipher.enc(n2));
    for &b in payload {
        out.push(cipher.enc(b));
    }
    out
}

async fn read_client_pkt(sock: &mut TcpStream, rx: &mut NroCipher) -> std::io::Result<Packet> {
    let mut hdr = [0u8; 3];
    sock.read_exact(&mut hdr).await?;
    let cmd = rx.dec(hdr[0]) as i8;
    let len = ((rx.dec(hdr[1]) as usize) << 8) | (rx.dec(hdr[2]) as usize);
    let mut data = vec![0u8; len];
    if len > 0 {
        sock.read_exact(&mut data).await?;
        rx.decrypt_bytes(&mut data);
    }
    Ok(Packet { cmd, data })
}

async fn serve_mock(mut sock: TcpStream, seq: usize) {
    let mut buf = [0u8; 16];
    let Ok(n) = sock.read(&mut buf).await else { return };
    if n < 3 || buf[0] as i8 != Cmd::GET_SESSION_KEY { return; }

    let key = [11u8, 22, 33, 44, 55];
    let mut wk = BinaryWriter::new();
    wk.write_u8(key.len() as u8);
    wk.write_raw(&key);
    wk.write_utf("127.0.0.1");
    wk.write_i32(19999);
    wk.write_u8(1);
    let kp = wk.into_bytes();
    let mut kf = vec![Cmd::GET_SESSION_KEY as u8, ((kp.len() >> 8) & 0xFF) as u8, (kp.len() & 0xFF) as u8];
    kf.extend_from_slice(&kp);
    if sock.write_all(&kf).await.is_err() { return; }

    let mut tx = NroCipher::new();
    tx.init_from_raw_key(&key);
    let mut rx = NroCipher::new();
    rx.init_from_raw_key(&key);

    let mut wci = BinaryWriter::new();
    wci.write_i8(SubNotLogin::CLIENT_INFO);
    wci.write_utf("");
    wci.write_i8(0);
    let _ = sock.write_all(&encode_frame(&mut tx, Cmd::NOT_LOGIN, &wci.into_bytes())).await;

    while let Ok(p) = read_client_pkt(&mut sock, &mut rx).await {
        if p.cmd == Cmd::NOT_LOGIN && p.data.first().copied().map(|b| b as i8) == Some(SubNotLogin::LOGIN) {
            break;
        }
    }

    let mut wvc = BinaryWriter::new();
    wvc.write_i8(SubNotMap::VERSION_CHECK);
    wvc.write_i8(1); wvc.write_i8(1); wvc.write_i8(1); wvc.write_i8(1);
    let _ = sock.write_all(&encode_frame(&mut tx, Cmd::NOT_MAP, &wvc.into_bytes())).await;

    while let Ok(p) = read_client_pkt(&mut sock, &mut rx).await {
        if p.cmd == Cmd::FINISH_UPDATE { break; }
        if p.cmd == Cmd::UPDATE_DATA {
            let mut w = BinaryWriter::new();
            w.write_i8(1);
            let _ = sock.write_all(&encode_server_big_frame(&mut tx, Cmd::UPDATE_DATA, &w.into_bytes())).await;
        } else if p.cmd == Cmd::NOT_MAP {
            let sub = p.data.first().copied().map(|b| b as i8).unwrap_or(0);
            if sub == SubNotMap::UPDATE_MAP {
                let mut w = BinaryWriter::new();
                w.write_i8(SubNotMap::UPDATE_MAP); w.write_i8(1); w.write_u16(1); w.write_utf("Dao Kame");
                w.write_u8(0); w.write_u16(0);
                let _ = sock.write_all(&encode_frame(&mut tx, Cmd::NOT_MAP, &w.into_bytes())).await;
            } else if sub == SubNotMap::UPDATE_SKILL {
                let mut w = BinaryWriter::new();
                w.write_i8(SubNotMap::UPDATE_SKILL); w.write_i8(1); w.write_u8(0); w.write_u8(0);
                let _ = sock.write_all(&encode_frame(&mut tx, Cmd::NOT_MAP, &w.into_bytes())).await;
            } else if sub == SubNotMap::UPDATE_ITEM {
                let mut w = BinaryWriter::new();
                w.write_i8(SubNotMap::UPDATE_ITEM); w.write_i8(1); w.write_i8(1); w.write_u16(0);
                let _ = sock.write_all(&encode_frame(&mut tx, Cmd::NOT_MAP, &w.into_bytes())).await;
            }
        }
    }

    let mut wme = BinaryWriter::new();
    wme.write_i8(SubCmd::ME_LOAD_ALL);
    wme.write_i32(3000 + seq as i32); wme.write_u8(1); wme.write_i8(0); wme.write_i16(10);
    wme.write_utf(&format!("NrbMock{}", seq));
    wme.write_i8(0); wme.write_i8(0); wme.write_i64(5000); wme.write_i16(0); wme.write_i16(0);
    wme.write_i8(0); wme.write_u8(0); wme.write_i64(1000); wme.write_i32(0); wme.write_i32(0);
    wme.write_u8(0); wme.write_u8(0); wme.write_u8(0);
    let _ = sock.write_all(&encode_frame(&mut tx, Cmd::SUB_CMD, &wme.into_bytes())).await;

    let mut wmap = BinaryWriter::new();
    wmap.write_u8(5); wmap.write_i8(0); wmap.write_i8(1); wmap.write_i8(1); wmap.write_i8(0);
    wmap.write_utf("Dao Kame"); wmap.write_i8(1); wmap.write_i16(120); wmap.write_i16(240);
    wmap.write_u8(0); wmap.write_u8(0); wmap.write_u8(0); wmap.write_u8(0); wmap.write_u8(0); wmap.write_i8(0);
    let _ = sock.write_all(&encode_frame(&mut tx, Cmd::MAP_INFO, &wmap.into_bytes())).await;

    while let Ok(p) = read_client_pkt(&mut sock, &mut rx).await {
        if p.cmd == Cmd::FINISH_LOAD_MAP { break; }
        if p.cmd == Cmd::NOT_MAP && p.data.first().copied().map(|b| b as i8) == Some(SubNotMap::REQUEST_MAP_TEMPLATE) {
            let mut w_tpl = BinaryWriter::new();
            w_tpl.write_i8(SubNotMap::REQUEST_MAP_TEMPLATE);
            w_tpl.write_u8(24);
            w_tpl.write_u8(16);
            w_tpl.write_raw(&vec![1u8; 24 * 16]);
            let _ = sock.write_all(&encode_frame(&mut tx, Cmd::NOT_MAP, &w_tpl.into_bytes())).await;
            break;
        }
    }
    sleep(Duration::from_millis(200)).await;
}

pub async fn run_selftest() -> Result<String, String> {
    // 1. Fail-closed invalid proxy check
    let mut bad_cfg = ModConfig::new();
    bad_cfg.proxy_spec = "socks5://bad-proxy-no-port".into();
    let world = SharedWorld::load(std::path::Path::new("nonexistent_nrb_selftest"));
    if build_nrb_runtime(Arc::clone(&world), bad_cfg).is_ok() {
        return Err("expected fail-closed rejection on invalid proxy".into());
    }

    // 2. Two-session loopback test with NrbWishPlugin registered
    let ln = TcpListener::bind("127.0.0.1:0").await.map_err(|e| e.to_string())?;
    let port = ln.local_addr().map_err(|e| e.to_string())?.port();
    let srv = tokio::spawn(async move {
        for seq in 0..2 {
            if let Ok((s, _)) = ln.accept().await {
                tokio::spawn(serve_mock(s, seq));
            }
        }
        sleep(Duration::from_millis(300)).await;
    });

    let mut handles = Vec::new();
    let mut _stop_txs = Vec::new();
    for seq in 0..2 {
        let mut cfg = ModConfig::new();
        cfg.account_id = format!("nrb_{}", seq);
        cfg.username = format!("u_{}", seq);
        cfg.password = format!("p_{}", seq);
        cfg.server_index = -1;
        cfg.custom_host = "127.0.0.1".into();
        cfg.custom_port = port;
        let (tx, rx) = oneshot::channel();
        _stop_txs.push(tx);
        let w = Arc::clone(&world);
        handles.push(tokio::spawn(async move {
            run_nrb_session(w, cfg, rx, true, Some(Duration::from_secs(15))).await
        }));
    }
    let mut ok = 0;
    for h in handles {
        if let Ok(SessionOutcome::InWorld { map_id, .. }) = h.await {
            if map_id == 5 { ok += 1; }
        }
    }
    let _ = tokio::time::timeout(Duration::from_secs(3), srv).await;
    if ok != 2 {
        return Err(format!("expected 2/2 InWorld at Map 5, got {}", ok));
    }
    Ok("NRB_SWARM_SELFTEST: PASS (sessions=2/2 InWorld@Map5, proxy_fail_closed=true)".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn nrb_swarm_selftest_passes() {
        let msg = run_selftest().await.expect("nrb swarm selftest");
        assert!(msg.contains("NRB_SWARM_SELFTEST: PASS"));
    }
}
