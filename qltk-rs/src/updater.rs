//! Startup & on-demand update checker + launcher for `update.exe`.
//! Checks `antibug.online/api/bootstrap` first (Cloudflare Edge, zero GitHub 60/h rate-limit),
//! falling back to `api.github.com/repos/Vhju0404/modx-autouocnrb/releases/latest`.

use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::Value;

use crate::winhttp::http_request;

pub const APP_VERSION: &str = "1.1.1";
pub const PORTAL_BOOTSTRAP_URL: &str = "https://antibug.online/api/bootstrap";
pub const PORTAL_DIRECT_DL_URL: &str = "https://antibug.online/dl/auto-uoc-nrb";
pub const GITHUB_LATEST_API_URL: &str =
    "https://api.github.com/repos/Vhju0404/modx-autouocnrb/releases/latest";
const BROWSER_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub latest_tag: String,
    pub download_url: String,
    pub notes: String,
    pub size_mb: String,
}

/// Parse `"v1.1.2"`, `"1.1.2-test"`, `"1.1"` into comparable `(major, minor, patch)`.
pub fn parse_semver(raw: &str) -> Option<(u32, u32, u32)> {
    let s = raw.trim().trim_start_matches(|c: char| c == 'v' || c == 'V');
    let core = s.split(|c: char| c == '-' || c == '+' || c.is_whitespace()).next()?;
    let mut parts = core.split('.');
    let maj: u32 = parts.next()?.parse().ok()?;
    let min: u32 = parts.next().unwrap_or("0").parse().ok()?;
    let pat: u32 = parts.next().unwrap_or("0").parse().ok()?;
    Some((maj, min, pat))
}

/// Returns `true` strictly when `remote_tag` is newer than `current_ver`.
pub fn is_newer_version(current_ver: &str, remote_tag: &str) -> bool {
    match (parse_semver(current_ver), parse_semver(remote_tag)) {
        (Some(cur), Some(rem)) => rem > cur,
        _ => false,
    }
}

pub fn parse_portal_bootstrap_update(body: &[u8]) -> Option<UpdateInfo> {
    let val: Value = serde_json::from_slice(body).ok()?;
    let tools = val.get("tools")?.as_array()?;
    let tool = tools
        .iter()
        .find(|t| t.get("id").and_then(|v| v.as_str()) == Some("auto-uoc-nrb"))?;
    let tag = tool
        .get("latestVersion")
        .or_else(|| tool.get("fallbackVersion"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if tag.is_empty() {
        return None;
    }
    let dl = tool
        .get("latestAsset")
        .and_then(|a| a.get("downloadUrl"))
        .and_then(|v| v.as_str())
        .filter(|u| u.starts_with("https://"))
        .unwrap_or(PORTAL_DIRECT_DL_URL)
        .to_string();
    let notes = tool
        .get("tagline")
        .or_else(|| tool.get("summary"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let size_mb = tool
        .get("latestAsset")
        .and_then(|a| a.get("sizeMB"))
        .or_else(|| tool.get("fallbackSizeMB"))
        .and_then(|v| v.as_f64())
        .map(|m| format!("{:.2} MB", m))
        .unwrap_or_default();
    Some(UpdateInfo {
        latest_tag: tag,
        download_url: dl,
        notes,
        size_mb,
    })
}

pub fn parse_github_release_update(body: &[u8]) -> Option<UpdateInfo> {
    let val: Value = serde_json::from_slice(body).ok()?;
    let tag = val.get("tag_name")?.as_str()?.trim().to_string();
    if tag.is_empty() {
        return None;
    }
    let mut dl = String::new();
    let mut size_mb = String::new();
    if let Some(assets) = val.get("assets").and_then(|v| v.as_array()) {
        for a in assets {
            let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let url = a
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if name.to_ascii_lowercase().ends_with(".zip") && url.starts_with("https://") {
                dl = url.to_string();
                if let Some(sz) = a.get("size").and_then(|v| v.as_u64()) {
                    size_mb = format!("{:.2} MB", (sz as f64) / (1024.0 * 1024.0));
                }
                break;
            }
        }
    }
    if dl.is_empty() {
        dl = PORTAL_DIRECT_DL_URL.to_string();
    }
    let notes = val
        .get("name")
        .or_else(|| val.get("body"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    Some(UpdateInfo {
        latest_tag: tag,
        download_url: dl,
        notes,
        size_mb,
    })
}

/// Fetches latest published release metadata (never blocks UI; meant for background thread).
pub fn fetch_latest_release() -> Result<UpdateInfo, String> {
    let hdrs = [("Accept", "application/json"), ("User-Agent", BROWSER_UA)];
    if let Ok(resp) = http_request("GET", PORTAL_BOOTSTRAP_URL, &hdrs, &[], 5_000, 512 * 1024) {
        if resp.status_code == 200 {
            if let Some(info) = parse_portal_bootstrap_update(&resp.body) {
                return Ok(info);
            }
        }
    }
    let gh_hdrs = [
        ("Accept", "application/vnd.github+json"),
        ("User-Agent", BROWSER_UA),
    ];
    let resp = http_request("GET", GITHUB_LATEST_API_URL, &gh_hdrs, &[], 6_000, 512 * 1024)?;
    if resp.status_code != 200 {
        return Err(format!("Máy chủ trả HTTP {}", resp.status_code));
    }
    parse_github_release_update(&resp.body)
        .ok_or_else(|| "Không đọc được thông tin phiên bản mới".to_string())
}

/// Check if an update strictly newer than `APP_VERSION` is available.
pub fn check_for_update() -> Result<Option<UpdateInfo>, String> {
    let info = fetch_latest_release()?;
    if is_newer_version(APP_VERSION, &info.latest_tag) {
        Ok(Some(info))
    } else {
        Ok(None)
    }
}

/// Spawn standalone `update.exe` detached from our Job Object so it survives QLTK shutdown.
pub fn spawn_updater_detached(base_dir: &Path, info: Option<&UpdateInfo>) -> Result<(), String> {
    let updater_exe = base_dir.join("update.exe");
    if !updater_exe.is_file() {
        return Err("Không tìm thấy file update.exe cùng thư mục QLTK!".into());
    }
    let mut cmd = Command::new(&updater_exe);
    cmd.args([
        "--pid",
        &std::process::id().to_string(),
        "--dir",
        &base_dir.to_string_lossy(),
        "--relaunch",
        "ModX_HTeam_AutoUocNRB.exe",
    ]);
    if let Some(u) = info {
        if u.download_url.starts_with("https://") {
            cmd.args(["--url", &u.download_url]);
        }
        if !u.latest_tag.is_empty() {
            cmd.args(["--version", &u.latest_tag]);
        }
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS | CREATE_BREAKAWAY_FROM_JOB | CREATE_NEW_PROCESS_GROUP
        cmd.creation_flags(0x0000_0200);
    }
    cmd.spawn()
        .map_err(|e| format!("Không khởi chạy được update.exe: {}", e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_v_prefix_and_prerelease() {
        assert!(is_newer_version("1.1.0", "v1.1.1"));
        assert!(is_newer_version("1.1.1", "v1.2.0"));
        assert!(is_newer_version("1.1.1", "2.0.0"));
        assert!(!is_newer_version("1.1.1", "v1.1.1"));
        assert!(!is_newer_version("1.1.1", "v1.1.0"));
        assert!(!is_newer_version("1.1.1", "v1.0.9"));
        assert!(is_newer_version("1.1.0", "v1.1.1-test"));
    }

    #[test]
    fn parses_portal_bootstrap_and_github_release_payloads() {
        let portal = br#"{"tools":[{"id":"auto-uoc-nrb","latestVersion":"v1.1.2","tagline":"Fix Super 3","fallbackSizeMB":34.5,"latestAsset":{"downloadUrl":"https://github.com/Vhju0404/modx-autouocnrb/releases/download/v1.1.2/ModX_HTeam_AutoUocNRB_v112_Public.zip","sizeMB":34.52}}]}"#;
        let u1 = parse_portal_bootstrap_update(portal).expect("portal parse");
        assert_eq!(u1.latest_tag, "v1.1.2");
        assert!(u1.download_url.contains("v1.1.2"));
        assert_eq!(u1.size_mb, "34.52 MB");

        let gh = br#"{"tag_name":"v1.1.3","name":"MOD X Auto NRB v1.1.3","assets":[{"name":"ModX_HTeam_AutoUocNRB_v113_Public.zip","size":36700160,"browser_download_url":"https://github.com/Vhju0404/modx-autouocnrb/releases/download/v1.1.3/ModX_HTeam_AutoUocNRB_v113_Public.zip"}]}"#;
        let u2 = parse_github_release_update(gh).expect("gh parse");
        assert_eq!(u2.latest_tag, "v1.1.3");
        assert_eq!(u2.size_mb, "35.00 MB");
    }
}
