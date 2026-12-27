//! Persistence & validation helper for `dlg_nrb_config`.

#![cfg(windows)]

use nrb_plugin::{
    parse_id_list, NrbConfig, INTRINSIC_CATALOG, PET_SKILL_3_CHOICES, PET_SKILL_4_CHOICES,
};

use crate::gui::dlg_nrb_config::{NrbCfgCtx, WISH_RADIO_MODES};
use crate::proxy::{allocate_from_pool, normalize_proxy_spec};
use crate::win32_gui::{cb_get_sel, get_text, is_checked, msg_box, MB_ICONERROR, MB_OK};

pub(super) enum SaveScope {
    DefaultOnly,
    Targets,
    AllAccounts,
}

unsafe fn collect_nrb_from_ui(c: &NrbCfgCtx) -> (NrbConfig, i32, f64, String, bool, bool, String) {
    let mut wish_mode = 3u8;
    for (i, &mode) in WISH_RADIO_MODES.iter().enumerate() {
        if is_checked(c.rad_w[i]) {
            wish_mode = mode;
            break;
        }
    }
    let s3_idx = cb_get_sel(c.cb_s3).max(0) as usize;
    let s4_idx = cb_get_sel(c.cb_s4).max(0) as usize;
    let intr_idx = cb_get_sel(c.cb_intr).max(0) as usize;
    let mut nrb = NrbConfig {
        enabled: true,
        auto_open_pouch: is_checked(c.chk_open),
        auto_drop_timed: is_checked(c.chk_drop),
        prefer_wish6: is_checked(c.chk_w6),
        session_wish_limit: get_text(c.ed_limit).trim().parse::<u32>().unwrap_or(0),
        zone_low_pop: is_checked(c.chk_lowpop),
        fixed_zone_enabled: is_checked(c.chk_fixed),
        fixed_zone: get_text(c.ed_fixed).trim().parse::<i8>().unwrap_or(0),
        avoid_boss: is_checked(c.chk_boss),
        wish_mode,
        pet_keep_s3_on: is_checked(c.chk_s3),
        pet_keep_s3_tpl: PET_SKILL_3_CHOICES.get(s3_idx).map(|x| x.tpl_id).unwrap_or(8),
        pet_keep_s4_on: is_checked(c.chk_s4),
        pet_keep_s4_tpl: PET_SKILL_4_CHOICES.get(s4_idx).map(|x| x.tpl_id).unwrap_or(19),
        intrinsic_target: INTRINSIC_CATALOG
            .get(intr_idx)
            .map(|x| x.key.to_string())
            .unwrap_or_else(|| "nm_heal".into()),
        intrinsic_min_pct: get_text(c.ed_pct).trim().parse::<i32>().unwrap_or(15),
        wish7_stop_power_b: get_text(c.ed_w7_stop).trim().parse::<u32>().unwrap_or(0),
        sell_ids: parse_id_list(&get_text(c.ed_sell)),
        store_ids: parse_id_list(&get_text(c.ed_store)),
        drop_ids: parse_id_list(&get_text(c.ed_drop)),
        ..Default::default()
    };
    nrb.normalize();
    let fps = get_text(c.ed_fps).trim().parse::<i32>().unwrap_or(30).clamp(10, 60);
    let speed = get_text(c.ed_speed).trim().parse::<f64>().unwrap_or(1.0).clamp(1.0, 4.0);
    let mode = if cb_get_sel(c.cb_mode) == 1 { "visible".into() } else { "hidden".into() };
    let apply_px = is_checked(c.chk_px);
    let custom_mode = cb_get_sel(c.cb_px_mode) == 1;
    let custom_px = get_text(c.ed_px_custom).trim().to_string();
    (nrb, fps, speed, mode, apply_px, custom_mode, custom_px)
}

pub(super) unsafe fn commit_cfg(hwnd: isize, c: &NrbCfgCtx, scope: SaveScope) -> bool {
    let (nrb, fps, speed, mode, apply_px, custom_mode, custom_px) = collect_nrb_from_ui(c);
    let custom_norm = if apply_px && custom_mode {
        match normalize_proxy_spec(&custom_px) {
            Ok(p) => Some(p),
            Err(e) => {
                msg_box(hwnd, "Lỗi Proxy", &e, MB_OK | MB_ICONERROR);
                return false;
            }
        }
    } else {
        None
    };

    let mut pushed_ids = Vec::new();
    if let Ok(mut g) = c.mgr.inner.lock() {
        match scope {
            SaveScope::DefaultOnly => {
                g.data.default_nrb = nrb;
            }
            SaveScope::Targets | SaveScope::AllAccounts => {
                let all = matches!(scope, SaveScope::AllAccounts);
                if all {
                    g.data.default_nrb = nrb.clone();
                }
                let pool = g.data.proxies.clone();
                let mut used: Vec<String> = g.data.accounts.iter().map(|a| a.proxy_spec.clone()).collect();
                for acc in g.data.accounts.iter_mut() {
                    if !all && !c.target_ids.contains(&acc.id) {
                        continue;
                    }
                    let keep_daily = acc.nrb.daily_wishes;
                    let keep_total = acc.nrb.total_wishes;
                    let keep_w6 = acc.nrb.wish6_done;
                    let keep_cd = acc.nrb.next_wish_at_ms;
                    let keep_date = acc.nrb.daily_date.clone();
                    acc.nrb = nrb.clone();
                    acc.nrb.daily_wishes = keep_daily;
                    acc.nrb.total_wishes = keep_total;
                    acc.nrb.wish6_done = keep_w6;
                    acc.nrb.next_wish_at_ms = keep_cd;
                    acc.nrb.daily_date = keep_date;
                    acc.target_fps = fps;
                    acc.game_speed = speed;
                    acc.launch_mode = mode.clone();
                    if apply_px {
                        if let Some(ref p) = custom_norm {
                            acc.proxy_spec = p.clone();
                        } else if let Some(picked) = allocate_from_pool(&pool, &used) {
                            acc.proxy_spec = picked.clone();
                            used.push(picked);
                        }
                    }
                    pushed_ids.push(acc.id.clone());
                }
            }
        }
    }
    let _ = c.mgr.save_current();
    for id in pushed_ids {
        c.mgr.push_live_config(&id);
    }
    true
}
