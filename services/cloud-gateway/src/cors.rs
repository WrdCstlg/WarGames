//! Loopback-only CORS origin validation and `OPTIONS` preflight middleware (`SE-4`).

use axum::{
    extract::Request,
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};

/// Validates that an `Origin` header targets strictly loopback (`localhost`, `127.0.0.1`, or `tauri.localhost`).
pub fn is_allowed_local_origin(origin: &str) -> bool {
    let Some(auth) = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
        .or_else(|| origin.strip_prefix("tauri://"))
    else {
        return false;
    };
    if auth.contains('/') || auth.contains('@') {
        return false;
    }
    let (host, port_opt) = auth
        .split_once(':')
        .map_or((auth, None), |(h, p)| (h, Some(p)));
    !port_opt.is_some_and(|p| p.parse::<u16>().is_err())
        && matches!(host, "localhost" | "127.0.0.1" | "tauri.localhost")
}

fn attach_cors_headers(headers: &mut HeaderMap, origin: &str) {
    if let Ok(val) = HeaderValue::from_str(origin) {
        let hv = HeaderValue::from_static;
        headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, val);
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            hv("GET, POST, OPTIONS"),
        );
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            hv("Content-Type, Accept"),
        );
        headers.insert(header::VARY, hv("Origin"));
    }
}

/// Enforces loopback-only CORS headers and `OPTIONS` preflight responses without external crates.
pub async fn local_cors_middleware(req: Request, next: Next) -> Response {
    let origin = req
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let allowed = origin.as_deref().filter(|o| is_allowed_local_origin(o));
    if req.method() == Method::OPTIONS {
        return match allowed {
            Some(orig) => {
                let mut resp = StatusCode::NO_CONTENT.into_response();
                attach_cors_headers(resp.headers_mut(), orig);
                resp
            }
            None => StatusCode::FORBIDDEN.into_response(),
        };
    }
    let mut resp = next.run(req).await;
    if let Some(orig) = allowed {
        attach_cors_headers(resp.headers_mut(), orig);
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_origin_validator_accepts_loopback_and_rejects_spoofed_hosts() {
        assert!(is_allowed_local_origin("http://localhost:5173"));
        assert!(is_allowed_local_origin("http://127.0.0.1:18088"));
        assert!(is_allowed_local_origin("http://tauri.localhost"));
        assert!(is_allowed_local_origin("tauri://localhost"));
        assert!(!is_allowed_local_origin("http://localhost.evil.com"));
        assert!(!is_allowed_local_origin("http://127.0.0.1.evil.com:5173"));
        assert!(!is_allowed_local_origin("https://evil.example.com"));
        assert!(!is_allowed_local_origin("*"));
    }
}
