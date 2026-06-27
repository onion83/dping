use crate::client::SpeedtestResult;
use serde_json::Value;

/// Render probe results as a horizontal comparison table
pub fn render_probe_results(
    probe_type: &str,
    host: &str,
    labels: &[String],
    results: &[Value],
) -> anyhow::Result<()> {
    let col_width = 30;

    println!();
    println!("{}", "=".repeat(80));
    println!("  Action: probe   Type: {}   Host: {}", probe_type, host);
    println!("{}", "=".repeat(80));

    // Determine status for each endpoint
    let statuses: Vec<&str> = results
        .iter()
        .map(|r| {
            let status = r.get("status").and_then(|v| v.as_u64()).unwrap_or(0);
            if status == 200 {
                "OK"
            } else {
                "FAIL"
            }
        })
        .collect();

    // Header row: endpoint labels (aliases)
    print!("  ");
    for label in labels {
        let display = if label.len() > col_width - 2 {
            format!("{}..", &label[..col_width - 4])
        } else {
            label.clone()
        };
        print!("{:<width$}|", display, width = col_width);
    }
    println!();
    println!("  {}", "-".repeat(col_width * labels.len()));

    // Content rows per probe type
    match probe_type {
        "ping" | "tcping" | "httping" | "icmp" => {
            render_ping_table(results, col_width);
        }
        "httpcheck" => {
            render_httpcheck_table(results, col_width);
        }
        "dns" => {
            render_dns_table(results, col_width);
        }
        "mtr" => {
            render_mtr_table(results, col_width);
        }
        "sslinfo" => {
            render_sslinfo_table(results, col_width);
        }
        _ => {
            // Fallback: pretty print JSON
            for (i, result) in results.iter().enumerate() {
                let label = labels.get(i).map(|s| s.as_str()).unwrap_or("unknown");
                println!("--- {} ---", label);
                let pretty = serde_json::to_string_pretty(result)?;
                println!("{}", pretty);
            }
        }
    }

    println!("  {}", "-".repeat(col_width * labels.len()));

    // Status row
    print!("  ");
    for st in &statuses {
        print!("{:<width$}|", st, width = col_width);
    }
    println!();
    println!("{}", "=".repeat(80));

    Ok(())
}

fn render_ping_table(results: &[Value], col_width: usize) {
    let fields = [
        ("avg", "ms"),
        ("min", "ms"),
        ("max", "ms"),
        ("p50", "ms"),
        ("p95", "ms"),
        ("p99", "ms"),
        ("stddev", "ms"),
        ("jitter", "ms"),
        ("loss", "%"),
    ];

    for (key, unit) in &fields {
        print!("  ");
        for result in results {
            let content = result
                .get("data")
                .and_then(|d| d.get("content"))
                .cloned()
                .unwrap_or_default();
            let val = content.get(key).and_then(|v| v.as_f64()).unwrap_or(0.0);
            let cell = format!("{:.2}{}", val, unit);
            print!("{:<width$}|", cell, width = col_width);
        }
        println!("  {}", key);
    }
}

fn render_httpcheck_table(results: &[Value], col_width: usize) {
    for result in results {
        let content = result
            .get("data")
            .and_then(|d| d.get("content"))
            .cloned()
            .unwrap_or_default();
        let status = content.get("status").and_then(|v| v.as_u64()).unwrap_or(0);

        print!("  ");
        let cell = format!("HTTP {}", status);
        print!("{:<width$}|", cell, width = col_width);
        println!("  status");
    }

    print!("  ");
    for result in results {
        let target_ip = result
            .get("data")
            .and_then(|d| d.get("target_ip"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let cell = if target_ip.len() > col_width - 2 {
            format!("{}..", &target_ip[..col_width - 4])
        } else {
            target_ip.to_string()
        };
        print!("{:<width$}|", cell, width = col_width);
    }
    println!("  target-ip");

    print!("  ");
    for result in results {
        let content = result
            .get("data")
            .and_then(|d| d.get("content"))
            .cloned()
            .unwrap_or_default();
        let body = content.get("body").and_then(|v| v.as_str()).unwrap_or("");
        let preview: String = body.chars().take(col_width - 4).collect();
        print!("{:<width$}|", preview, width = col_width);
    }
    println!("  body");
}

fn render_dns_table(results: &[Value], col_width: usize) {
    for result in results {
        let content = result
            .get("data")
            .and_then(|d| d.get("content"))
            .cloned()
            .unwrap_or_default();
        let qtype = content.get("type").and_then(|v| v.as_str()).unwrap_or("");

        print!("  ");
        let cell = format!("{}", qtype);
        print!("{:<width$}|", cell, width = col_width);
        println!("  qtype");
        break;
    }

    print!("  ");
    for result in results {
        let content = result
            .get("data")
            .and_then(|d| d.get("content"))
            .cloned()
            .unwrap_or_default();
        let ttl = content.get("ttl").and_then(|v| v.as_u64()).unwrap_or(0);
        print!("{:<width$}|", format!("TTL: {}", ttl), width = col_width);
    }
    println!("  ttl");

    // Print answer records (first few)
    let max_lines = 5;
    for line_idx in 0..max_lines {
        print!("  ");
        let mut has_data = false;
        for result in results {
            let content = result
                .get("data")
                .and_then(|d| d.get("content"))
                .cloned()
                .unwrap_or_default();
            let answer = content.get("answer").and_then(|v| v.as_str()).unwrap_or("");
            let lines: Vec<&str> = answer.lines().collect();
            let cell = lines.get(line_idx).map(|s| {
                if s.len() > col_width - 2 {
                    format!("{}..", &s[..col_width - 4])
                } else {
                    s.to_string()
                }
            }).unwrap_or_default();
            if !cell.is_empty() {
                has_data = true;
            }
            print!("{:<width$}|", cell, width = col_width);
        }
        if !has_data {
            println!();
            break;
        }
        println!("  answer[{}]", line_idx);
    }
}

fn render_mtr_table(results: &[Value], col_width: usize) {
    // MTR reports are large, print first hub per endpoint
    for result in results {
        let content = result
            .get("data")
            .and_then(|d| d.get("content"))
            .cloned()
            .unwrap_or_default();
        if let Some(report) = content.get("report") {
            if let Some(hubs) = report.get("hubs").and_then(|h| h.as_array()) {
                if let Some(first_hub) = hubs.first() {
                    let host = first_hub.get("host").and_then(|v| v.as_str()).unwrap_or("");
                    let avg = first_hub.get("Avg").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    print!("  ");
                    let cell = format!("{} ({:.1}ms)", host, avg);
                    let cell = if cell.len() > col_width - 2 {
                        format!("{}..", &cell[..col_width - 4])
                    } else {
                        cell
                    };
                    print!("{:<width$}|", cell, width = col_width);
                    println!("  first hop");
                    break;
                }
            }
        }
        print!("  ");
        print!("{:<width$}|", "N/A", width = col_width);
        println!("  first hop");
        break;
    }

    // Print JSON for detailed view
    for (_i, result) in results.iter().enumerate() {
        let content = result
            .get("data")
            .and_then(|d| d.get("content"))
            .cloned()
            .unwrap_or_default();
        if let Some(report) = content.get("report") {
            let hubs = report.get("hubs").and_then(|h| h.as_array());
            if let Some(hubs) = hubs {
                let count = hubs.len();
                print!("  ");
                print!("{:<width$}|", format!("{} hops", count), width = col_width);
            }
        }
    }
    println!("  hops");
}

fn render_sslinfo_table(results: &[Value], col_width: usize) {
    let fields = [
        ("resolve_ip", "resolve_ip"),
        ("issuer", "issuer"),
        ("valid_from", "valid_from"),
        ("valid_to", "valid_to"),
    ];

    for (key, label) in &fields {
        print!("  ");
        for result in results {
            let content = result
                .get("data")
                .and_then(|d| d.get("content"))
                .cloned()
                .unwrap_or_default();
            let val = content.get(key).and_then(|v| v.as_str()).unwrap_or("");
            let cell = if val.len() > col_width - 2 {
                format!("{}..", &val[..col_width - 4])
            } else {
                val.to_string()
            };
            print!("{:<width$}|", cell, width = col_width);
        }
        println!("  {}", label);
    }

    // valid_days
    print!("  ");
    for result in results {
        let content = result
            .get("data")
            .and_then(|d| d.get("content"))
            .cloned()
            .unwrap_or_default();
        let days = content.get("valid_days").and_then(|v| v.as_i64()).unwrap_or(0);
        print!("{:<width$}|", format!("{} days", days), width = col_width);
    }
    println!("  valid_days");

    // domains (truncated)
    print!("  ");
    for result in results {
        let content = result
            .get("data")
            .and_then(|d| d.get("content"))
            .cloned()
            .unwrap_or_default();
        let val = content.get("domains").and_then(|v| v.as_str()).unwrap_or("");
        let cell = if val.len() > col_width - 2 {
            format!("{}..", &val[..col_width - 4])
        } else {
            val.to_string()
        };
        print!("{:<width$}|", cell, width = col_width);
    }
    println!("  domains");
}

/// Render speedtest results
pub fn render_speedtest_results(
    endpoints: &[String],
    results: &[SpeedtestResult],
) -> anyhow::Result<()> {
    let col_width = 30;

    println!();
    println!("{}", "=".repeat(80));
    println!("  Action: dping   Type: speedtest");
    println!("{}", "=".repeat(80));

    // Header
    print!("  ");
    for ep in endpoints {
        let label = if ep.len() > col_width - 2 {
            format!("{}..", &ep[..col_width - 4])
        } else {
            ep.clone()
        };
        print!("{:<width$}|", label, width = col_width);
    }
    println!();
    println!("  {}", "-".repeat(col_width * endpoints.len()));

    // Download
    print!("  ");
    for result in results {
        let cell = format!("{:.2} Mbps", result.download_mbps);
        print!("{:<width$}|", cell, width = col_width);
    }
    println!("  Download");

    // Upload
    print!("  ");
    for result in results {
        let cell = format!("{:.2} Mbps", result.upload_mbps);
        print!("{:<width$}|", cell, width = col_width);
    }
    println!("  Upload");

    println!("{}", "=".repeat(80));

    Ok(())
}

/// Render simple results view
pub fn render_simple_results(
    probe_type: &str,
    host: &str,
    labels: &[String],
    results: &[Value],
) -> anyhow::Result<()> {
    // For unsupported types, fallback to tui view
    match probe_type {
        "ping" | "tcping" | "httping" | "icmp" => {
            render_simple_ping(probe_type, host, labels, results);
        }
        "dns" => {
            render_simple_dns(host, labels, results);
        }
        "sslinfo" => {
            render_simple_sslinfo(labels, results);
        }
        _ => {
            // Fallback to tui view
            return render_probe_results(probe_type, host, labels, results);
        }
    }
    Ok(())
}

/// Render simple ping/tcping/httping results
fn render_simple_ping(probe_type: &str, host: &str, labels: &[String], results: &[Value]) {
    // Get mode from first result (ping_mode/tcping_mode live at data level, not data.content)
    let mode = if let Some(first) = results.first() {
        let data = first.get("data").cloned().unwrap_or_default();
        if probe_type == "tcping" {
            data.get("tcping_mode").and_then(|v| v.as_str()).unwrap_or("full").to_string()
        } else if probe_type == "ping" {
            data.get("ping_mode").and_then(|v| v.as_str()).unwrap_or("native").to_string()
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    // Header
    let header = if mode.is_empty() {
        format!("--- {} | {} ---", probe_type, host)
    } else {
        format!("--- {} | {} ({}) ---", probe_type, host, mode)
    };
    println!("{}", header);

    // Results
    for (i, result) in results.iter().enumerate() {
        let label = labels.get(i).map(|s| s.as_str()).unwrap_or("unknown");
        let status = result.get("status").and_then(|v| v.as_u64()).unwrap_or(0);

        if status != 200 {
            let msg = result.get("message").and_then(|v| v.as_str()).unwrap_or("unknown error");
            println!("{} => ERROR / {}", label, msg);
            continue;
        }

        let content = result.get("data").and_then(|d| d.get("content")).cloned().unwrap_or_default();
        let p95 = content.get("p95").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let loss = content.get("loss").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let jitter = content.get("jitter").and_then(|v| v.as_f64()).unwrap_or(-1.0);

        let jitter_str = if jitter < 0.0 {
            "-1".to_string()
        } else {
            format!("{:.2}", jitter)
        };

        println!("{} => {:.2} ms / {:.2}% / {}", label, p95, loss, jitter_str);
    }
}

/// Render simple dns results
fn render_simple_dns(host: &str, labels: &[String], results: &[Value]) {
    // Get qtype from first result
    let qtype = if let Some(first) = results.first() {
        let content = first.get("data").and_then(|d| d.get("content")).cloned().unwrap_or_default();
        content.get("type").and_then(|v| v.as_str()).unwrap_or("A").to_uppercase()
    } else {
        "A".to_string()
    };

    println!("--- dns | {} | qtype: {} ---", host, qtype);

    for (i, result) in results.iter().enumerate() {
        let label = labels.get(i).map(|s| s.as_str()).unwrap_or("unknown");
        let status = result.get("status").and_then(|v| v.as_u64()).unwrap_or(0);

        if status != 200 {
            let msg = result.get("message").and_then(|v| v.as_str()).unwrap_or("unknown error");
            println!("{} => ERROR / {}", label, msg);
            continue;
        }

        let content = result.get("data").and_then(|d| d.get("content")).cloned().unwrap_or_default();
        let answer = content.get("answer").and_then(|v| v.as_str()).unwrap_or("N/A");

        // Take first line of answer for display
        let first_line = answer.lines().next().unwrap_or("N/A");
        println!("{} => {}", label, first_line);
    }
}

/// Render simple sslinfo results
fn render_simple_sslinfo(labels: &[String], results: &[Value]) {
    println!("--- sslinfo ---");

    for (i, result) in results.iter().enumerate() {
        let label = labels.get(i).map(|s| s.as_str()).unwrap_or("unknown");
        let status = result.get("status").and_then(|v| v.as_u64()).unwrap_or(0);

        if status != 200 {
            let msg = result.get("message").and_then(|v| v.as_str()).unwrap_or("unknown error");
            println!("{} => ERROR / {}", label, msg);
            continue;
        }

        let content = result.get("data").and_then(|d| d.get("content")).cloned().unwrap_or_default();
        let issuer = content.get("issuer").and_then(|v| v.as_str()).unwrap_or("N/A");
        let valid_days = content.get("valid_days").and_then(|v| v.as_i64()).unwrap_or(0);

        // Truncate issuer to 20 chars
        let issuer_short: String = issuer.chars().take(20).collect();
        let issuer_display = if issuer.len() > 20 {
            format!("{}...", issuer_short)
        } else {
            issuer_short
        };

        println!("{} => {}  {} days", label, issuer_display, valid_days);
    }
}
