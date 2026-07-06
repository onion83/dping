use anyhow::{Context, Result};
use futures::StreamExt;
use indicatif::{ProgressBar, ProgressStyle};
use std::path::Path;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use url::form_urlencoded;

/// Download a file from the remote dping-server and save it locally.
///
/// - `endpoint`: server address (e.g. "127.0.0.1:6666")
/// - `source`: remote source (URL or server-local path)
/// - `dest`: local destination directory
/// - `silent`: suppress progress bar output
/// - `debug`: enable debug output
pub async fn download(
    endpoint: &str,
    source: &str,
    dest: &str,
    silent: bool,
    debug: bool,
) -> Result<()> {
    let url = format!("http://{}/remote/get", endpoint);
    let dest_path = Path::new(dest);

    if !dest_path.exists() {
        anyhow::bail!("Destination directory does not exist: {}", dest);
    }

    if debug {
        eprintln!("[debug] GET {}?source={}", url, source);
    }

    let encoded_source: String = form_urlencoded::byte_serialize(source.as_bytes()).collect();
    let full_url = format!("{}?source={}", url, encoded_source);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(3600)) // 1 hour max
        .build()?;

    let resp = client
        .get(&full_url)
        .header("User-Agent", format!("dping-cli/{}", env!("CARGO_PKG_VERSION")))
        .send()
        .await
        .context("Failed to connect to server")?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        // Try to parse JSON error message
        let msg = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v.get("message").map(|m| m.to_string()))
            .unwrap_or(body);
        anyhow::bail!("Server returned error ({}): {}", status, msg);
    }

    // Extract filename from Content-Disposition header or source path
    let filename = extract_filename(&resp, source);
    let total_size = resp.content_length();

    if debug {
        eprintln!("[debug] filename={} size={:?}", filename, total_size);
    }

    let output_path = dest_path.join(&filename);
    if !silent {
        eprintln!("Saving to: {}", output_path.display());
    }

    // Create progress bar
    let pb = if silent {
        ProgressBar::hidden()
    } else {
        let pb = match total_size {
            Some(size) => ProgressBar::new(size),
            None => ProgressBar::new_spinner(),
        };
        pb.set_style(
            ProgressStyle::default_bar()
                .template("{msg}\n{wide_bar} {bytes}/{total_bytes} ({bytes_per_sec}) ETA: {eta}")
                .unwrap()
                .progress_chars("=>-"),
        );
        pb.set_message(format!("Downloading {}", filename));
        pb.enable_steady_tick(Duration::from_millis(100));
        pb
    };

    // Open output file
    let mut file = tokio::fs::File::create(&output_path)
        .await
        .context("Failed to create output file")?;

    // Stream response body to file with progress
    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.context("Error reading response stream")?;
        file.write_all(&chunk)
            .await
            .context("Error writing to file")?;
        downloaded += chunk.len() as u64;
        pb.set_position(downloaded);
    }

    // Finish progress bar
    pb.finish_with_message(format!("Downloaded {}", filename));

    file.flush().await.context("Error flushing file")?;
    
    if !silent {
        eprintln!(
            "Download complete: {} ({})",
            output_path.display(),
            format_size(downloaded)
        );
    }

    Ok(())
}

/// Upload a local file to the remote dping-server.
///
/// - `endpoint`: server address (e.g. "127.0.0.1:6666")
/// - `local_file`: path to the local file to upload
/// - `dest`: destination path on the server (directory or file path)
/// - `silent`: suppress progress bar output
/// - `debug`: enable debug output
pub async fn upload(
    endpoint: &str,
    local_file: &str,
    dest: &str,
    silent: bool,
    debug: bool,
) -> Result<()> {
    let path = Path::new(local_file);
    if !path.exists() {
        anyhow::bail!("Local file does not exist: {}", local_file);
    }
    if !path.is_file() {
        anyhow::bail!("Not a regular file: {}", local_file);
    }

    let filename = path
        .file_name()
        .context("Invalid filename")?
        .to_string_lossy()
        .to_string();

    let file_size = tokio::fs::metadata(path)
        .await
        .context("Failed to stat file")?
        .len();

    let url = format!("http://{}/remote/put", endpoint);

    if debug {
        eprintln!("[debug] PUT {}?dest={}", url, dest);
        eprintln!("[debug] filename={} size={}", filename, file_size);
    }

    // Create progress bar
    let pb = if silent {
        ProgressBar::hidden()
    } else {
        let pb = ProgressBar::new(file_size);
        pb.set_style(
            ProgressStyle::default_bar()
                .template("{msg}\n{wide_bar} {bytes}/{total_bytes} ({bytes_per_sec}) ETA: {eta}")
                .unwrap()
                .progress_chars("=>-"),
        );
        pb.set_message(format!("Uploading {}", filename));
        pb.enable_steady_tick(Duration::from_millis(100));
        pb
    };

    // Create a progress-tracking reader
    let file = tokio::fs::File::open(path)
        .await
        .context("Failed to open local file")?;

    let pb_clone = pb.clone();
    let stream = tokio_util::io::ReaderStream::new(file).map(move |chunk| {
        if let Ok(ref data) = chunk {
            pb_clone.inc(data.len() as u64);
        }
        chunk
    });
    let body = reqwest::Body::wrap_stream(stream);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(3600)) // 1 hour max
        .build()?;

    if !silent {
        eprintln!("Uploading: {} ({})", filename, format_size(file_size));
    }

    let encoded_dest: String = form_urlencoded::byte_serialize(dest.as_bytes()).collect();
    let full_url = format!("{}?dest={}", url, encoded_dest);

    let resp = client
        .put(&full_url)
        .header("X-File-Name", &filename)
        .header("Content-Length", file_size)
        .header("User-Agent", format!("dping-cli/{}", env!("CARGO_PKG_VERSION")))
        .body(body)
        .send()
        .await
        .context("Failed to upload file")?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        let msg = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v.get("message").map(|m| m.to_string()))
            .unwrap_or(body);
        anyhow::bail!("Server returned error ({}): {}", status, msg);
    }

    // Finish progress bar
    pb.finish_with_message(format!("Uploaded {}", filename));

    // Parse response
    let resp_body: serde_json::Value = resp
        .json()
        .await
        .context("Failed to parse server response")?;

    let remote_path = resp_body
        .get("path")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");
    let remote_size = resp_body
        .get("size")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);

    if debug {
        eprintln!("[debug] response: {}", serde_json::to_string_pretty(&resp_body)?);
    }

    if !silent {
        eprintln!("Upload complete: {} -> {}", local_file, remote_path);
        eprintln!("Server received: {} bytes", format_size(remote_size));
    }

    Ok(())
}

/// Extract filename from Content-Disposition header or source path.
fn extract_filename(resp: &reqwest::Response, source: &str) -> String {
    // Try Content-Disposition header first
    if let Some(cd) = resp.headers().get("content-disposition") {
        if let Ok(cd_str) = cd.to_str() {
            // Parse: attachment; filename="file.bin"
            if let Some(idx) = cd_str.find("filename=") {
                let name_part = &cd_str[idx + 9..];
                let name = name_part.trim_matches('"').trim();
                if !name.is_empty() {
                    return name.to_string();
                }
            }
        }
    }

    // Fallback: extract from source path/URL
    source
        .rsplit('/')
        .next()
        .unwrap_or("download")
        .split('?')
        .next()
        .unwrap_or("download")
        .to_string()
}

/// Format bytes as human-readable string (e.g. "1.5MB", "256KB").
fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    const GB: u64 = 1024 * MB;

    if bytes >= GB {
        format!("{:.1}GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1}MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1}KB", bytes as f64 / KB as f64)
    } else {
        format!("{}B", bytes)
    }
}
