//! Gateway network bind configuration and self-contained container healthcheck probe.

use std::io::{Read, Write};
use std::net::{AddrParseError, SocketAddr, TcpStream};
use std::time::Duration;

/// Default local-only bind address (`SE-4` least-exposure default when `POLEMOS_GATEWAY_BIND` is unset).
pub const DEFAULT_GATEWAY_BIND: &str = "127.0.0.1:8080";

/// Resolves the gateway socket address from `POLEMOS_GATEWAY_BIND`, failing closed on malformed input.
pub fn resolve_gateway_bind_addr(raw_env: Option<&str>) -> Result<SocketAddr, AddrParseError> {
    match raw_env {
        Some(raw) => raw.parse(),
        None => DEFAULT_GATEWAY_BIND.parse(),
    }
}

/// Executes a loopback HTTP `/healthz` probe against `port` for OCI container `HEALTHCHECK` without `curl`.
pub fn execute_local_healthcheck(port: u16) -> Result<(), String> {
    let target = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&target, Duration::from_secs(2))
        .map_err(|e| format!("healthcheck connect failed: {e}"))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .map_err(|e| format!("set_read_timeout failed: {e}"))?;
    stream
        .write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .map_err(|e| format!("healthcheck write failed: {e}"))?;

    let mut resp = String::new();
    stream
        .read_to_string(&mut resp)
        .map_err(|e| format!("healthcheck read failed: {e}"))?;

    if resp.starts_with("HTTP/1.1 200") && resp.contains("\"status\":\"ok\"") {
        Ok(())
    } else {
        Err(format!("unexpected healthcheck response: {resp}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_gateway_bind_addr_defaults_to_loopback_and_rejects_malformed_values() {
        assert_eq!(
            resolve_gateway_bind_addr(None),
            Ok(SocketAddr::from(([127, 0, 0, 1], 8080)))
        );
        assert_eq!(
            resolve_gateway_bind_addr(Some("0.0.0.0:9090")),
            Ok(SocketAddr::from(([0, 0, 0, 0], 9090)))
        );
        assert!(resolve_gateway_bind_addr(Some("")).is_err());
        assert!(resolve_gateway_bind_addr(Some("invalid-socket")).is_err());
    }
}
