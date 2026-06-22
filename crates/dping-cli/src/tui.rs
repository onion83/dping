use crate::client::SpeedtestResult;
use serde_json::Value;

/// Render API probe results as a TUI table
pub fn render_api_results(
    probe_type: &str,
    host: &str,
    endpoints: &[String],
    results: &[Value],
) -> anyhow::Result<()> {
    // Use plain text table (no ratatui dependency to keep binary small)
    // For TUI mode, use ratatui later
    let _header_width = endpoints.iter().map(|e| e.len() + 2).max().unwrap_or(20).max(20);

    // Header
    println!();
    println!("{}", "=".repeat(80));
    println!("  Action: dping   Type: {}", probe_type);
    println!("  Host: {}", host);
    println!("{}", "=".repeat(80));

    // Print results per endpoint
    for (i, result) in results.iter().enumerate() {
        let endpoint = endpoints.get(i).map(|s| s.as_str()).unwrap_or("unknown");
        println!();
        println!("--- Endpoint: {} ---", endpoint);

        let status = result.get("status").and_then(|v| v.as_u64()).unwrap_or(0);
        let message = result.get("message").and_then(|v| v.as_str()).unwrap_or("");
        let server = result.get("server").and_then(|v| v.as_str()).unwrap_or("");

        if status != 200 {
            println!("  Status: FAIL ({})", status);
            println!("  Message: {}", message);
            continue;
        }

        println!("  Status: OK");
        println!("  Server: {}", server);

        if let Some(data) = result.get("data") {
            if let Some(content) = data.get("content") {
                print_content(probe_type, content);
            }
        }
    }

    println!();
    println!("{}", "=".repeat(80));

    Ok(())
}

fn print_content(probe_type: &str, content: &Value) {
    match probe_type {
        "ping" | "tcping" | "httping" => {
            print_ping_content(content);
        }
        "httpcheck" => {
            println!("  Status Code: {}", content.get("status").and_then(|v| v.as_u64()).unwrap_or(0));
            println!("  Server IP:   {}", content.get("server-ip").and_then(|v| v.as_str()).unwrap_or(""));
            if let Some(headers) = content.get("headers").and_then(|v| v.as_str()) {
                if !headers.is_empty() {
                    println!("  Headers (first 200 chars):");
                    let preview: String = headers.chars().take(200).collect();
                    println!("    {}", preview);
                }
            }
            if let Some(body) = content.get("body").and_then(|v| v.as_str()) {
                if !body.is_empty() {
                    println!("  Body (preview): {}", body);
                }
            }
        }
        "dns" => {
            println!("  Query Type: {}", content.get("type").and_then(|v| v.as_str()).unwrap_or(""));
            println!("  DNS Server: {}", content.get("server-ip").and_then(|v| v.as_str()).unwrap_or(""));
            println!("  TTL:        {}", content.get("ttl").and_then(|v| v.as_u64()).unwrap_or(0));
            if let Some(answer) = content.get("answer").and_then(|v| v.as_str()) {
                for line in answer.lines() {
                    println!("  Answer:     {}", line);
                }
            }
        }
        "mtr" => {
            if let Some(report) = content.get("report") {
                let pretty = serde_json::to_string_pretty(report).unwrap_or_default();
                for line in pretty.lines() {
                    println!("  {}", line);
                }
            }
        }
        "sslinfo" => {
            println!("  Resolved IPs: {}", content.get("resolve_ip").and_then(|v| v.as_str()).unwrap_or(""));
            println!("  Issuer:       {}", content.get("issuer").and_then(|v| v.as_str()).unwrap_or(""));
            println!("  Domains:      {}", content.get("domains").and_then(|v| v.as_str()).unwrap_or(""));
            println!("  Valid From:   {}", content.get("valid_from").and_then(|v| v.as_str()).unwrap_or(""));
            println!("  Valid To:     {}", content.get("valid_to").and_then(|v| v.as_str()).unwrap_or(""));
            println!("  Days Left:    {}", content.get("valid_days").and_then(|v| v.as_i64()).unwrap_or(0));
        }
        _ => {
            let pretty = serde_json::to_string_pretty(content).unwrap_or_default();
            println!("{}", pretty);
        }
    }
}

fn print_ping_content(content: &Value) {
    let avg = content.get("avg").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let min = content.get("min").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let max = content.get("max").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let p50 = content.get("p50").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let p95 = content.get("p95").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let p99 = content.get("p99").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let stddev = content.get("stddev").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let jitter = content.get("jitter").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let loss = content.get("loss").and_then(|v| v.as_f64()).unwrap_or(0.0);

    println!("  avg={:.2}ms  min={:.2}ms  max={:.2}ms", avg, min, max);
    println!("  p50={:.2}ms  p95={:.2}ms  p99={:.2}ms", p50, p95, p99);
    println!("  stddev={:.2}ms  jitter={:.2}ms  loss={:.1}%", stddev, jitter, loss);
}

/// Render speedtest results
pub fn render_speedtest_results(
    endpoints: &[String],
    results: &[SpeedtestResult],
) -> anyhow::Result<()> {
    println!();
    println!("{}", "=".repeat(80));
    println!("  Action: dping   Type: speedtest");
    println!("{}", "=".repeat(80));

    for (i, result) in results.iter().enumerate() {
        let endpoint = endpoints.get(i).map(|s| s.as_str()).unwrap_or("unknown");
        println!();
        println!("--- Endpoint: {} ---", endpoint);
        println!("  Download:  {:.2} Mbps", result.download_mbps);
        println!("  Upload:    {:.2} Mbps", result.upload_mbps);
        println!("  Latency:   {:.2} ms", result.latency_ms);
    }

    println!();
    println!("{}", "=".repeat(80));

    Ok(())
}
