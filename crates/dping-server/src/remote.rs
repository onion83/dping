use axum::{
    body::Body,
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::Response,
};
use futures::TryStreamExt;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::AsyncWriteExt;

use crate::AppState;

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

/// Handle GET /remote/get — stream a local file or fetch a remote URL
///
/// Query params:
///   - source: local file path (e.g. /tmp/test.bin) or URL (e.g. https://example.com/file.bin)
pub async fn handle_remote_get(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let config = &state.config.remote;

    // Check if remote module is enabled
    if !config.enable {
        return json_error(StatusCode::FORBIDDEN, "Remote file transfer is disabled");
    }
    if !config.get.enable {
        return json_error(StatusCode::FORBIDDEN, "Remote GET (download) is disabled");
    }

    // Get source parameter
    let source = match params.get("source") {
        Some(s) if !s.is_empty() => s.clone(),
        _ => return json_error(StatusCode::BAD_REQUEST, "Missing 'source' parameter"),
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
        "[remote/get] source={} client={}",
        source,
        client_version
    );

    if source.starts_with("http://") || source.starts_with("https://") {
        // Remote URL: fetch and stream back
        serve_remote_url(&source).await
    } else {
        // Local file path: read and stream back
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

/// Handle PUT /remote/put — accept a streamed file upload
///
/// Query params:
///   - dest: destination directory path (e.g. /tmp)
/// Headers:
///   - X-File-Name: filename to save as
///   - Content-Length: file size in bytes
pub async fn handle_remote_put(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
    body: Body,
) -> Response {
    let config = &state.config.remote;

    // Check if remote module is enabled
    if !config.enable {
        return json_error(StatusCode::FORBIDDEN, "Remote file transfer is disabled");
    }
    if !config.put.enable {
        return json_error(StatusCode::FORBIDDEN, "Remote PUT (upload) is disabled");
    }

    // Get destination path (can be directory or file path)
    let dest_str = match params.get("dest") {
        Some(d) if !d.is_empty() => d.clone(),
        _ => return json_error(StatusCode::BAD_REQUEST, "Missing 'dest' parameter"),
    };
    let dest_path = Path::new(&dest_str);

    // Determine output path: if dest is a directory, use X-File-Name; if dest is a file path, use it directly
    let (output_path, safe_filename) = if dest_path.is_dir() {
        // Directory mode: get filename from X-File-Name header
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

        // Resolve output path (handle overwrite)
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

        // Sanitize filename from dest path
        let safe_filename = dest_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if safe_filename.is_empty() || safe_filename.starts_with('.') {
            return json_error(StatusCode::BAD_REQUEST, "Invalid destination filename");
        }

        // Resolve output path (handle overwrite)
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
        "[remote/put] dest={} -> {}",
        dest_str,
        output_path.display()
    );

    // Get content length for logging
    let content_length = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());

    if let Some(len) = content_length {
        tracing::info!("[remote/put] expected size: {} bytes", len);
    }

    // Create output file and stream body to it
    let mut file = match tokio::fs::File::create(&output_path).await {
        Ok(f) => f,
        Err(e) => {
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                &format!("Failed to create file: {}", e),
            );
        }
    };

    let mut total_bytes: u64 = 0;
    let mut stream = body.into_data_stream();

    while let Some(chunk) = stream.try_next().await.unwrap_or(None) {
        if let Err(e) = file.write_all(&chunk).await {
            // Clean up on error
            let _ = tokio::fs::remove_file(&output_path).await;
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                &format!("Write error: {}", e),
            );
        }
        total_bytes += chunk.len() as u64;
    }

    // Flush and close
    if let Err(e) = file.flush().await {
        let _ = tokio::fs::remove_file(&output_path).await;
        return json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            &format!("Flush error: {}", e),
        );
    }

    tracing::info!(
        "[remote/put] completed: {} bytes written to {}",
        total_bytes,
        output_path.display()
    );

    // Return success JSON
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
