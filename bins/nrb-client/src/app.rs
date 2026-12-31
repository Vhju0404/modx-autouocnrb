//! `ClientApp`: Hosts the 1-to-1 translated `nro_game::GameApp` (`src lite` -> Pure Rust)
//! + `ModBridge` (`NrbWishPlugin` + `MapRouter` + `SurvivalGuard` + `ModIpc`)
//! + `Win32DibPresenter` (`BitBlt` / `StretchDIBits`).

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use nro_core::IpcHostAction;
use nro_game::{GameApp, LaunchOptions};
use nro_modkit::{EcoMode, ModConfig};
use nro_render::Win32DibPresenter;
use nro_state::ServerList;
use nro_world::SharedWorld;

use crate::mod_bridge::ModBridge;

pub const DEFAULT_WIDTH: i32 = 480;
pub const DEFAULT_HEIGHT: i32 = 320;

#[derive(Debug, Clone)]
pub struct ClientCliOptions {
    pub config: ModConfig,
    pub assets_dir: Option<PathBuf>,
    pub width: i32,
    pub height: i32,
    pub zoom: i32,
    pub selftest: bool,
    pub smoke_window_ms: Option<u64>,
}

impl ClientCliOptions {
    pub fn parse(args: &[String]) -> Self {
        Self::parse_with_stdin(args, None)
    }

    pub fn parse_with_stdin(args: &[String], stdin_override: Option<&str>) -> Self {
        let mut config = ModConfig::new();
        if let Some(payload) = stdin_override {
            config.parse_args_with_stdin_payload(args, Some(payload));
        } else {
            config.parse_args(args);
        }

        let mut assets_dir: Option<PathBuf> = None;
        let mut width = DEFAULT_WIDTH;
        let mut height = DEFAULT_HEIGHT;
        let mut zoom_override: Option<i32> = None;
        let mut selftest = false;
        let mut smoke_window_ms: Option<u64> = None;

        let mut i = 0usize;
        while i < args.len() {
            let arg = args[i].as_str();
            let next = |idx: &mut usize| -> Option<&str> {
                if *idx + 1 < args.len() {
                    *idx += 1;
                    Some(args[*idx].as_str())
                } else {
                    None
                }
            };
            match arg {
                "--server" => {
                    if let Some(v) = next(&mut i) {
                        if let Some(idx) = ServerList::index_of_id(v) {
                            config.server_index = idx as i32;
                        } else if let Ok(num) = v.trim().parse::<i32>() {
                            config.server_index = num;
                        }
                    }
                }
                "--assets" => {
                    if let Some(v) = next(&mut i) {
                        if !v.trim().is_empty() {
                            assets_dir = Some(PathBuf::from(v.trim()));
                        }
                    }
                }
                "--eco" | "--eco-mode" => {
                    if let Some(v) = next(&mut i) {
                        config.initial_eco_mode = nro_modkit::EcoRender::parse(v, EcoMode::Full);
                    }
                }
                "--width" => {
                    if let Some(v) = next(&mut i) {
                        width = nro_modkit::parse_int(v, DEFAULT_WIDTH).clamp(320, 2560);
                    }
                }
                "--height" => {
                    if let Some(v) = next(&mut i) {
                        height = nro_modkit::parse_int(v, DEFAULT_HEIGHT).clamp(240, 1440);
                    }
                }
                "--zoom" => {
                    if let Some(v) = next(&mut i) {
                        zoom_override = Some(nro_modkit::parse_int(v, 1).clamp(1, 4));
                    }
                }
                "--selftest" => selftest = true,
                "--smoke-window-ms" => {
                    if let Some(v) = next(&mut i) {
                        smoke_window_ms = Some(v.trim().parse::<u64>().unwrap_or(200).clamp(20, 10_000));
                    }
                }
                _ => {}
            }
            i += 1;
        }

        // Auto-pick crisp 1x logical zoom on compact QLTK tabs (<720x480) and 2x on desktop sizes.
        let zoom = zoom_override.unwrap_or_else(|| if width < 720 || height < 480 { 1 } else { 2 });

        Self {
            config,
            assets_dir,
            width,
            height,
            zoom,
            selftest,
            smoke_window_ms,
        }
    }
}

pub fn resolve_assets_dir(explicit: Option<&PathBuf>) -> Option<PathBuf> {
    if let Some(p) = explicit {
        if p.join("files").is_dir() {
            return Some(p.clone());
        }
    }
    let mut candidates = vec![
        PathBuf::from("assets"),
        PathBuf::from("game/assets"),
        PathBuf::from("../assets"),
        PathBuf::from("../../assets"),
        PathBuf::from("nro-client-v250-base/assets"),
        PathBuf::from("../nro-client-v250-base/assets"),
        PathBuf::from("../../nro-client-v250-base/assets"),
        PathBuf::from("../../../nro-client-v250-base/assets"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        let mut cur = exe.parent();
        for _ in 0..5 {
            if let Some(dir) = cur {
                candidates.push(dir.join("assets"));
                candidates.push(dir.join("game").join("assets"));
                candidates.push(dir.join("nro-client-v250-base").join("assets"));
                cur = dir.parent();
            } else {
                break;
            }
        }
    }
    candidates.into_iter().find(|c| c.join("files").is_dir())
}

pub enum WindowCommand {
    Show,
    Hide,
    Resize(i32, i32),
    Quit,
}

pub struct ClientApp {
    pub game: GameApp,
    pub bridge: ModBridge,
    pub presenter: Win32DibPresenter,
    pub window_title: String,
    pub start_hidden: bool,
    pub visible: bool,
    pub client_w: i32,
    pub client_h: i32,
    pub frame_tick: u64,
    pub started_at: Instant,
    temp_rms_dir: PathBuf,
}

impl ClientApp {
    pub fn new(opts: &ClientCliOptions, connect_io: bool) -> Result<Self, String> {
        let assets_dir = resolve_assets_dir(opts.assets_dir.as_ref())
            .ok_or_else(|| "assets/files directory not found (pass --assets <dir>)".to_string())?;

        // Per-PID isolated RMS directory prevents multi-tab account/cache races.
        let temp_rms_dir = std::env::temp_dir().join(format!("nro_nrb_rms_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_rms_dir);
        let _ = fs::create_dir_all(&temp_rms_dir);

        let world = SharedWorld::load(&assets_dir);
        let bridge = ModBridge::new(world, opts.config.clone(), connect_io);

        // Always pin canonical (host, port) from SSOT `ServerList` (`dragonsuper3.teamobi.com:17001` for Super 3)
        // so empty per-PID RMS / NRlink3 index drift (17 vs 21) or dead `server_extra.php` IPs can NEVER hijack connect!
        let resolved_sv = opts.config.get_server();
        let server_index = if opts.config.server_index >= 0 {
            Some(opts.config.server_index)
        } else {
            None
        };
        let host_override = if !resolved_sv.host.trim().is_empty() {
            Some(resolved_sv.host.clone())
        } else {
            None
        };
        let port_override = if resolved_sv.port > 0 {
            Some(resolved_sv.port as i32)
        } else {
            None
        };
        let proxy = if !opts.config.proxy_spec.is_empty() {
            Some(opts.config.proxy_spec.clone())
        } else {
            None
        };
        let (username, password) = if connect_io && !opts.config.username.is_empty() {
            (Some(opts.config.username.clone()), Some(opts.config.password.clone()))
        } else {
            (None, None)
        };

        let launch = LaunchOptions {
            assets_dir,
            rms_dir: Some(temp_rms_dir.clone()),
            width: opts.width,
            height: opts.height,
            zoom: opts.zoom,
            server_index,
            host_override,
            port_override,
            proxy,
            username,
            password,
            is_guest: false,
            managed_mode: opts.config.managed_mode,
            eco_mode: matches!(opts.config.initial_eco_mode, EcoMode::Lite | EcoMode::Grid),
            blackout: opts.config.initial_eco_mode == EcoMode::Blackout,
            mask_credentials: opts.config.mask_credentials,
        };

        let game = GameApp::boot(launch)?;
        let presenter = Win32DibPresenter::new();

        let title = if opts.config.window_title.trim().is_empty() {
            let sv = opts.config.get_server().name;
            if opts.config.username.is_empty() {
                format!("MODX-NRB | {}", sv)
            } else {
                format!("MODX-NRB | {} | {}", opts.config.username, sv)
            }
        } else {
            opts.config.window_title.clone()
        };

        Ok(Self {
            game,
            bridge,
            presenter,
            window_title: title,
            start_hidden: opts.config.start_hidden,
            visible: !opts.config.start_hidden,
            client_w: opts.width,
            client_h: opts.height,
            frame_tick: 0,
            started_at: Instant::now(),
            temp_rms_dir,
        })
    }

    pub fn target_tick_ms(&self) -> u64 {
        let fps = self.bridge.host.config.target_fps.clamp(10, 60) as u64;
        if self.visible { (1000 / fps).clamp(16, 100) } else { 50 }
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        self.bridge.host.visible = visible;
    }

    pub fn set_measured_fps(&mut self, fps: u32) {
        self.bridge.measured_fps = fps;
    }

    pub fn toggle_hud(&mut self) {
        self.bridge.show_hud = !self.bridge.show_hud;
    }

    pub fn frame_size(&self) -> (i32, i32) {
        self.game.frame_size()
    }

    pub fn map_client_to_frame(&self, raw_x: i32, raw_y: i32) -> (i32, i32) {
        let (fw, fh) = self.game.frame_size();
        if self.client_w > 0 && self.client_h > 0 && (self.client_w != fw || self.client_h != fh) {
            let fx = (raw_x * fw / self.client_w).clamp(0, (fw - 1).max(0));
            let fy = (raw_y * fh / self.client_h).clamp(0, (fh - 1).max(0));
            return (fx, fy);
        }
        (raw_x, raw_y)
    }

    pub fn set_client_size(&mut self, w: i32, h: i32) {
        if w > 0 && h > 0 {
            self.client_w = w;
            self.client_h = h;
        }
    }

    pub fn handle_pointer_pressed(&mut self, x: i32, y: i32) {
        let (fx, fy) = self.map_client_to_frame(x, y);
        self.game.pointer_pressed(fx, fy);
    }

    pub fn handle_pointer_released(&mut self, x: i32, y: i32) {
        let (fx, fy) = self.map_client_to_frame(x, y);
        self.game.pointer_released(fx, fy);
    }

    pub fn handle_pointer_moved(&mut self, x: i32, y: i32, dragging: bool) {
        let (fx, fy) = self.map_client_to_frame(x, y);
        self.game.pointer_moved(fx, fy);
        if dragging {
            self.game.pointer_dragged(fx, fy);
        }
    }

    pub fn handle_mouse_wheel(&mut self, delta: i32) {
        self.game.mouse_wheel(delta);
    }

    pub fn handle_key_down(&mut self, vk: u32, is_repeat: bool, shift: bool) {
        self.game.win32_key_down(vk, is_repeat, shift);
    }

    pub fn handle_key_up(&mut self, vk: u32) {
        self.game.win32_key_up(vk);
    }

    pub fn handle_char(&mut self, ch: char) {
        if ch.is_control() || ch == '\u{7f}' {
            return;
        }
        let mut buf = [0u8; 4];
        self.game.text_input(ch.encode_utf8(&mut buf));
    }

    pub fn clear_held_keys(&mut self) {
        self.game.clear_held_keys();
    }

    pub fn step_logic(&mut self) -> Vec<WindowCommand> {
        self.frame_tick = self.frame_tick.wrapping_add(1);
        let now_ms = self.started_at.elapsed().as_millis() as i64;
        let alive = self.game.tick();
        let connected = nro_game::platform::Session_ME::get_HandshakeComplete();
        let (ipc_actions, main_disc) = self.bridge.tick(self.frame_tick, now_ms, connected);
        if main_disc {
            self.game.reset_auto_login_for_reconnect();
        }

        let mut cmds = Vec::new();
        for act in ipc_actions {
            match act {
                IpcHostAction::Show => cmds.push(WindowCommand::Show),
                IpcHostAction::Hide => cmds.push(WindowCommand::Hide),
                IpcHostAction::Resize(w, h) => cmds.push(WindowCommand::Resize(w, h)),
                IpcHostAction::Stop => cmds.push(WindowCommand::Quit),
            }
        }
        if !alive {
            cmds.push(WindowCommand::Quit);
        }
        cmds
    }

    pub fn render_and_copy(&mut self) -> (f64, f64) {
        let t0 = Instant::now();
        self.game.render();
        let paint_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let t1 = Instant::now();
        self.game.with_frame_pixels(|px, w, h| {
            self.presenter.copy_from_argb32(px, w, h);
        });
        (paint_ms, t1.elapsed().as_secs_f64() * 1000.0)
    }

    pub fn step_and_render(&mut self) -> Vec<WindowCommand> {
        let cmds = self.step_logic();
        self.render_and_copy();
        cmds
    }

    pub fn present_to_hdc(&self, hdc: isize, dest_w: i32, dest_h: i32) -> bool {
        self.presenter.present_hdc(hdc, dest_w, dest_h)
    }

    pub fn present_to_hwnd(&self, hwnd: isize) -> bool {
        self.presenter.present_hwnd(hwnd, self.client_w, self.client_h)
    }

    pub fn shutdown(&mut self) {
        self.bridge.shutdown();
        self.game.shutdown();
        let _ = fs::remove_dir_all(&self.temp_rms_dir);
    }
}

pub fn run_selftest(opts: &ClientCliOptions) -> Result<String, String> {
    let mut cfg = opts.config.clone();
    cfg.start_hidden = true;
    let st_opts = ClientCliOptions {
        config: cfg,
        assets_dir: opts.assets_dir.clone(),
        width: 480,
        height: 320,
        zoom: 1,
        selftest: true,
        smoke_window_ms: opts.smoke_window_ms,
    };

    let mut app = ClientApp::new(&st_opts, false)?;
    for _ in 0..20 {
        app.step_and_render();
    }
    if !app.presenter.is_ready() {
        app.shutdown();
        return Err("Win32DibPresenter failed to initialize DIB".to_string());
    }

    let (w, h) = app.frame_size();
    let mut non_black = 0usize;
    let mut first_rgb = None;
    let mut varied = false;
    for y in (0..h).step_by(8) {
        for x in (0..w).step_by(8) {
            if let Some(px) = app.presenter.read_dib_pixel(x, y) {
                let rgb = px & 0x00FF_FFFF;
                if rgb != 0 {
                    non_black += 1;
                }
                match first_rgb {
                    None => first_rgb = Some(rgb),
                    Some(v) if v != rgb => varied = true,
                    _ => {}
                }
            }
        }
    }
    if non_black == 0 || !varied {
        app.shutdown();
        return Err(format!("GameCanvas rendered blank frame (non_black={}, varied={})", non_black, varied));
    }

    let target_dc = app.presenter.mem_dc();
    if target_dc == 0
        || !app.presenter.present_hdc(target_dc, w, h)
        || !app.presenter.present_hdc(target_dc, w + 80, h + 40)
    {
        app.shutdown();
        return Err("Win32DibPresenter BitBlt/StretchDIBits failed".to_string());
    }

    let snap = app.game.snapshot();
    let plugins = app.bridge.host.plugin_count();
    app.shutdown();
    Ok(format!(
        "NRB_CLIENT_SELFTEST: PASS (engine=nro-game-1to1, screen={}, dib={}x{}, non_black={}, plugins={})",
        snap.screen, w, h, non_black, plugins
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nrb_client_selftest_passes() {
        let opts = ClientCliOptions::parse(&["nro-nrb-client".into(), "--selftest".into()]);
        let msg = run_selftest(&opts).expect("selftest should pass");
        assert!(msg.contains("NRB_CLIENT_SELFTEST: PASS"));
        assert!(msg.contains("engine=nro-game-1to1"));
    }
}
