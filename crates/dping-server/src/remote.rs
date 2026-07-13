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
use dping::config::EncryptMode;
use dping::noise;

/// Check if a path/URL is blocked by filter patterns (rsync-like exclude).
/// Returns true if the input should be BLOCKED.
fn is_blocked(input: &str, filter: &[String]) -> bool {
    for pattern in filter {
        // URL patterns: match against the full input string
        if pattern.starts_with("http://") || pattern.starts_with("https://") {
            if let Ok(glob) = globset::Glob::new(pattern) {
                let matcher = glob.compile_matcher();
                if matcher.is_match(input) {
                    return true;
                }
            }
            // Also try prefix match for patterns like "https://example.com"
            if pattern.ends_with('*') {
                let prefix = &pattern[..pattern.len() - 1];
                if input.starts_with(prefix) {
                    return true;
                }
            }
        } else {
            // Path patterns: match against the path string
            // Normalize: remove trailing slash from pattern for comparison
            let norm_pattern = pattern.trim_end_matches('/');
            let norm_input = input.trim_end_matches('/');

            // Exact match
            if norm_input == norm_pattern {
                return true;
            }

            // Directory prefix: /etc blocks /etc/passwd
            if norm_input.starts_with(&format!("{}/", norm_pattern)) {
                return true;
            }

            // Glob match
            if let Ok(glob) = globset::Glob::new(pattern) {
                let matcher = glob.compile_matcher();
                if matcher.is_match(input) {
                    return true;
                }
            }
            // Also try with ** suffix for directory patterns
            if let Ok(glob) = globset::Glob::new(&format!("{}/**", pattern)) {
                let matcher = glob.compile_matcher();
                if matcher.is_match(input) {
                    return true;
                }
            }
        }
    }
    false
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

/// Resolve whether the remote request is Noise-encrypted and return the PSK.
///
/// Validates the `X-Enc` header against the configured `require-enc` mode and the
/// presence of a key. Returns `Ok(None)` for an unencrypted request, `Ok(Some(psk))`
/// for an encrypted one, or `Err(response)` for a policy/protocol violation.
fn resolve_remote_enc(
    headers: &HeaderMap,
    config: &dping::config::EncryptConfig,
) -> Result<Option<[u8; 32]>, Response> {
    let enc_header = headers.get("X-Enc").map(|v| v.to_str().unwrap_or("")).unwrap_or("");
    // Requests arriving over the Noise *tunnel* listener carry this internal header;
    // the HTTP bytes are plaintext but already confidential/authenticated on the wire.
    let transport_enc = headers
        .get("x-noise-tunnel")
        .map(|v| v.to_str().unwrap_or("") == "1")
        .unwrap_or(false);
    let is_encrypted = enc_header == "noise" || transport_enc;

    match config.require_enc {
        EncryptMode::Yes if !is_encrypted => {
            return Err(json_error(StatusCode::FORBIDDEN, "Encryption required"));
        }
        EncryptMode::No if enc_header == "noise" => {
            return Err(json_error(StatusCode::FORBIDDEN, "Encryption not allowed"));
        }
        _ => {}
    }

    if !is_encrypted {
        return Ok(None);
    }
    // Tunneled request: no application-layer Noise handshake; treat as plaintext HTTP.
    if enc_header != "noise" {
        return Ok(None);
    }
    let key = match &config.key {
        Some(k) => k.clone(),
        None => return Err(json_error(StatusCode::INTERNAL_SERVER_ERROR, "Encryption key not configured")),
    };
    Ok(Some(noise::derive_psk(&key)))
}

/// Handle GET /remote/get — stream a local file or fetch a remote URL
///
/// Unencrypted: `source` is a query parameter.
/// Encrypted (X-Enc: noise): the request body is a Noise_NN_psk0 handshake message
/// carrying `{"source": "..."}`; the response is `msg2 || ChaChaPoly(file_stream)`.
pub async fn handle_remote_get(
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
    if !config.get.enable {
        return json_error(StatusCode::FORBIDDEN, "Remote GET (download) is disabled");
    }

    // Resolve encryption: returns Some(psk) if the request is Noise-encrypted.
    let psk = match resolve_remote_enc(&headers, &config.encrypt) {
        Ok(psk) => psk,
        Err(resp) => return resp,
    };

    // Determine source + (for encrypted) the responder used to seal the reply.
    let (source, responder) = if let Some(psk) = &psk {
        match noise::open_request(psk, &body) {
            Ok((decrypted, responder)) => {
                let value: serde_json::Value = match serde_json::from_slice(&decrypted) {
                    Ok(v) => v,
                    Err(e) => {
                        return json_error(StatusCode::BAD_REQUEST, &format!("Invalid encrypted request: {}", e));
                    }
                };
                let source = match value.get("source").and_then(|s| s.as_str()) {
                    Some(s) if !s.is_empty() => s.to_string(),
                    _ => return json_error(StatusCode::BAD_REQUEST, "Missing 'source' in encrypted request"),
                };
                (source, Some(responder))
            }
            Err(e) => return json_error(StatusCode::UNAUTHORIZED, &format!("Handshake failed: {}", e)),
        }
    } else {
        match params.get("source") {
            Some(s) if !s.is_empty() => (s.clone(), None),
            _ => return json_error(StatusCode::BAD_REQUEST, "Missing 'source' parameter"),
        }
    };

    // Check filter
    if is_blocked(&source, &config.get.filter) {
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
    tracing::info!(
        "[remote/get] source={} client={} encrypted={}",
        source,
        client_version,
        responder.is_some()
    );

    // Read the file (or fetch the URL) into memory.
    let file_bytes = if source.starts_with("http://") || source.starts_with("https://") {
        match fetch_remote_url_bytes(&source).await {
            Ok(b) => b,
            Err(resp) => return resp,
        }
    } else {
        match read_local_file_bytes(&source).await {
            Ok(b) => b,
            Err(resp) => return resp,
        }
    };

    // Encrypted reply: msg2 || ChaChaPoly(file_stream)
    if let (Some(responder), Some(psk)) = (responder, &psk) {
        let msg2 = match responder.seal_response(b"") {
            Ok(m) => m,
            Err(e) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, &format!("Response encryption failed: {}", e)),
        };
        let key = noise::stream_key(psk);
        let enc = noise::seal_stream(&key, &file_bytes);
        let mut out = msg2;
        out.extend_from_slice(&enc);
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .header("X-Enc", "noise")
            .header("X-Source-Type", "file")
            .body(Body::from(out))
            .unwrap();
    }

    // Plaintext reply (streaming)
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

    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(header::CONTENT_LENGTH, file_size)
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{}\"", filename),
        )
        .header("X-Source-Type", "file")
        .body(body)
        .unwrap()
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
    let byte_stream = resp.bytes_stream().map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e));
    let body = Body::from_stream(byte_stream);

    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, &content_type)
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{}\"", filename),
        )
        .header("X-Source-Type", "url");

    if let Some(len) = content_length {
        builder = builder.header(header::CONTENT_LENGTH, len);
    }

    builder.body(body).unwrap()
}

/// Read a local file fully into memory (used by the encrypted GET path).
async fn read_local_file_bytes(path_str: &str) -> Result<Vec<u8>, Response> {
    let path = Path::new(path_str);
    if !path.exists() {
        return Err(json_error(StatusCode::NOT_FOUND, &format!("File not found: {}", path_str)));
    }
    if !path.is_file() {
        return Err(json_error(StatusCode::BAD_REQUEST, &format!("Not a regular file: {}", path_str)));
    }
    match tokio::fs::read(path).await {
        Ok(b) => Ok(b),
        Err(e) => Err(json_error(StatusCode::INTERNAL_SERVER_ERROR, &format!("Failed to read file: {}", e))),
    }
}

/// Fetch a remote URL fully into memory (used by the encrypted GET path).
async fn fetch_remote_url_bytes(url: &str) -> Result<Vec<u8>, Response> {
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return Err(json_error(StatusCode::INTERNAL_SERVER_ERROR, &format!("Failed to create HTTP client: {}", e)));
        }
    };
    let resp = match client.get(url).send().await {
        Ok(r) => r,
        Err(e) => return Err(json_error(StatusCode::BAD_GATEWAY, &format!("Failed to fetch URL: {}", e))),
    };
    if !resp.status().is_success() {
        return Err(json_error(StatusCode::BAD_GATEWAY, &format!("Remote server returned status: {}", resp.status())));
    }
    match resp.bytes().await {
        Ok(b) => Ok(b.to_vec()),
        Err(e) => Err(json_error(StatusCode::BAD_GATEWAY, &format!("Failed to read URL body: {}", e))),
    }
}

/// Handle PUT /remote/put — accept a streamed file upload
///
/// Unencrypted: `dest` is a query parameter, `X-File-Name` the filename, body the raw file.
/// Encrypted (X-Enc: noise): the request body is `[u32 msg1_len][msg1][enc_file]`, where
/// `msg1` is a Noise_NN_psk0 handshake carrying `{"dest","filename"}` and `enc_file` is the
/// ChaChaPoly-chunked file stream. The response is the Noise msg2 (empty payload).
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

    let psk = match resolve_remote_enc(&headers, &config.encrypt) {
        Ok(psk) => psk,
        Err(resp) => return resp,
    };

    // Resolve destination + filename + raw file bytes depending on mode.
    let mut responder: Option<noise::NoiseResponder> = None;
    let (dest_str, meta_filename, file_bytes) = if let Some(psk) = &psk {
        // Encrypted framing: [u32 msg1_len][msg1][enc_file]
        if body.len() < 4 {
            return json_error(StatusCode::BAD_REQUEST, "Truncated encrypted request");
        }
        let msg1_len = u32::from_be_bytes([body[0], body[1], body[2], body[3]]) as usize;
        if body.len() < 4 + msg1_len {
            return json_error(StatusCode::BAD_REQUEST, "Truncated handshake message");
        }
        let msg1 = &body[4..4 + msg1_len];
        let (decrypted, r) = match noise::open_request(psk, msg1) {
            Ok(res) => res,
            Err(e) => return json_error(StatusCode::UNAUTHORIZED, &format!("Handshake failed: {}", e)),
        };
        responder = Some(r);
        let meta: serde_json::Value = match serde_json::from_slice(&decrypted) {
            Ok(v) => v,
            Err(e) => return json_error(StatusCode::BAD_REQUEST, &format!("Invalid encrypted metadata: {}", e)),
        };
        let dest = match meta.get("dest").and_then(|s| s.as_str()) {
            Some(d) if !d.is_empty() => d.to_string(),
            _ => return json_error(StatusCode::BAD_REQUEST, "Missing 'dest' in encrypted request"),
        };
        let filename = meta.get("filename").and_then(|s| s.as_str()).unwrap_or("upload").to_string();
        let enc_file = body[4 + msg1_len..].to_vec();
        let key = noise::stream_key(psk);
        let fb = match noise::open_stream(&key, &enc_file) {
            Ok(b) => b,
            Err(e) => return json_error(StatusCode::BAD_REQUEST, &format!("Decrypt failed: {}", e)),
        };
        (dest, Some(filename), fb)
    } else {
        let dest = match params.get("dest") {
            Some(d) if !d.is_empty() => d.clone(),
            _ => return json_error(StatusCode::BAD_REQUEST, "Missing 'dest' parameter"),
        };
        (dest, None, body.to_vec())
    };

    let dest_path = Path::new(&dest_str);

    // Determine output path: if dest is a directory, use filename (from meta or
    // X-File-Name header); if dest is a file path, use it directly.
    let (output_path, safe_filename) = if dest_path.is_dir() {
        let filename = if let Some(f) = &meta_filename {
            f.clone()
        } else {
            match headers.get("X-File-Name") {
                Some(v) => match v.to_str() {
                    Ok(s) if !s.is_empty() => s.to_string(),
                    _ => return json_error(StatusCode::BAD_REQUEST, "Invalid X-File-Name header"),
                },
                None => return json_error(StatusCode::BAD_REQUEST, "Missing X-File-Name header"),
            }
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

    // Check filter: check full destination path
    let full_dest = output_path.to_string_lossy().to_string();
    if is_blocked(&full_dest, &config.put.filter) {
        return json_error(
            StatusCode::FORBIDDEN,
            &format!("Destination '{}' is blocked by server filter", full_dest),
        );
    }

    tracing::info!(
        "[remote/put] dest={} -> {} encrypted={}",
        dest_str,
        output_path.display(),
        responder.is_some()
    );

    // Write the file (already in memory).
    let total_bytes = file_bytes.len() as u64;
    if let Err(e) = tokio::fs::write(&output_path, &file_bytes).await {
        let _ = tokio::fs::remove_file(&output_path).await;
        return json_error(StatusCode::INTERNAL_SERVER_ERROR, &format!("Failed to write file: {}", e));
    }

    tracing::info!(
        "[remote/put] completed: {} bytes written to {}",
        total_bytes,
        output_path.display()
    );

    // Encrypted reply: Noise msg2 (empty payload).
    if let Some(responder) = responder {
        match responder.seal_response(b"") {
            Ok(msg2) => {
                return Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "application/octet-stream")
                    .header("X-Enc", "noise")
                    .body(Body::from(msg2))
                    .unwrap();
            }
            Err(e) => {
                return json_error(StatusCode::INTERNAL_SERVER_ERROR, &format!("Response encryption failed: {}", e));
            }
        }
    }

    // Plaintext reply (JSON)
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
        .body(Body::from(serde_json::to_string(&response).unwrap()))
        .unwrap()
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
        .unwrap()
}
