//! AES-256-GCM local secret vault (`data/.vault.key`) and atomic JSON state store.

use std::fs;
use std::path::{Path, PathBuf};

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use rand::RngCore;

use crate::model::{current_date_ymd, PersistedState};

pub struct SecretVault {
    key: [u8; 32],
}

impl SecretVault {
    pub fn open(data_dir: &Path) -> Self {
        let _ = fs::create_dir_all(data_dir);
        let key_path = data_dir.join(".vault.key");
        if let Ok(raw) = fs::read(&key_path) {
            if raw.len() == 32 {
                let mut key = [0u8; 32];
                key.copy_from_slice(&raw);
                return Self { key };
            }
        }
        let mut key = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut key);
        let _ = fs::write(&key_path, key);
        Self { key }
    }

    pub fn encrypt(&self, plain: &str) -> String {
        if plain.is_empty() || plain.starts_with("v1:") {
            return plain.to_string();
        }
        let cipher = Aes256Gcm::new_from_slice(&self.key).expect("aes256 key");
        let mut iv = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut iv);
        let Ok(ct) = cipher.encrypt(Nonce::from_slice(&iv), plain.as_bytes()) else {
            return String::new();
        };
        let mut blob = Vec::with_capacity(12 + ct.len());
        blob.extend_from_slice(&iv);
        blob.extend_from_slice(&ct);
        format!("v1:{}", base64::engine::general_purpose::STANDARD.encode(blob))
    }

    pub fn decrypt(&self, stored: &str) -> String {
        let Some(rest) = stored.strip_prefix("v1:") else {
            return stored.to_string();
        };
        let Ok(blob) = base64::engine::general_purpose::STANDARD.decode(rest.trim()) else {
            return String::new();
        };
        if blob.len() < 13 {
            return String::new();
        }
        let cipher = Aes256Gcm::new_from_slice(&self.key).expect("aes256 key");
        cipher
            .decrypt(Nonce::from_slice(&blob[..12]), &blob[12..])
            .ok()
            .and_then(|pt| String::from_utf8(pt).ok())
            .unwrap_or_default()
    }
}

pub struct StateStore {
    pub data_dir: PathBuf,
    pub state_path: PathBuf,
    pub vault: SecretVault,
}

impl StateStore {
    pub fn open(base_dir: &Path) -> Self {
        let data_dir = base_dir.join("data");
        let _ = fs::create_dir_all(&data_dir);
        let state_path = data_dir.join("nrb_state.json");
        let vault = SecretVault::open(&data_dir);
        Self { data_dir, state_path, vault }
    }

    pub fn load(&self) -> PersistedState {
        let mut st = fs::read_to_string(&self.state_path)
            .ok()
            .and_then(|s| serde_json::from_str::<PersistedState>(s.trim_start_matches('\u{feff}')).ok())
            .or_else(|| {
                let bak = self.state_path.with_extension("json.bak");
                fs::read_to_string(&bak)
                    .ok()
                    .and_then(|s| serde_json::from_str::<PersistedState>(s.trim_start_matches('\u{feff}')).ok())
            })
            .unwrap_or_default();
        let today = current_date_ymd();
        if st.last_daily_date != today {
            st.last_daily_date = today.clone();
            for acc in &mut st.accounts {
                if acc.nrb.daily_date != today {
                    acc.nrb.daily_date = today.clone();
                    acc.nrb.daily_wishes = 0;
                }
            }
        }
        st.default_nrb.normalize();
        for acc in &mut st.accounts {
            acc.nrb.normalize();
            acc.target_fps = acc.target_fps.clamp(10, 60);
            acc.game_speed = acc.game_speed.clamp(1.0, 4.0);
        }
        st
    }

    /// Atomic write (`temp -> backup -> rename`) to prevent corrupt state across crashes.
    pub fn save(&self, st: &PersistedState) -> Result<(), String> {
        let json = serde_json::to_string_pretty(st).map_err(|e| e.to_string())?;
        let tmp = self.state_path.with_extension("json.tmp");
        let bak = self.state_path.with_extension("json.bak");
        fs::write(&tmp, json.as_bytes()).map_err(|e| e.to_string())?;
        if self.state_path.exists() {
            let _ = fs::copy(&self.state_path, &bak);
            let _ = fs::remove_file(&self.state_path);
        }
        fs::rename(&tmp, &self.state_path).map_err(|e| e.to_string())
    }
}
