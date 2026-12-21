//! Fail-closed proxy parser, normalizer, async TCP health checker, and Live pool allocator.

use std::time::{Duration, Instant};

use nro_modkit::{ModProxy, ProxyConfig};

use crate::model::ProxyEntry;

/// Converts `host:port`, `host:port:user:pass`, `http://...`, or `socks5://...` into canonical URL.
pub fn normalize_proxy_spec(raw: &str) -> Result<String, String> {
    normalize_proxy_with_scheme(raw, "http")
}

/// Same as `normalize_proxy_spec` but uses `default_scheme` (`"http"` or `"socks5"`) when scheme omitted.
pub fn normalize_proxy_with_scheme(raw: &str, default_scheme: &str) -> Result<String, String> {
    let t = raw.trim();
    if t.is_empty() {
        return Ok(String::new());
    }
    if t.contains("://") {
        ProxyConfig::parse(t)?;
        return Ok(t.to_string());
    }
    let scheme = if default_scheme.eq_ignore_ascii_case("socks5") { "socks5" } else { "http" };
    let parts: Vec<&str> = t.split(':').collect();
    let candidate = if parts.len() == 2 {
        format!("{}://{}:{}", scheme, parts[0].trim(), parts[1].trim())
    } else if parts.len() >= 4 {
        format!(
            "{}://{}:{}@{}:{}",
            scheme,
            parts[2].trim(),
            parts[3..].join(":").trim(),
            parts[0].trim(),
            parts[1].trim()
        )
    } else {
        return Err("Proxy sai định dạng (dùng host:port, host:port:user:pass, hoặc scheme://...)".into());
    };
    ProxyConfig::parse(&candidate)?;
    Ok(candidate)
}

pub fn proxy_scheme_label(raw: &str) -> String {
    let low = raw.trim().to_ascii_lowercase();
    if low.starts_with("socks5://") {
        "SOCKS5".into()
    } else {
        "HTTP".into()
    }
}

/// Allocates a live proxy from pool, preferring the least-used live entry.
pub fn allocate_from_pool(pool: &[ProxyEntry], used_specs: &[String]) -> Option<String> {
    allocate_from_pool_capped(pool, used_specs, usize::MAX)
}

/// Allocates a live proxy with optional per-proxy assignment cap (`0` = unlimited).
pub fn allocate_from_pool_capped(
    pool: &[ProxyEntry],
    used_specs: &[String],
    max_per_proxy: usize,
) -> Option<String> {
    let cap = if max_per_proxy == 0 { usize::MAX } else { max_per_proxy };
    let mut best: Option<(usize, String)> = None;
    for p in pool {
        if !p.live {
            continue;
        }
        let Ok(norm) = normalize_proxy_spec(&p.raw) else { continue };
        if norm.is_empty() {
            continue;
        }
        let count = used_specs.iter().filter(|u| *u == &norm).count();
        if count >= cap {
            continue;
        }
        match &best {
            None => best = Some((count, norm)),
            Some((best_c, _)) if count < *best_c => best = Some((count, norm)),
            _ => {}
        }
    }
    best.map(|(_, s)| s)
}

/// Performs real async HTTP CONNECT / SOCKS5 auth handshake check against TeaMobi endpoint.
pub async fn check_proxy_tcp(raw: &str, timeout_ms: u64) -> (bool, i32) {
    let Ok(cfg) = ProxyConfig::parse(raw) else {
        return (false, -1);
    };
    let dur = Duration::from_millis(timeout_ms.clamp(1_000, 12_000));
    let t0 = Instant::now();
    match ModProxy::connect_with_config(&cfg, "dragon1.teamobi.com", 14445, dur).await {
        Ok(stream) => {
            drop(stream);
            (true, t0.elapsed().as_millis().min(99_999) as i32)
        }
        Err(_) => (false, -1),
    }
}
