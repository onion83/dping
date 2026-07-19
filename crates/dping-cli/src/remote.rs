use anyhow::{Context, Result};
use dping::noise;
use futures::StreamExt;
use indicatif::{ProgressBar, ProgressStyle};
use std::path::Path;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use url::form_urlencoded;

use crate::client::tunnel_endpoint;
use crate::noise_http;

/// Download a file from the remote dping-server and save it locally.
///
/// When `enc_key` is set the transfer is tunneled through a Noise transport session
/// (the entire HTTP request/response is encrypted; no certificates involved). The
/// request itself is a normal `GET /remote/get?source=...`; the server streams the
/// file bytes back, which travel inside the encrypted tunnel.
pub async fn download(
    endpoint: &str,
    source: &str,
    dest: &str,
    enc_key: Option<&str>,
    noise_port: u16,
    silent: bool,
    debug: bool,
) -> Result<()> {
    let dest_path = Path::new(dest);
    if !dest_path.exists() {
        anyhow::bail!("Destination directory does not exist: {}", dest);
    }

    let ua = format!("dping-cli/{}", env!("CARGO_PKG_VERSION"));

    // --- Transport tunnel (Noise) ---
    if let Some(key) = enc_key {
        let psk = noise::derive_psk(key);
        let ep = tunnel_endpoint(endpoint, noise_port);
        let encoded_source: String = form_urlencoded::byte_serialize(source.as_bytes()).collect();
        let path = format!("/remote/get?source={}", encoded_source);

        if debug {
            eprintln!("[debug] GET {} (noise-tunnel, port {})", path, noise_port);
        }

        let filename = sanitize_download_name(
            source
                .rsplit('/')
                .next()
                .unwrap_or("download")
                .split('?')
                .next()
                .unwrap_or("download"),
        )
        .unwrap_or_else(|| "download".to_string());

        let pb = if silent {
            ProgressBar::hidden()
        } else {
            let pb = ProgressBar::new(0);
            pb.set_style(
                ProgressStyle::default_bar()
                    .template(
                        "{msg}\n{wide_bar} {bytes}/{total_bytes} ({bytes_per_sec}) ETA: {eta}",
                    )
                    .unwrap()
                    .progress_chars("=>-"),
            );
            pb.set_message(format!("Downloading {}", filename));
            pb.enable_steady_tick(Duration::from_millis(100));
            pb
        };

        let on_progress: Option<&(dyn Fn(u64, Option<u64>) + Send + Sync)> = if silent {
            None
        } else {
            Some(&|downloaded: u64, total: Option<u64>| {
                if let Some(t) = total {
                    pb.set_length(t);
                }
                pb.set_position(downloaded);
            })
        };

        let output_path = dest_path.join(&filename);
        if !silent {
            eprintln!("Saving to: {}", output_path.display());
        }

        // Stream directly to file via tunnel_download — avoids buffering
        // the entire response body in memory (prevents OOM on large files).
        let mut file = tokio::fs::File::create(&output_path)
            .await
            .with_context(|| format!("Failed to create {}", output_path.display()))?;

        if let Err(e) = noise_http::tunnel_download(
            &noise_http::TunnelRequest {
                endpoint: &ep,
                psk: &psk,
                method: "GET",
                path_and_query: &path,
                body: None,
                content_type: None,
                extra_headers: &[],
                user_agent: &ua,
                on_progress,
            },
            &mut file,
        )
        .await
        {
            // Remove the empty/partial file so a failed download (404, network
            // error, mid-stream abort) never leaves a plausible-looking file
            // behind on disk.
            drop(file);
            let _ = tokio::fs::remove_file(&output_path).await;
            return Err(e).context("Noise tunnel download failed");
        }

        // Flush to ensure all data is on disk before reading file size.
        file.flush().await?;
        drop(file);

        let file_size = std::fs::metadata(&output_path)
            .map(|m| m.len())
            .unwrap_or(0);

        pb.finish_with_message(format!("Downloaded {}", filename));

        if !silent {
            eprintln!(
                "Download complete: {} ({})",
                output_path.display(),
                format_size(file_size)
            );
        }
        return Ok(());
    }

    // --- Plaintext (no encryption) ---
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(3600))
        .build()?;
    let encoded_source: String = form_urlencoded::byte_serialize(source.as_bytes()).collect();
    let full_url = format!("http://{}/remote/get?source={}", endpoint, encoded_source);

    if debug {
        eprintln!("[debug] GET {}", full_url);
    }

    let resp = client
        .get(&full_url)
        .header("User-Agent", &ua)
        .send()
        .await
        .context("Failed to connect to server")?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        let msg = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v.get("message").map(|m| m.to_string()))
            .unwrap_or(body);
        anyhow::bail!("Server returned error ({}): {}", status, msg);
    }

    let filename = extract_filename(&resp, source);
    let total_size = resp.content_length();

    if debug {
        eprintln!("[debug] filename={} size={:?}", filename, total_size);
    }

    let output_path = dest_path.join(&filename);
    if !silent {
        eprintln!("Saving to: {}", output_path.display());
    }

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

    let mut file = tokio::fs::File::create(&output_path)
        .await
        .context("Failed to create output file")?;

    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.context("Error reading response stream")?;
        file.write_all(&chunk).await?;
        downloaded += chunk.len() as u64;
        pb.set_position(downloaded);
    }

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
/// See [`download`] for the encryption model: with `enc_key` the upload is tunneled
/// through Noise. The request is a `PUT /remote/put?dest=...` carrying the file body;
/// the server replies with JSON metadata.
pub async fn upload(
    endpoint: &str,
    local_file: &str,
    dest: &str,
    enc_key: Option<&str>,
    noise_port: u16,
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

    let ua = format!("dping-cli/{}", env!("CARGO_PKG_VERSION"));

    // --- Transport tunnel (Noise) ---
    if let Some(key) = enc_key {
        let psk = noise::derive_psk(key);
        let ep = tunnel_endpoint(endpoint, noise_port);
        let file_bytes = tokio::fs::read(path)
            .await
            .context("Failed to read local file")?;
        let file_size = file_bytes.len() as u64;

        let encoded_dest: String = form_urlencoded::byte_serialize(dest.as_bytes()).collect();
        let path_and_query = format!("/remote/put?dest={}", encoded_dest);
        let extra_headers = [("X-File-Name", filename.as_str())];

        if debug {
            eprintln!(
                "[debug] PUT {} (noise-tunnel, port {}) filename={} size={}",
                path_and_query, noise_port, filename, file_size
            );
        }

        let pb = build_progress_bar(silent, file_size, "Uploading", &filename);

        let (_status, body) = noise_http::tunnel_request(&noise_http::TunnelRequest {
            endpoint: &ep,
            psk: &psk,
            method: "PUT",
            path_and_query: &path_and_query,
            body: Some(file_bytes),
            content_type: Some("application/octet-stream"),
            extra_headers: &extra_headers,
            user_agent: &ua,
            on_progress: None,
        })
        .await
        .context("Noise tunnel upload failed")?;

        pb.finish_with_message(format!("Uploaded {}", filename));

        let resp_body: serde_json::Value =
            serde_json::from_slice(&body).context("Failed to parse server response")?;

        let remote_path = resp_body
            .get("path")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let remote_size = resp_body.get("size").and_then(|v| v.as_u64()).unwrap_or(0);

        if debug {
            eprintln!(
                "[debug] response: {}",
                serde_json::to_string_pretty(&resp_body)?
            );
        }

        if !silent {
            eprintln!("Upload complete: {} -> {}", local_file, remote_path);
            eprintln!("Server received: {} bytes", format_size(remote_size));
        }
        return Ok(());
    }

    // --- Plaintext (no encryption) ---
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(3600))
        .build()?;
    let url = format!("http://{}/remote/put", endpoint);
    let file_size = tokio::fs::metadata(path)
        .await
        .context("Failed to stat file")?
        .len();

    if debug {
        eprintln!("[debug] PUT {}?dest={}", url, dest);
        eprintln!("[debug] filename={} size={}", filename, file_size);
    }

    let pb = build_progress_bar(silent, file_size, "Uploading", &filename);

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

    let encoded_dest: String = form_urlencoded::byte_serialize(dest.as_bytes()).collect();
    let full_url = format!("{}?dest={}", url, encoded_dest);

    let resp = client
        .put(&full_url)
        .header("X-File-Name", &filename)
        .header("Content-Length", file_size)
        .header("User-Agent", &ua)
        .body(body)
        .send()
        .await
        .context("Failed to upload file")?;

    pb.finish_with_message(format!("Uploaded {}", filename));

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        let msg = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v.get("message").map(|m| m.to_string()))
            .unwrap_or(body);
        anyhow::bail!("Server returned error ({}): {}", status, msg);
    }

    let resp_body: serde_json::Value = resp
        .json()
        .await
        .context("Failed to parse server response")?;

    let remote_path = resp_body
        .get("path")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");
    let remote_size = resp_body.get("size").and_then(|v| v.as_u64()).unwrap_or(0);

    if debug {
        eprintln!(
            "[debug] response: {}",
            serde_json::to_string_pretty(&resp_body)?
        );
    }

    if !silent {
        eprintln!("Upload complete: {} -> {}", local_file, remote_path);
        eprintln!("Server received: {} bytes", format_size(remote_size));
    }

    Ok(())
}

fn build_progress_bar(silent: bool, size: u64, verb: &str, name: &str) -> ProgressBar {
    if silent {
        return ProgressBar::hidden();
    }
    let pb = ProgressBar::new(size);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{msg}\n{wide_bar} {bytes}/{total_bytes} ({bytes_per_sec}) ETA: {eta}")
            .unwrap()
            .progress_chars("=>-"),
    );
    pb.set_message(format!("{} {}", verb, name));
    pb.enable_steady_tick(Duration::from_millis(100));
    pb
}

/// Extract filename from Content-Disposition header or source path.
///
/// SECURITY: the Content-Disposition header is server-controlled. A malicious
/// server (or a MITM on plaintext connections) could return a value like
/// `../../.bashrc` to make the *client* overwrite arbitrary local files. We
/// therefore reduce any candidate to its final path component and reject
/// traversal segments outright.
fn extract_filename(resp: &reqwest::Response, source: &str) -> String {
    if let Some(cd) = resp.headers().get("content-disposition") {
        if let Ok(cd_str) = cd.to_str() {
            if let Some(idx) = cd_str.find("filename=") {
                let name_part = &cd_str[idx + 9..];
                let name = name_part.trim_matches('"').trim();
                if let Some(safe) = sanitize_download_name(name) {
                    return safe;
                }
            }
        }
    }

    let candidate = source
        .rsplit('/')
        .next()
        .unwrap_or("download")
        .split('?')
        .next()
        .unwrap_or("download");
    sanitize_download_name(candidate).unwrap_or_else(|| "download".to_string())
}

/// Reduce a candidate download name to a bare file name: strip any directory
/// components (both `/` and `\` separators) and reject empty/traversal names.
fn sanitize_download_name(name: &str) -> Option<String> {
    let base = name.rsplit(['/', '\\']).next()?;
    if base.is_empty() || base == "." || base == ".." {
        return None;
    }
    Some(base.to_string())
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
