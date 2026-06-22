use super::ProbeParams;
use dping::proto::{PingContent, ProbeContent};
use dping::stats::calculate_ping_stats;
use std::time::{Duration, Instant};
use tokio::time::timeout;

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeContent> {
    // URL takes highest priority — overrides host/port/http_domain/http_path/ssl
    let (target_url, host_header) = if let Some(url) = &params.url {
        let parsed = url::Url::parse(url)?;
        let host = parsed.host_str().unwrap_or("");
        let is_ssl = parsed.scheme() == "https";
        let url_str = if is_ssl || params.ssl {
            format!("https://{}{}", parsed.authority(), parsed.path())
        } else {
            format!("http://{}{}", parsed.authority(), parsed.path())
        };
        (url_str, host.to_string())
    } else {
        let scheme = if params.ssl { "https" } else { "http" };
        let domain = params.http_domain.as_deref().unwrap_or(&params.host);
        let port_str = if (params.ssl && params.port == 443) || (!params.ssl && params.port == 80) {
            String::new()
        } else {
            format!(":{}", params.port)
        };
        let url = format!("{}://{}{}{}", scheme, &params.host, port_str, params.http_path);
        (url, domain.to_string())
    };

    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(params.timeout_ms))
        .user_agent(get_ua(&params.http_ua))
        .build()?;

    let mut results: Vec<Option<f64>> = Vec::with_capacity(params.count as usize);

    for i in 0..params.count {
        let url_clone = target_url.clone();
        let host_clone = host_header.clone();
        let client_clone = client.clone();
        let method_str = params.http_method.clone();

        let result = timeout(
            Duration::from_millis(params.timeout_ms),
            async move {
                let start = Instant::now();
                let method = reqwest::Method::from_bytes(method_str.as_bytes())?;
                let request = client_clone
                    .request(method, &url_clone)
                    .header("Host", &host_clone);

                // send() completes when response headers are received (TTFB)
                let response = request.send().await?;
                let ttfb = start.elapsed().as_secs_f64() * 1000.0;

                // Consume the response body to complete the request
                let _ = response.bytes().await;

                Ok::<f64, anyhow::Error>(ttfb)
            },
        )
        .await;

        match result {
            Ok(Ok(ms)) => {
                tracing::debug!("httping {} seq={}: {}ms", target_url, i, ms);
                results.push(Some(ms));
            }
            Ok(Err(e)) => {
                tracing::debug!("httping {} seq={}: error: {}", target_url, i, e);
                results.push(None);
            }
            Err(_) => {
                tracing::debug!("httping {} seq={}: timeout", target_url, i);
                results.push(None);
            }
        }

        if i < params.count - 1 {
            tokio::time::sleep(Duration::from_millis(params.interval_ms)).await;
        }
    }

    let stats = calculate_ping_stats(&results, params.count as usize);

    Ok(ProbeContent::Ping(PingContent {
        avg: stats.avg,
        min: stats.min,
        max: stats.max,
        p50: stats.p50,
        p95: stats.p95,
        p99: stats.p99,
        stddev: stats.stddev,
        jitter: stats.jitter,
        loss: stats.loss,
    }))
}

fn get_ua(preset: &str) -> String {
    match preset.to_lowercase().as_str() {
        "chrome" => "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36".into(),
        "safari" => "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15".into(),
        "ie" => "Mozilla/5.0 (Windows NT 10.0; Trident/7.0; rv:11.0) like Gecko".into(),
        _ => "dping/2026.06.22".into(),
    }
}
