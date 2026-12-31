//! Contract, Vault, Proxy, Item Search, Batch, History, and Lifecycle tests for `nrb-qltk`.

use std::path::PathBuf;

use crate::http_api::dispatch_api;
use crate::http_api_extra::build_history_csv;
use crate::items::{load_item_catalog, search_items};
use crate::manager::AppManager;
use crate::proxy::{normalize_proxy_spec, normalize_proxy_with_scheme};
use crate::store::SecretVault;

#[test]
fn vault_encrypts_and_roundtrips_without_plaintext() {
    let dir = std::env::temp_dir().join(format!("nrb_vault_test_{}", std::process::id()));
    let vault = SecretVault::open(&dir);
    let enc = vault.encrypt("my_secret_pw");
    assert!(enc.starts_with("v1:"));
    assert!(!enc.contains("my_secret_pw"));
    assert_eq!(vault.decrypt(&enc), "my_secret_pw");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn proxy_normalizer_enforces_fail_closed_matrix() {
    assert_eq!(normalize_proxy_spec("").unwrap(), "");
    assert_eq!(normalize_proxy_spec("1.2.3.4:8080").unwrap(), "http://1.2.3.4:8080");
    assert_eq!(
        normalize_proxy_spec("1.2.3.4:8080:u:p").unwrap(),
        "http://u:p@1.2.3.4:8080"
    );
    assert_eq!(
        normalize_proxy_with_scheme("1.2.3.4:1080:u:p", "socks5").unwrap(),
        "socks5://u:p@1.2.3.4:1080"
    );
    assert_eq!(
        normalize_proxy_spec("1.2.3.4:8080:user:pass:with:colons").unwrap(),
        "http://user:pass:with:colons@1.2.3.4:8080"
    );
    assert!(normalize_proxy_spec("socks5://1.2.3.4:1080").is_ok());
    assert!(normalize_proxy_spec("socks5://bad-no-port").is_err());
    assert!(normalize_proxy_spec("garbage-proxy").is_err());
}

#[test]
fn store_loads_utf8_bom_and_manager_avoids_id_collision_on_restart() {
    let dir = std::env::temp_dir().join(format!("nrb_bom_seq_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mgr1 = AppManager::new(dir.clone(), 0, 0);
    let (c1, _) = dispatch_api(
        &mgr1,
        "POST",
        "/api/accounts/import",
        "",
        br#"{"text":"alpha|pw1|0\nbeta|pw2|1","serverIndex":0}"#,
    );
    assert_eq!(c1, 200);
    let first_ids: Vec<String> = mgr1.snapshot_accounts().into_iter().map(|a| a.id).collect();
    assert_eq!(first_ids.len(), 2);
    assert_ne!(first_ids[0], first_ids[1]);

    // Rewrite state JSON with UTF-8 BOM (as PowerShell 5.1 Set-Content -Encoding UTF8 does).
    let state_path = dir.join("data").join("nrb_state.json");
    let raw = std::fs::read_to_string(&state_path).unwrap();
    let mut with_bom = Vec::with_capacity(raw.len() + 3);
    with_bom.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    with_bom.extend_from_slice(raw.as_bytes());
    std::fs::write(&state_path, &with_bom).unwrap();

    // Reloading in a fresh AppManager must preserve accounts AND never collide with existing IDs.
    let mgr2 = AppManager::new(dir.clone(), 0, 0);
    assert_eq!(mgr2.snapshot_accounts().len(), 2);
    let (c2, _) = dispatch_api(
        &mgr2,
        "POST",
        "/api/accounts/import",
        "",
        br#"{"text":"gamma|pw3|2","serverIndex":2}"#,
    );
    assert_eq!(c2, 200);
    let reloaded_ids: Vec<String> = mgr2.snapshot_accounts().into_iter().map(|a| a.id).collect();
    assert_eq!(reloaded_ids.len(), 3);
    assert_eq!(&reloaded_ids[..2], &first_ids[..]);
    assert!(!first_ids.contains(&reloaded_ids[2]), "new ID after restart must never collide: {:?}", reloaded_ids);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn item_catalog_finds_core_nrb_items() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let cat = load_item_catalog(&base);
    let hits = search_items(&cat, "1958", 10);
    assert!(!hits.is_empty());
    assert_eq!(hits[0].id, 1958);
    assert!(hits[0].name.to_lowercase().contains("ngọc rồng băng"));
}

#[test]
fn api_contract_import_edit_config_batch_proxy_and_history_csv() {
    let dir = std::env::temp_dir().join(format!("nrb_api_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mgr = AppManager::new(dir.clone(), 0, 0);

    let (c1, r1) = dispatch_api(
        &mgr,
        "POST",
        "/api/accounts/import",
        "",
        br#"{"text":"hero1|top_secret_pw|0","serverIndex":0}"#,
    );
    assert_eq!(c1, 200);
    assert!(r1.contains("\"added\":1"));

    let (c2, r2) = dispatch_api(&mgr, "GET", "/api/state", "", b"");
    assert_eq!(c2, 200);
    assert!(!r2.contains("top_secret_pw"), "password MUST never leak in /api/state");

    let val: serde_json::Value = serde_json::from_str(&r2).unwrap();
    let acc_id = val["accounts"][0]["id"].as_str().unwrap().to_string();

    // Edit account with blank password must preserve existing encrypted password
    let edit_body = serde_json::json!({
        "id": acc_id,
        "username": "hero1_renamed",
        "password": "",
        "serverIndex": 2,
        "proxySpec": "",
        "note": "nick chinh",
        "launchMode": "hidden",
        "targetFps": 20,
        "gameSpeed": 1.5
    })
    .to_string();
    let (ce, _) = dispatch_api(&mgr, "POST", "/api/accounts/edit", "", edit_body.as_bytes());
    assert_eq!(ce, 200);
    {
        let g = mgr.inner.lock().unwrap();
        let a = &g.data.accounts[0];
        assert_eq!(a.username, "hero1_renamed");
        assert_eq!(mgr.store.vault.decrypt(&a.password_enc), "top_secret_pw");
    }

    // Fixed zone ON + avoidBoss ON + sacred IDs 1958/925 must be normalized cleanly
    let body = serde_json::json!({
        "ids": [acc_id],
        "nrb": {
            "enabled": true,
            "fixedZoneEnabled": true,
            "fixedZone": 7,
            "avoidBoss": true,
            "wishMode": 1,
            "petKeepS3On": true,
            "petKeepS3Tpl": 6,
            "petKeepS4On": true,
            "petKeepS4Tpl": 19,
            "sellIds": [1958, 925, 100],
            "storeIds": [931, 457],
            "dropIds": [220, 221, 1958]
        },
        "targetFps": 15,
        "gameSpeed": 1.2
    })
    .to_string();
    let (c3, _) = dispatch_api(&mgr, "POST", "/api/accounts/config", "", body.as_bytes());
    assert_eq!(c3, 200);

    let (_, r4) = dispatch_api(&mgr, "GET", "/api/state", "", b"");
    let v4: serde_json::Value = serde_json::from_str(&r4).unwrap();
    let nrb = &v4["accounts"][0]["nrb"];
    assert_eq!(nrb["avoidBoss"], false);
    assert_eq!(nrb["sellIds"], serde_json::json!([100]));
    assert_eq!(nrb["storeIds"], serde_json::json!([457]));
    assert_eq!(nrb["dropIds"], serde_json::json!([220, 221]));

    // Wish 7 roundtrip contract across HTTP API + NrbConfig normalization
    let body_w7 = serde_json::json!({
        "ids": [acc_id],
        "nrb": {
            "enabled": true,
            "wishMode": 7,
            "wish7StopPowerB": 45,
            "preferWish6": false
        },
        "targetFps": 30,
        "gameSpeed": 1.0
    })
    .to_string();
    let (cw7, _) = dispatch_api(&mgr, "POST", "/api/accounts/config", "", body_w7.as_bytes());
    assert_eq!(cw7, 200);
    let (_, rw7) = dispatch_api(&mgr, "GET", "/api/state", "", b"");
    let vw7: serde_json::Value = serde_json::from_str(&rw7).unwrap();
    assert_eq!(vw7["accounts"][0]["nrb"]["wishMode"], 7);
    assert_eq!(vw7["accounts"][0]["nrb"]["wish7StopPowerB"], 45);
    assert_eq!(
        crate::gui::format_wish_short(&mgr.snapshot_accounts()[0].nrb),
        "Ước 7: Giảm 200tr SM (<= 45 tỉ)"
    );

    // Proxy import + even assign
    let (cp, _) = dispatch_api(
        &mgr,
        "POST",
        "/api/proxies/import",
        "",
        br#"{"text":"10.0.0.1:8080:u:p","defaultScheme":"socks5"}"#,
    );
    assert_eq!(cp, 200);
    let (ca, ra) = dispatch_api(&mgr, "POST", "/api/proxies/assign", "", br#"{"overwrite":true,"maxPerProxy":2}"#);
    assert_eq!(ca, 200);
    assert!(ra.contains("\"assigned\":1"));

    // History recording & CSV export
    mgr.record_history(&acc_id, "DONE", "Đạt TDHS + Khiên NL");
    let csv = String::from_utf8(build_history_csv(&mgr)).unwrap();
    assert!(csv.contains("hero1_renamed"));
    assert!(csv.contains("Đạt TDHS + Khiên NL"));

    // Batch toggle + stop_all turns off batch
    let (cb, _) = dispatch_api(&mgr, "POST", "/api/batch/start", "", br#"{"mode":"hidden","maxThreads":3,"fromIdx":1,"toIdx":0}"#);
    assert_eq!(cb, 200);
    assert!(mgr.snapshot_batch().running);
    mgr.stop_all();
    assert!(!mgr.snapshot_batch().running);
    assert_eq!(mgr.snapshot_accounts()[0].status, "stopped");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn intrinsic_persists_across_restart_and_survives_bulk_config_apply() {
    let dir = std::env::temp_dir().join(format!("nrb_intr_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mgr1 = AppManager::new(dir.clone(), 0, 0);
    let (c1, _) = dispatch_api(
        &mgr1,
        "POST",
        "/api/accounts/import",
        "",
        br#"{"text":"sp3_acc1|pw1|17\nsp3_acc2|pw2|17","serverIndex":17}"#,
    );
    assert_eq!(c1, 200);
    let accs = mgr1.snapshot_accounts();
    assert_eq!(accs.len(), 2);
    assert_eq!(accs[0].server_name, "Super 3");
    let id1 = accs[0].id.clone();
    let id2 = accs[1].id.clone();

    mgr1.record_intrinsic(&id1, "[Namek] Trị thương +45% tốc độ hồi phục", true);
    assert_eq!(
        mgr1.snapshot_accounts()[0].intrinsic,
        "[Namek] Trị thương +45% tốc độ hồi phục"
    );

    // Bulk apply config to both accounts must NEVER wipe acc1's received intrinsic or copy it to acc2
    let cfg_body = serde_json::json!({
        "ids": [id1, id2],
        "nrb": { "enabled": true, "wishMode": 2, "intrinsicTarget": "nm_heal", "intrinsicMinPct": 40 },
        "targetFps": 30,
        "gameSpeed": 1.0
    })
    .to_string();
    let (cc, _) = dispatch_api(&mgr1, "POST", "/api/accounts/config", "", cfg_body.as_bytes());
    assert_eq!(cc, 200);

    // Restart AppManager from disk -> received intrinsic MUST survive reload!
    let mgr2 = AppManager::new(dir.clone(), 0, 0);
    let snap2 = mgr2.snapshot_accounts();
    assert_eq!(snap2[0].intrinsic, "[Namek] Trị thương +45% tốc độ hồi phục");
    assert_eq!(snap2[1].intrinsic, "");
    let _ = std::fs::remove_dir_all(&dir);
}
