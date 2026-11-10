#![deny(clippy::disallowed_types)]
#![deny(clippy::float_cmp)]

//! Async `polemos-asset://` custom URI scheme handler supporting HTTP `206 Partial Content`
//! byte-range requests for local air-gapped `.pmtiles` and Cloud Optimized GeoTIFF (`.tif`) archives.
//! Enforces canonical Windows path sandboxing (normalizing `\\?\` extended-length prefixes) to reject `..` traversal.

use http::{header, Response, StatusCode};
use std::io::SeekFrom;
use std::path::{Component, Path, PathBuf};
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt};

/// Normalizes a canonicalized path by stripping the Windows `\\?\` extended-length prefix if present.
pub fn normalize_canonical_path(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        path.to_path_buf()
    }
}

/// Resolves a requested URI path against `sandbox_root`, rejecting any `..` parent traversal
/// or symlink escape outside the canonicalized sandbox directory.
pub fn resolve_sandboxed_asset_path(
    sandbox_root: &Path,
    uri_path: &str,
) -> Result<PathBuf, StatusCode> {
    let decoded = uri_path.trim_start_matches('/');
    if decoded.is_empty()
        || decoded.contains("..")
        || decoded.contains('\\')
        || decoded.contains("%2e")
        || decoded.contains("%2E")
    {
        return Err(StatusCode::FORBIDDEN);
    }

    let rel_path = Path::new(decoded);
    for comp in rel_path.components() {
        match comp {
            Component::Normal(_) => {}
            _ => return Err(StatusCode::FORBIDDEN),
        }
    }

    let canonical_root = std::fs::canonicalize(sandbox_root)
        .map(|p| normalize_canonical_path(&p))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let candidate = canonical_root.join(rel_path);
    let canonical_target = std::fs::canonicalize(&candidate)
        .map(|p| normalize_canonical_path(&p))
        .map_err(|_| StatusCode::NOT_FOUND)?;

    if !canonical_target.starts_with(&canonical_root) {
        return Err(StatusCode::FORBIDDEN);
    }

    Ok(canonical_target)
}

/// Parses an HTTP `Range: bytes=start-end` header against a known `file_len`.
pub fn parse_byte_range(range_header: &str, file_len: u64) -> Result<(u64, u64), StatusCode> {
    if file_len == 0 {
        return Err(StatusCode::RANGE_NOT_SATISFIABLE);
    }
    let spec = range_header
        .trim()
        .strip_prefix("bytes=")
        .ok_or(StatusCode::RANGE_NOT_SATISFIABLE)?;
    let (start_str, end_str) = spec
        .split_once('-')
        .ok_or(StatusCode::RANGE_NOT_SATISFIABLE)?;

    let start: u64 = start_str
        .trim()
        .parse()
        .map_err(|_| StatusCode::RANGE_NOT_SATISFIABLE)?;
    let end: u64 = if end_str.trim().is_empty() {
        file_len - 1
    } else {
        end_str
            .trim()
            .parse::<u64>()
            .map_err(|_| StatusCode::RANGE_NOT_SATISFIABLE)?
            .min(file_len - 1)
    };

    if start >= file_len || start > end {
        return Err(StatusCode::RANGE_NOT_SATISFIABLE);
    }
    Ok((start, end))
}

fn content_type_for_path(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("pmtiles") => "application/vnd.pmtiles",
        Some("tif") | Some("tiff") => "image/tiff",
        Some("json") => "application/json",
        _ => "application/octet-stream",
    }
}

/// Serves a local geospatial asset from `sandbox_root` asynchronously on Tokio,
/// supporting `Range: bytes=start-end` (`206 Partial Content`) and path-traversal protection.
pub async fn serve_asset_range(
    sandbox_root: &Path,
    uri_path: &str,
    range_header: Option<&str>,
) -> Response<Vec<u8>> {
    let resolved_path = match resolve_sandboxed_asset_path(sandbox_root, uri_path) {
        Ok(p) => p,
        Err(status) => {
            return Response::builder()
                .status(status)
                .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
                .body(format!("Asset access denied or not found ({status})").into_bytes())
                .expect("build error response");
        }
    };

    let mut file = match File::open(&resolved_path).await {
        Ok(f) => f,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(b"Asset not found".to_vec())
                .expect("build 404 response");
        }
    };

    let metadata = match file.metadata().await {
        Ok(m) => m,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(b"Failed to read asset metadata".to_vec())
                .expect("build 500 response");
        }
    };

    let file_len = metadata.len();
    let mime = content_type_for_path(&resolved_path);

    if let Some(range_str) = range_header {
        let (start, end) = match parse_byte_range(range_str, file_len) {
            Ok(bounds) => bounds,
            Err(status) => {
                return Response::builder()
                    .status(status)
                    .header(header::CONTENT_RANGE, format!("bytes */{file_len}"))
                    .body(Vec::new())
                    .expect("build 416 response");
            }
        };

        let slice_len = (end - start + 1) as usize;
        if file.seek(SeekFrom::Start(start)).await.is_err() {
            return Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Vec::new())
                .expect("build seek error response");
        }

        let mut buf = vec![0u8; slice_len];
        if file.read_exact(&mut buf).await.is_err() {
            return Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Vec::new())
                .expect("build read error response");
        }

        return Response::builder()
            .status(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_TYPE, mime)
            .header(header::ACCEPT_RANGES, "bytes")
            .header(
                header::CONTENT_RANGE,
                format!("bytes {start}-{end}/{file_len}"),
            )
            .header(header::CONTENT_LENGTH, slice_len.to_string())
            .body(buf)
            .expect("build 206 Partial Content response");
    }

    let mut full_buf = Vec::with_capacity(file_len as usize);
    if file.read_to_end(&mut full_buf).await.is_err() {
        return Response::builder()
            .status(StatusCode::INTERNAL_SERVER_ERROR)
            .body(Vec::new())
            .expect("build read error response");
    }

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, full_buf.len().to_string())
        .body(full_buf)
        .expect("build 200 OK response")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[tokio::test]
    async fn serves_http_206_partial_content_and_blocks_path_traversal() {
        let temp_dir = std::env::temp_dir().join(format!(
            "polemos_asset_test_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).expect("create sandbox temp dir");

        let pmtiles_path = temp_dir.join("theater_dem.pmtiles");
        let payload: Vec<u8> = (0u8..=255u8).collect();
        {
            let mut f = std::fs::File::create(&pmtiles_path).expect("create sample pmtiles");
            f.write_all(&payload).expect("write sample bytes");
        }

        // 1. Valid HTTP 206 Partial Content byte-range request
        let resp = serve_asset_range(
            &temp_dir,
            "/theater_dem.pmtiles",
            Some("bytes=16-31"),
        )
        .await;
        assert_eq!(resp.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(
            resp.headers()
                .get(header::ACCEPT_RANGES)
                .and_then(|v| v.to_str().ok()),
            Some("bytes")
        );
        assert_eq!(
            resp.headers()
                .get(header::CONTENT_RANGE)
                .and_then(|v| v.to_str().ok()),
            Some("bytes 16-31/256")
        );
        assert_eq!(resp.body().as_slice(), &payload[16..=31]);

        // 2. Reject Windows and POSIX path traversal attempts (`..`)
        for malicious_uri in [
            "/../Cargo.toml",
            "/..\\Cargo.toml",
            "/tiles/../../secret.db",
            "/%2e%2e/Cargo.toml",
        ] {
            let blocked = serve_asset_range(&temp_dir, malicious_uri, None).await;
            assert_eq!(
                blocked.status(),
                StatusCode::FORBIDDEN,
                "expected 403 FORBIDDEN for traversal URI `{malicious_uri}`"
            );
        }

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
