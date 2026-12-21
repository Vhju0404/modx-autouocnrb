//! Pure Rust HTTP/1.1 embedded frontend server (`127.0.0.1:20345`).

use std::sync::Arc;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::http_api::dispatch_api;
use crate::http_api_extra::{build_history_csv, handle_check_proxies_async};
use crate::manager::AppManager;

const INDEX_HTML: &str = include_str!("../../frontend/index.html");
const CSS_STYLE: &str = include_str!("../../frontend/css/style.css");
const CSS_COMPONENTS: &str = include_str!("../../frontend/css/components.css");
const CSS_MODALS: &str = include_str!("../../frontend/css/modals.css");
const JS_API: &str = include_str!("../../frontend/js/api.js");
const JS_STATE: &str = include_str!("../../frontend/js/state.js");
const JS_TAB_ACCOUNTS: &str = include_str!("../../frontend/js/tab_accounts.js");
const JS_TAB_NRB_CONFIG: &str = include_str!("../../frontend/js/tab_nrb_config.js");
const JS_TAB_PROXIES: &str = include_str!("../../frontend/js/tab_proxies.js");
const JS_TAB_HISTORY: &str = include_str!("../../frontend/js/tab_history.js");
const JS_TAB_SETTINGS: &str = include_str!("../../frontend/js/tab_settings.js");
const JS_MODALS: &str = include_str!("../../frontend/js/modals.js");
const JS_APP: &str = include_str!("../../frontend/js/app.js");

pub async fn run_http_server(mgr: Arc<AppManager>) {
    let addr = format!("127.0.0.1:{}", mgr.http_port);
    let Ok(ln) = TcpListener::bind(&addr).await else {
        mgr.push_log(format!("[HTTP] Không bind được {}", addr));
        return;
    };
    mgr.push_log(format!("[HTTP] Web QLTK sẵn sàng tại http://{}", addr));
    while let Ok((sock, _)) = ln.accept().await {
        let m = Arc::clone(&mgr);
        tokio::spawn(handle_http(m, sock));
    }
}

async fn handle_http(mgr: Arc<AppManager>, mut sock: TcpStream) {
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        match sock.read(&mut chunk).await {
            Ok(0) | Err(_) => return,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if buf.len() > 262_144 {
                    send_resp(&mut sock, 413, "text/plain", b"payload too large", None).await;
                    return;
                }
                if let Some(pos) = find_subslice(&buf, b"\r\n\r\n") {
                    break pos + 4;
                }
            }
        }
    };

    let head = String::from_utf8_lossy(&buf[..header_end]).into_owned();
    let mut lines = head.lines();
    let req_line = lines.next().unwrap_or("");
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_string();
    let full_target = parts.next().unwrap_or("/").to_string();

    let mut content_len = 0usize;
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse::<usize>().unwrap_or(0).min(1_048_576);
            }
        }
    }
    while buf.len() - header_end < content_len {
        match sock.read(&mut chunk).await {
            Ok(0) | Err(_) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    }
    let body = &buf[header_end..(header_end + content_len).min(buf.len())];
    let (path, query) = full_target.split_once('?').unwrap_or((&full_target, ""));

    if method == "GET" && path == "/api/history/export.csv" {
        let csv = build_history_csv(&mgr);
        send_resp(
            &mut sock,
            200,
            "text/csv; charset=utf-8",
            &csv,
            Some("attachment; filename=\"lich-su-uoc-nrb.csv\""),
        )
        .await;
        return;
    }

    if method == "POST" && path == "/api/proxies/check" {
        let (code, resp_json) = handle_check_proxies_async(&mgr).await;
        send_resp(&mut sock, code, "application/json; charset=utf-8", resp_json.as_bytes(), None).await;
        return;
    }

    if path.starts_with("/api/") {
        let m = Arc::clone(&mgr);
        let meth = method.clone();
        let p = path.to_string();
        let q = query.to_string();
        let b = body.to_vec();
        let (code, resp_json) = tokio::task::spawn_blocking(move || {
            dispatch_api(&m, &meth, &p, &q, &b)
        })
        .await
        .unwrap_or_else(|_| (500, r#"{"ok":false,"err":"api worker error"}"#.to_string()));
        send_resp(&mut sock, code, "application/json; charset=utf-8", resp_json.as_bytes(), None).await;
        return;
    }

    let (ct, payload) = match path {
        "/" | "/index.html" => ("text/html; charset=utf-8", INDEX_HTML.as_bytes()),
        "/css/style.css" => ("text/css; charset=utf-8", CSS_STYLE.as_bytes()),
        "/css/components.css" => ("text/css; charset=utf-8", CSS_COMPONENTS.as_bytes()),
        "/css/modals.css" => ("text/css; charset=utf-8", CSS_MODALS.as_bytes()),
        "/js/api.js" => ("application/javascript; charset=utf-8", JS_API.as_bytes()),
        "/js/state.js" => ("application/javascript; charset=utf-8", JS_STATE.as_bytes()),
        "/js/tab_accounts.js" => ("application/javascript; charset=utf-8", JS_TAB_ACCOUNTS.as_bytes()),
        "/js/tab_nrb_config.js" => ("application/javascript; charset=utf-8", JS_TAB_NRB_CONFIG.as_bytes()),
        "/js/tab_proxies.js" => ("application/javascript; charset=utf-8", JS_TAB_PROXIES.as_bytes()),
        "/js/tab_history.js" => ("application/javascript; charset=utf-8", JS_TAB_HISTORY.as_bytes()),
        "/js/tab_settings.js" => ("application/javascript; charset=utf-8", JS_TAB_SETTINGS.as_bytes()),
        "/js/modals.js" => ("application/javascript; charset=utf-8", JS_MODALS.as_bytes()),
        "/js/app.js" => ("application/javascript; charset=utf-8", JS_APP.as_bytes()),
        _ => {
            send_resp(&mut sock, 404, "text/plain", b"not found", None).await;
            return;
        }
    };
    send_resp(&mut sock, 200, ct, payload, None).await;
}

async fn send_resp(sock: &mut TcpStream, status: u16, ct: &str, body: &[u8], disp: Option<&str>) {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        413 => "Payload Too Large",
        _ => "Error",
    };
    let disp_hdr = disp
        .map(|d| format!("Content-Disposition: {}\r\n", d))
        .unwrap_or_default();
    let hdr = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\n{}Content-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        status, reason, ct, disp_hdr, body.len()
    );
    let _ = sock.write_all(hdr.as_bytes()).await;
    let _ = sock.write_all(body).await;
    let _ = sock.flush().await;
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}
