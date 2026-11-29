use axum::{
    body::{Body, Bytes},
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::Response,
};
use futures::TryStreamExt;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::AppState;

/// A path/URL exclusion filter with pre-compiled glob matchers (rsync-like
/// exclude semantics). Compiling globs once at startup — instead of on every
/// request — keeps the hot path allocation-light and surfaces malformed
/// patterns at boot time.
pub struct CompiledFilter {
    patterns: Vec<CompiledPattern>,
}

struct CompiledPattern {
    raw: String,
    is_url: bool,
    glob: Option<globset::GlobMatcher>,
    /// `<pattern>/**` matcher giving directory patterns recursive semantics.
    glob_dir: Option<globset::GlobMatcher>,
}

impl CompiledFilter {
    pub fn compile(patterns: &[String]) -> Self {
        let patterns = patterns
            .iter()
            .map(|p| {
                let is_url = p.starts_with("http://") || p.starts_with("https://");
                let glob = globset::Glob::new(p)
                    .map_err(|e| tracing::warn!("invalid remote filter pattern '{}': {}", p, e))
                    .ok()
                    .map(|g| g.compile_matcher());
                let glob_dir = if is_url {
                    None
                } else {
                    globset::Glob::new(&format!("{}/**", p))
                        .ok()
                        .map(|g| g.compile_matcher())
                };
                CompiledPattern {
                    raw: p.clone(),
                    is_url,
                    glob,
                    glob_dir,
                }
            })
            .collect();
        Self { patterns }
    }

    /// Returns true if `input` (a path or URL) should be BLOCKED.
    pub fn is_blocked(&self, input: &str) -> bool {
        for p in &self.patterns {
            if p.is_url {
                // URL patterns: match against the full input string
                if let Some(g) = &p.glob {
                    if g.is_match(input) {
                        return true;
                    }
                }
                // Also try prefix match for patterns like "https://example.com*"
                if p.raw.ends_with('*') && input.starts_with(&p.raw[..p.raw.len() - 1]) {
                    return true;
                }
            } else {
                // Path patterns: match against the path string
                let norm_pattern = p.raw.trim_end_matches('/');
                let norm_input = input.trim_end_matches('/');

                // Exact match
                if norm_input == norm_pattern {
                    return true;
                }
                // Directory prefix: /etc blocks /etc/passwd
                if norm_input.starts_with(&format!("{}/", norm_pattern)) {
                    return true;
                }
                if let Some(g) = &p.glob {
                    if g.is_match(input) {
                        return true;
                    }
                }
                if let Some(g) = &p.glob_dir {
                    if g.is_match(input) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// Sanitize a filename for use inside a `Content-Disposition` header value:
/// replace characters that could break out of the quoted-string or inject
/// header bytes (quote, backslash, CR/LF, other control characters).
fn sanitize_header_filename(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '"' | '\\' => '_',
            c if (c as u32) < 0x20 || c as u32 == 0x7f => '_',
            c => c,
        })
        .collect()
}

/// Build a response from a builder, turning header-construction failures into
/// a JSON 500 instead of panicking (`.unwrap()` on `Builder::body` would panic
/// if any header value was rejected, and with `panic = "abort"` that takes the
/// whole server down).
fn respond(builder: axum::http::response::Builder, body: Body) -> Response {
    match builder.body(body) {
        Ok(r) => r,
        Err(e) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            &format!("failed to build response: {}", e),
        ),
    }
}

/// Resolve a unique file path: if file exists and overwrite=false, append timestamp.
fn resolve_output_path(dest_dir: &Path, filename: &str, overwrite: bool) -> PathBuf {
    let path = dest_dir.join(filename);
    if overwrite || !path.exists() {
        return path;
    }

    // Append timestamp: file.ext -> file.YYYYMMDD-HHMMSS.ext
    let timestamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let stem = Path::new(filename)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    let ext = Path::new(filename)
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();

    let new_name = format!("{}.{}{}", stem, timestamp, ext);
    dest_dir.join(new_name)
}

/// Enforce the remote module's `require-enc` policy. Encryption is provided
/// exclusively by the Noise transport tunnel — the legacy `X-Enc`
/// application-layer encryption has been removed. Returns `Some(error
/// response)` when the request violates the policy, `None` when it passes.
fn remote_enc_violation(
    headers: &HeaderMap,
    config: &dping::config::EncryptConfig,
) -> Option<Response> {
    // Reject legacy application-layer requests explicitly so the failure is obvious.
    if headers.contains_key("X-Enc") {
        return Some(json_error(
            StatusCode::BAD_REQUEST,
            "X-Enc application-layer encryption was removed; use the Noise transport tunnel (dping-cli --enc)",
        ));
    }
    let transport_enc = headers
        .get("x-noise-tunnel")
        .map(|v| v.to_str().unwrap_or("") == "1")
        .unwrap_or(false);
    if let Some((s, m)) = crate::enc_policy_violation(&config.require_enc, transport_enc) {
        return Some(json_error(
            StatusCode::from_u16(s).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            m,
        ));
    }
    None
}

/// Handle GET /remote/get — stream a local file or fetch a remote URL.
///
/// `source` is a query parameter; confidentiality is provided by the Noise
/// transport tunnel (the whole HTTP exchange is encrypted on the wire).
pub async fn handle_remote_get(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
    _body: Bytes,
) -> Response {
    let config = &state.config.remote;

    // Check if remote module is enabled
    if !config.enable {
        return json_error(StatusCode::FORBIDDEN, "Remote file transfer is disabled");
    }
    if !config.get.enable {
        return json_error(StatusCode::FORBIDDEN, "Remote GET (download) is disabled");
    }

    if let Some(resp) = remote_enc_violation(&headers, &config.encrypt) {
        return resp;
    }

    let source = match params.get("source") {
        Some(s) if !s.is_empty() => s.clone(),
        _ => return json_error(StatusCode::BAD_REQUEST, "Missing 'source' parameter"),
    };

    // Canonicalize local paths so `..` segments and symlinks are resolved
    // *before* the exclusion filter sees the path (otherwise `/etc/../etc/x`
    // tricks could bypass naive prefix filters).
    let source = if source.starts_with("http://") || source.starts_with("https://") {
        source
    } else {
        match std::fs::canonicalize(&source) {
            Ok(p) => p.to_string_lossy().to_string(),
            Err(_) => {
                return json_error(
                    StatusCode::NOT_FOUND,
                    &format!("File not found: {}", source),
                );
            }
        }
    };

    // Check filter
    if state.remote_get_filter.is_blocked(&source) {
        return json_error(
            StatusCode::FORBIDDEN,
            &format!("Source '{}' is blocked by server filter", source),
        );
    }

    // Check client version for logging
    let client_version = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("unknown");
    tracing::info!("[remote/get] source={} client={}", source, client_version,);

    if source.starts_with("http://") || source.starts_with("https://") {
        serve_remote_url(&source).await
    } else {
        serve_local_file(&source).await
    }
}

/// Serve a local file as a streaming response.
async fn serve_local_file(path_str: &str) -> Response {
    let path = Path::new(path_str);

    // Validate path exists and is a file
    if !path.exists() {
        return json_error(
            StatusCode::NOT_FOUND,
            &format!("File not found: {}", path_str),
        );
    }
    if !path.is_file() {
        return json_error(
            StatusCode::BAD_REQUEST,
            &format!("Not a regular file: {}", path_str),
        );
    }

    let file_size = match tokio::fs::metadata(path).await {
        Ok(m) => m.len(),
        Err(e) => {
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                &format!("Failed to stat file: {}", e),
            );
        }
    };

    let filename = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "download".to_string());

    // Open file and create a stream
    let file = match tokio::fs::File::open(path).await {
        Ok(f) => f,
        Err(e) => {
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                &format!("Failed to open file: {}", e),
            );
        }
    };

    let stream = tokio_util::io::ReaderStream::new(file);
    let body = Body::from_stream(stream);

    respond(
        Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .header(header::CONTENT_LENGTH, file_size)
            .header(
                header::CONTENT_DISPOSITION,
                format!(
                    "attachment; filename=\"{}\"",
                    sanitize_header_filename(&filename)
                ),
            )
            .header("X-Source-Type", "file"),
        body,
    )
}

/// Fetch a remote URL and stream the response back to the client.
async fn serve_remote_url(url: &str) -> Response {
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                &format!("Failed to create HTTP client: {}", e),
            );
        }
    };

    let resp = match client.get(url).send().await {
        Ok(r) => r,
        Err(e) => {
            return json_error(
                StatusCode::BAD_GATEWAY,
                &format!("Failed to fetch URL: {}", e),
            );
        }
    };

    if !resp.status().is_success() {
        return json_error(
            StatusCode::BAD_GATEWAY,
            &format!("Remote server returned status: {}", resp.status()),
        );
    }

    let content_length = resp.content_length();
    let content_type = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_string();

    // Extract filename from URL
    let filename = url
        .rsplit('/')
        .next()
        .unwrap_or("download")
        .split('?')
        .next()
        .unwrap_or("download")
        .to_string();

    // Convert reqwest stream to axum body
    let byte_stream = resp.bytes_stream().map_err(std::io::Error::other);
    let body = Body::from_stream(byte_stream);

    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, &content_type)
        .header(
            header::CONTENT_DISPOSITION,
            format!(
                "attachment; filename=\"{}\"",
                sanitize_header_filename(&filename)
            ),
        )
        .header("X-Source-Type", "url");

    if let Some(len) = content_length {
        builder = builder.header(header::CONTENT_LENGTH, len);
    }

    respond(builder, body)
}

/// Handle PUT /remote/put — accept a streamed file upload.
///
/// `dest` is a query parameter, `X-File-Name` the filename, body the raw file.
/// Confidentiality is provided by the Noise transport tunnel.
pub async fn handle_remote_put(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
    body: Bytes,
) -> Response {
    let config = &state.config.remote;

    // Check if remote module is enabled
    if !config.enable {
        return json_error(StatusCode::FORBIDDEN, "Remote file transfer is disabled");
    }
    if !config.put.enable {
        return json_error(StatusCode::FORBIDDEN, "Remote PUT (upload) is disabled");
    }

    if let Some(resp) = remote_enc_violation(&headers, &config.encrypt) {
        return resp;
    }

    let dest_str = match params.get("dest") {
        Some(d) if !d.is_empty() => d.clone(),
        _ => return json_error(StatusCode::BAD_REQUEST, "Missing 'dest' parameter"),
    };
    let file_bytes = body;

    let dest_path = Path::new(&dest_str);

    // Determine output path: if dest is a directory, use the X-File-Name header
    // as filename; if dest is a file path, use it directly.
    let (output_path, safe_filename) = if dest_path.is_dir() {
        let filename = match headers.get("X-File-Name") {
            Some(v) => match v.to_str() {
                Ok(s) if !s.is_empty() => s.to_string(),
                _ => return json_error(StatusCode::BAD_REQUEST, "Invalid X-File-Name header"),
            },
            None => return json_error(StatusCode::BAD_REQUEST, "Missing X-File-Name header"),
        };

        // Sanitize filename: prevent path traversal
        let safe_filename = Path::new(&filename)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if safe_filename.is_empty() || safe_filename.starts_with('.') {
            return json_error(StatusCode::BAD_REQUEST, "Invalid filename");
        }

        let output = resolve_output_path(dest_path, &safe_filename, config.put.overwrite);
        (output, safe_filename)
    } else {
        // File path mode: use dest directly (parent must exist)
        let parent = match dest_path.parent() {
            Some(p) if !p.as_os_str().is_empty() => p,
            _ => Path::new("/"),
        };
        if !parent.exists() {
            return json_error(
                StatusCode::NOT_FOUND,
                &format!("Destination directory not found: {}", parent.display()),
            );
        }

        let safe_filename = dest_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if safe_filename.is_empty() || safe_filename.starts_with('.') {
            return json_error(StatusCode::BAD_REQUEST, "Invalid destination filename");
        }

        let output = resolve_output_path(parent, &safe_filename, config.put.overwrite);
        (output, safe_filename)
    };

    // Resolve the parent directory to its canonical form so `..` segments and
    // symlinks cannot escape the exclusion filter's view of the real path, and
    // refuse to write through a pre-existing symlink (writing via `fs::write`
    // would follow the link and silently overwrite its target).
    let parent_dir = output_path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("/"));
    let canon_parent = match std::fs::canonicalize(&parent_dir) {
        Ok(p) => p,
        Err(_) => {
            return json_error(
                StatusCode::NOT_FOUND,
                &format!("Destination directory not found: {}", parent_dir.display()),
            );
        }
    };
    let output_path = canon_parent.join(&safe_filename);
    if let Ok(meta) = std::fs::symlink_metadata(&output_path) {
        if meta.file_type().is_symlink() {
            return json_error(StatusCode::FORBIDDEN, "Refusing to write through a symlink");
        }
    }

    // Check filter: check full (canonicalized) destination path
    let full_dest = output_path.to_string_lossy().to_string();
    if state.remote_put_filter.is_blocked(&full_dest) {
        return json_error(
            StatusCode::FORBIDDEN,
            &format!("Destination '{}' is blocked by server filter", full_dest),
        );
    }

    tracing::info!(
        "[remote/put] dest={} -> {}",
        dest_str,
        output_path.display(),
    );

    // Write the file (already in memory).
    let total_bytes = file_bytes.len() as u64;
    if let Err(e) = tokio::fs::write(&output_path, &file_bytes).await {
        let _ = tokio::fs::remove_file(&output_path).await;
        return json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            &format!("Failed to write file: {}", e),
        );
    }

    tracing::info!(
        "[remote/put] completed: {} bytes written to {}",
        total_bytes,
        output_path.display()
    );

    let response = serde_json::json!({
        "status": 200,
        "message": "ok",
        "path": output_path.to_string_lossy(),
        "filename": safe_filename,
        "size": total_bytes,
    });

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            serde_json::to_string(&response).unwrap_or_else(|_| "{}".into()),
        ))
        .unwrap_or_else(|_| Response::new(Body::empty()))
}

/// Helper: build a JSON error response.
fn json_error(status: StatusCode, message: &str) -> Response {
    let json = serde_json::json!({
        "status": status.as_u16(),
        "message": message,
    });
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json.to_string()))
        .unwrap_or_else(|_| Response::new(Body::empty()))
}
