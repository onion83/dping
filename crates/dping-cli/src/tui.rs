use crate::client::SpeedtestResult;
use colored::Colorize;
use serde_json::Value;

/// 按字符数截断字符串，避免字节切片在多字节 UTF-8 字符上 panic。
/// 超出 max_chars 时追加 ".."。
/// 惰性迭代截断：无需先把整个字符串 collect 成 Vec<char>（两次分配）。
fn truncate_chars(s: &str, max_chars: usize) -> String {
    match s.char_indices().nth(max_chars) {
        // 字符串不超过 max_chars 个字符：无需截断
        None => s.to_string(),
        // 第 max_chars 个字符的起始字节处切断
        Some((byte_idx, _)) => format!("{}..", &s[..byte_idx]),
    }
}

/// Render probe results as a horizontal comparison table
pub fn render_probe_results(
    probe_type: &str,
    host: &str,
    labels: &[String],
    results: &[Value],
) -> anyhow::Result<()> {
    let col_width = 30;

    println!();
    println!("{}", "=".repeat(80).bright_cyan());
    println!(
        "{}",
        format!("  Action: probe   Type: {}   Host: {}", probe_type, host).bright_cyan()
    );
    println!("{}", "=".repeat(80).bright_cyan());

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
        let display = truncate_chars(label, col_width - 4);
        print!("{:<width$}|", display, width = col_width);
    }
    println!();
    println!("  {}", "-".repeat(col_width * labels.len()));

    // Content rows per probe type
    match probe_type {
        "ping" | "tcping" | "httping" => {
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
        let cell = truncate_chars(target_ip, col_width - 4);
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
    if let Some(result) = results.first() {
        let content = result
            .get("data")
            .and_then(|d| d.get("content"))
            .cloned()
            .unwrap_or_default();
        let qtype = content.get("type").and_then(|v| v.as_str()).unwrap_or("");

        print!("  ");
        print!("{:<width$}|", qtype, width = col_width);
        println!("  qtype");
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
            let cell = lines
                .get(line_idx)
                .map(|s| truncate_chars(s, col_width - 4))
                .unwrap_or_default();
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
    if let Some(result) = results.first() {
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
                    let cell = truncate_chars(&format!("{} ({:.1}ms)", host, avg), col_width - 4);
                    print!("{:<width$}|", cell, width = col_width);
                    println!("  first hop");
                } else {
                    print!("  ");
                    print!("{:<width$}|", "N/A", width = col_width);
                    println!("  first hop");
                }
            } else {
                print!("  ");
                print!("{:<width$}|", "N/A", width = col_width);
                println!("  first hop");
            }
        } else {
            print!("  ");
            print!("{:<width$}|", "N/A", width = col_width);
            println!("  first hop");
        }
    }

    // Print JSON for detailed view
    for result in results {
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
            let cell = truncate_chars(val, col_width - 4);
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
        let days = content
            .get("valid_days")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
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
        let val = content
            .get("domains")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let cell = truncate_chars(val, col_width - 4);
        print!("{:<width$}|", cell, width = col_width);
    }
    println!("  domains");
}

/// Render speedtest results — 双计数对比表（接收方权威 + 发送方对比）+ UDP 丢包统计
pub fn render_speedtest_results(
    endpoints: &[String],
    results: &[SpeedtestResult],
    args: &crate::SpeedtestArgs,
) -> anyhow::Result<()> {
    let mode = args.mode.as_deref().unwrap_or("tcp");
    let bidir = args.bidir.as_deref().unwrap_or("dl");
    let dl_concurrency = args.dl_concurrency.unwrap_or(5);
    let ul_concurrency = args.ul_concurrency.unwrap_or(5);
    let dl_timeout = args.dl_timeout.unwrap_or(10);
    let ul_timeout = args.ul_timeout.unwrap_or(10);
    let mode_upper = mode.to_uppercase();
    let bidir_upper = bidir.to_uppercase();

    println!();
    println!("{}", "=".repeat(100).bright_cyan());
    println!(
        "{}",
        format!(
            "  Model: probe  Action: speedtest  | Mode: {} Bidir: {} Conc: {}/{} Timeout: {}/{}s",
            mode_upper, bidir_upper, dl_concurrency, ul_concurrency, dl_timeout, ul_timeout
        )
        .bright_cyan()
    );
    println!("{}", "=".repeat(100).bright_cyan());

    // 列宽：内容驱动，固定下限
    let dl_recv_w = results
        .iter()
        .map(|r| display_width(&format!("{:.2} Mbps", r.download_recv_mbps)))
        .chain(std::iter::once(display_width("Download")))
        .max()
        .unwrap_or(14)
        .max(14);
    let ul_recv_w = results
        .iter()
        .map(|r| display_width(&fmt_opt_mbps(r.upload_recv_mbps)))
        .chain(std::iter::once(display_width("Upload")))
        .max()
        .unwrap_or(14)
        .max(14);
    let dl_send_w = results
        .iter()
        .map(|r| display_width(&format!("{:.2} Mbps", r.download_send_mbps)))
        .chain(std::iter::once(display_width("Download")))
        .max()
        .unwrap_or(14)
        .max(14);
    let ul_send_w = results
        .iter()
        .map(|r| display_width(&format!("{:.2} Mbps", r.upload_send_mbps)))
        .chain(std::iter::once(display_width("Upload")))
        .max()
        .unwrap_or(14)
        .max(14);
    let jitter_w = 10;
    let loss_w = 8;

    let label_w = endpoints
        .iter()
        .map(|e| display_width(e))
        .chain(std::iter::once(display_width("endpoint")))
        .max()
        .unwrap_or(10)
        .max(10);

    let total_w = label_w
        + 3
        + (dl_recv_w + 3)
        + (ul_recv_w + 3)
        + (dl_send_w + 3)
        + (ul_send_w + 3)
        + (jitter_w + 3)
        + (loss_w + 3);
    let sep = "─".repeat(total_w);
    println!("{}", sep.bright_cyan());

    // 表头第一行：REAL / THEORY 分组
    print!("{}", pad_str("", label_w, Align::Left));
    print!(
        " | {}",
        pad_str(
            "--------  REAL  --------",
            dl_recv_w + ul_recv_w + 3,
            Align::Center
        )
        .bright_green()
    );
    print!(
        " | {}",
        pad_str(
            "------  THEORY  ------",
            dl_send_w + ul_send_w + 3,
            Align::Center
        )
        .bright_yellow()
    );
    print!(" | {}", pad_str("", jitter_w + loss_w + 6, Align::Center));
    println!();

    // 表头第二行：列名
    print!("{}", pad_str("endpoint", label_w, Align::Left));
    print!(
        " | {}",
        pad_str("Download", dl_recv_w, Align::Center).bright_green()
    );
    print!(
        " | {}",
        pad_str("Upload", ul_recv_w, Align::Center).bright_green()
    );
    print!(
        " | {}",
        pad_str("Download", dl_send_w, Align::Center).bright_yellow()
    );
    print!(
        " | {}",
        pad_str("Upload", ul_send_w, Align::Center).bright_yellow()
    );
    print!(
        " | {}",
        pad_str("JITTER", jitter_w, Align::Center).bright_cyan()
    );
    print!(
        " | {}",
        pad_str("LOSS %", loss_w, Align::Center).bright_cyan()
    );
    println!();
    println!("{}", sep.bright_cyan());

    // 数据行
    for (i, result) in results.iter().enumerate() {
        let ep = endpoints.get(i).map(|s| s.as_str()).unwrap_or("unknown");
        let label = truncate_to_width(ep, label_w);
        print!("{}", pad_str(&label, label_w, Align::Left));

        // Download recv (权威，绿色)
        let cell = format!("{:.2} Mbps", result.download_recv_mbps);
        print!(" | {}", pad_str(&cell, dl_recv_w, Align::Center).green());

        // Upload recv (权威，绿色)
        let cell = fmt_opt_mbps(result.upload_recv_mbps);
        let ul_recv_colored = if result.upload_recv_mbps > 0.0 {
            pad_str(&cell, ul_recv_w, Align::Center).green()
        } else {
            pad_str("-", ul_recv_w, Align::Center).bright_black()
        };
        print!(" | {}", ul_recv_colored);

        // Download send (对比，黄色)
        let cell = format!("{:.2} Mbps", result.download_send_mbps);
        print!(" | {}", pad_str(&cell, dl_send_w, Align::Center).yellow());

        // Upload send (对比，黄色)
        let cell = format!("{:.2} Mbps", result.upload_send_mbps);
        print!(" | {}", pad_str(&cell, ul_send_w, Align::Center).yellow());

        // Jitter (有 UDP 数据时显示)
        if result.udp_jitter_ms > 0.0 {
            let jit_cell = format!("{:.2} ms", result.udp_jitter_ms);
            let jit_colored = if result.udp_jitter_ms <= 50.0 {
                jit_cell.green()
            } else if result.udp_jitter_ms <= 100.0 {
                jit_cell.yellow()
            } else {
                jit_cell.red()
            };
            print!(
                " | {}",
                pad_str(&jit_colored.to_string(), jitter_w, Align::Center)
            );
        } else {
            print!(
                " | {}",
                pad_str("-", jitter_w, Align::Center).bright_black()
            );
        }

        // Loss % (有 UDP 数据时显示)
        if result.udp_total > 0 {
            let loss_pct = (result.udp_lost as f64 / result.udp_total as f64) * 100.0;
            let pct_cell = format!("{:.2}%", loss_pct);
            let pct_colored = if loss_pct <= 1.0 {
                pct_cell.green()
            } else if loss_pct <= 5.0 {
                pct_cell.yellow()
            } else {
                pct_cell.red()
            };
            print!(
                " | {}",
                pad_str(&pct_colored.to_string(), loss_w, Align::Center)
            );
        } else {
            print!(" | {}", pad_str("-", loss_w, Align::Center).bright_black());
        }

        println!();
    }
    println!("{}", sep.bright_cyan());

    println!();
    println!(
        "{}",
        "图例: 绿色=接收方权威值, 黄色=发送方对比值, - 无数据".bright_black()
    );
    println!("{}", "=".repeat(80));

    Ok(())
}

/// 格式化可选的 Mbps 值（0 显示为 N/A，便于区分"未测"与"测得 0"）
fn fmt_opt_mbps(mbps: f64) -> String {
    if mbps > 0.0 {
        format!("{:.2} Mbps", mbps)
    } else {
        "N/A".to_string()
    }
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
        "ping" | "tcping" | "httping" => {
            render_simple_ping(probe_type, host, labels, results);
        }
        "httpload" => {
            render_simple_httpload(host, labels, results);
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

/// Render simple ping/tcping/httping results as a colored table
fn render_simple_ping(probe_type: &str, host: &str, labels: &[String], results: &[Value]) {
    // Get mode from first result
    let mode = if let Some(first) = results.first() {
        let data = first.get("data").cloned().unwrap_or_default();
        if probe_type == "tcping" {
            data.get("tcping_mode")
                .and_then(|v| v.as_str())
                .unwrap_or("full")
                .to_string()
        } else if probe_type == "ping" {
            data.get("ping_mode")
                .and_then(|v| v.as_str())
                .unwrap_or("native")
                .to_string()
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    // Header in cyan
    let header = if mode.is_empty() {
        format!("--- {} | {} ---", probe_type, host)
    } else {
        format!("--- {} | {} ({}) ---", probe_type, host, mode)
    };
    println!("{}", header.bright_cyan());

    // Collect entries: (label, p95, loss, jitter, status, msg)
    let mut entries: Vec<(&str, f64, f64, f64, u64, &str)> = results
        .iter()
        .enumerate()
        .map(|(i, result)| {
            let label = labels.get(i).map(|s| s.as_str()).unwrap_or("unknown");
            let status = result.get("status").and_then(|v| v.as_u64()).unwrap_or(0);
            let msg = result
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown error");

            if status != 200 {
                return (label, 0.0, 0.0, -1.0, status, msg);
            }

            let content = result
                .get("data")
                .and_then(|d| d.get("content"))
                .cloned()
                .unwrap_or_default();
            let p95 = content.get("p95").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let loss = content.get("loss").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let jitter = content
                .get("jitter")
                .and_then(|v| v.as_f64())
                .unwrap_or(-1.0);

            (label, p95, loss, jitter, status, msg)
        })
        .collect();

    // Sort by P95 descending (worst first)
    entries.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    // Build display strings for each cell (plain text, no color codes yet)
    struct Row {
        label: String,
        rtt: String,
        loss: String,
        jitter: String,
        is_error: bool,
        msg: String,
    }

    let rows: Vec<Row> = entries
        .iter()
        .map(|(label, p95, loss, jitter, status, msg)| {
            if *status != 200 {
                Row {
                    label: label.to_string(),
                    rtt: String::new(),
                    loss: String::new(),
                    jitter: String::new(),
                    is_error: true,
                    msg: msg.to_string(),
                }
            } else {
                Row {
                    label: label.to_string(),
                    rtt: format!("{:.2}ms", p95),
                    loss: format!("{:.2}%", loss),
                    jitter: if *jitter < 0.0 {
                        "-1".to_string()
                    } else {
                        format!("{:.2}", jitter)
                    },
                    is_error: false,
                    msg: String::new(),
                }
            }
        })
        .collect();

    // Label column width: max of all label display widths (not median), min 10
    let label_w = rows
        .iter()
        .map(|r| display_width(&r.label))
        .chain(std::iter::once(display_width("label")))
        .max()
        .unwrap_or(10)
        .max(10);

    // Other column widths: only from non-error rows + header
    let rtt_w = rows
        .iter()
        .filter(|r| !r.is_error)
        .map(|r| display_width(&r.rtt))
        .chain(std::iter::once(display_width("RTT")))
        .max()
        .unwrap_or(3)
        .max(6);
    let loss_w = rows
        .iter()
        .filter(|r| !r.is_error)
        .map(|r| display_width(&r.loss))
        .chain(std::iter::once(display_width("丢包率")))
        .max()
        .unwrap_or(6)
        .max(6);
    let jit_w = rows
        .iter()
        .filter(|r| !r.is_error)
        .map(|r| display_width(&r.jitter))
        .chain(std::iter::once(display_width("抖动")))
        .max()
        .unwrap_or(2)
        .max(4);

    // Separator
    let total_w = label_w + rtt_w + loss_w + jit_w + 9; // 9 = " | " * 3
    let sep = "─".repeat(total_w);
    println!("{}", sep.bright_cyan());

    // Header row (centered)
    println!(
        "{} | {} | {} | {}",
        pad_str("label", label_w, Align::Left),
        pad_str("RTT", rtt_w, Align::Center),
        pad_str("丢包率", loss_w, Align::Center),
        pad_str("抖动", jit_w, Align::Center),
    );
    println!("{}", sep.bright_cyan());

    // Data rows
    for row in &rows {
        let display_label = truncate_chars(&row.label, label_w);
        let label_padded = pad_str(&display_label, label_w, Align::Left);

        if row.is_error {
            // Error row: merge entire row, all gray
            println!(
                "{} | {}",
                label_padded.bright_black(),
                format!("ERROR / {}", row.msg).bright_black(),
            );
            continue;
        }

        // Parse values for coloring
        let p95_val = entries
            .iter()
            .find(|e| e.0 == row.label)
            .map(|e| e.1)
            .unwrap_or(0.0);
        let loss_val = entries
            .iter()
            .find(|e| e.0 == row.label)
            .map(|e| e.2)
            .unwrap_or(0.0);
        let jitter_val = entries
            .iter()
            .find(|e| e.0 == row.label)
            .map(|e| e.3)
            .unwrap_or(-1.0);

        // RTT color
        let rtt_padded = pad_str(&row.rtt, rtt_w, Align::Center);
        let rtt_colored = if p95_val <= 50.0 {
            rtt_padded.green()
        } else if p95_val <= 100.0 {
            rtt_padded.yellow()
        } else {
            rtt_padded.red()
        };

        // Loss color
        let loss_padded = pad_str(&row.loss, loss_w, Align::Center);
        let loss_colored = if loss_val <= 10.0 {
            loss_padded.green()
        } else if loss_val <= 30.0 {
            loss_padded.yellow()
        } else {
            loss_padded.red()
        };

        // Jitter color
        let jit_padded = pad_str(&row.jitter, jit_w, Align::Center);
        let jitter_colored = if jitter_val < 0.0 {
            jit_padded.bright_black()
        } else if jitter_val <= 50.0 {
            jit_padded.green()
        } else if jitter_val <= 100.0 {
            jit_padded.yellow()
        } else {
            jit_padded.red()
        };

        println!(
            "{} | {} | {} | {}",
            label_padded, rtt_colored, loss_colored, jitter_colored,
        );
    }

    println!("{}", sep.bright_cyan());
}

enum Align {
    Left,
    Center,
}

/// Calculate display width of a string (CJK chars = 2 columns)
fn display_width(s: &str) -> usize {
    s.chars()
        .map(|c| {
            if c.is_ascii() {
                1
            }
            // Variation selectors and ZWJ are zero-width in terminals
            else if matches!(c, '\u{FE00}'..='\u{FE0F}' | '\u{200D}') {
                0
            } else {
                2
            }
        })
        .sum()
}

/// Truncate string to fit within max display width, appending ".." if truncated
fn truncate_to_width(s: &str, max_width: usize) -> String {
    let dw = display_width(s);
    if dw <= max_width {
        return s.to_string();
    }
    let mut width = 0;
    let mut result = String::new();
    for c in s.chars() {
        let cw = if c.is_ascii() { 1 } else { 2 };
        if width + cw + 2 > max_width {
            result.push_str("..");
            return result;
        }
        result.push(c);
        width += cw;
    }
    result
}

/// Pad a string to target display width with specified alignment
fn pad_str(s: &str, width: usize, align: Align) -> String {
    let dw = display_width(s);
    if dw >= width {
        return s.to_string();
    }
    let pad = width - dw;
    match align {
        Align::Left => format!("{}{}", s, " ".repeat(pad)),
        Align::Center => {
            let left = pad / 2;
            let right = pad - left;
            format!("{}{}{}", " ".repeat(left), s, " ".repeat(right))
        }
    }
}

/// Render simple httpload results as a colored table
fn render_simple_httpload(host: &str, labels: &[String], results: &[Value]) {
    // Get load_type from first result
    let load_type = if let Some(first) = results.first() {
        let content = first
            .get("data")
            .and_then(|d| d.get("content"))
            .cloned()
            .unwrap_or_default();
        content
            .get("load_type")
            .and_then(|v| v.as_str())
            .unwrap_or("download")
            .to_string()
    } else {
        "download".to_string()
    };

    println!(
        "{}",
        format!("--- httpload | {} ({}) ---", host, load_type).bright_cyan()
    );

    // Collect entries: (label, p95_mbps, avg_mbps, status, msg)
    let mut entries: Vec<(&str, f64, f64, u64, &str)> = results
        .iter()
        .enumerate()
        .map(|(i, result)| {
            let label = labels.get(i).map(|s| s.as_str()).unwrap_or("unknown");
            let status = result.get("status").and_then(|v| v.as_u64()).unwrap_or(0);
            let msg = result
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown error");

            if status != 200 {
                return (label, 0.0, 0.0, status, msg);
            }

            let content = result
                .get("data")
                .and_then(|d| d.get("content"))
                .cloned()
                .unwrap_or_default();
            let p95 = content
                .get("p95_mbps")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let avg = content
                .get("avg_mbps")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);

            (label, p95, avg, status, msg)
        })
        .collect();

    // Sort by P95 ascending (best = highest speed first)
    entries.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    // Build rows
    struct Row {
        label: String,
        download: String,
        upload: String,
        is_error: bool,
        msg: String,
    }

    let rows: Vec<Row> = entries
        .iter()
        .map(|(label, p95, _avg, status, msg)| {
            if *status != 200 {
                Row {
                    label: label.to_string(),
                    download: String::new(),
                    upload: String::new(),
                    is_error: true,
                    msg: msg.to_string(),
                }
            } else {
                Row {
                    label: label.to_string(),
                    download: format!("{:.2} Mbps", p95),
                    upload: "-".to_string(),
                    is_error: false,
                    msg: String::new(),
                }
            }
        })
        .collect();

    // Column widths
    let label_w = rows
        .iter()
        .map(|r| display_width(&r.label))
        .chain(std::iter::once(display_width("label")))
        .max()
        .unwrap_or(10)
        .max(10);
    let dl_w = rows
        .iter()
        .filter(|r| !r.is_error)
        .map(|r| display_width(&r.download))
        .chain(std::iter::once(display_width("Download")))
        .max()
        .unwrap_or(8)
        .max(8);
    let ul_w = rows
        .iter()
        .filter(|r| !r.is_error)
        .map(|r| display_width(&r.upload))
        .chain(std::iter::once(display_width("Upload")))
        .max()
        .unwrap_or(6)
        .max(6);

    // Separator
    let total_w = label_w + dl_w + ul_w + 9;
    let sep = "─".repeat(total_w);
    println!("{}", sep.bright_cyan());

    // Header
    println!(
        "{} | {} | {}",
        pad_str("label", label_w, Align::Left),
        pad_str("Download", dl_w, Align::Center),
        pad_str("Upload", ul_w, Align::Center),
    );
    println!("{}", sep.bright_cyan());

    // Data rows
    for row in &rows {
        let display_label = truncate_chars(&row.label, label_w);
        let label_padded = pad_str(&display_label, label_w, Align::Left);

        if row.is_error {
            println!(
                "{} | {}",
                label_padded.bright_black(),
                format!("ERROR / {}", row.msg).bright_black(),
            );
            continue;
        }

        // Get P95 value for coloring
        let p95_val = entries
            .iter()
            .find(|e| e.0 == row.label)
            .map(|e| e.1)
            .unwrap_or(0.0);

        // Download color: >=50 green, >=10 yellow, <10 red
        let dl_padded = pad_str(&row.download, dl_w, Align::Center);
        let dl_colored = if p95_val >= 50.0 {
            dl_padded.green()
        } else if p95_val >= 10.0 {
            dl_padded.yellow()
        } else {
            dl_padded.red()
        };

        let ul_padded = pad_str(&row.upload, ul_w, Align::Center);

        println!(
            "{} | {} | {}",
            label_padded,
            dl_colored,
            ul_padded.bright_black(),
        );
    }

    println!("{}", sep.bright_cyan());
}

/// Render simple dns results
fn render_simple_dns(host: &str, labels: &[String], results: &[Value]) {
    // Get qtype from first result
    let qtype = if let Some(first) = results.first() {
        let content = first
            .get("data")
            .and_then(|d| d.get("content"))
            .cloned()
            .unwrap_or_default();
        content
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("A")
            .to_uppercase()
    } else {
        "A".to_string()
    };

    println!(
        "{}",
        format!("--- dns | {} | qtype: {} ---", host, qtype).bright_cyan()
    );

    for (i, result) in results.iter().enumerate() {
        let label = labels.get(i).map(|s| s.as_str()).unwrap_or("unknown");
        let status = result.get("status").and_then(|v| v.as_u64()).unwrap_or(0);

        if status != 200 {
            let msg = result
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown error");
            println!("{} => ERROR / {}", label.bright_black(), msg.bright_black());
            continue;
        }

        let content = result
            .get("data")
            .and_then(|d| d.get("content"))
            .cloned()
            .unwrap_or_default();
        let answer = content
            .get("answer")
            .and_then(|v| v.as_str())
            .unwrap_or("N/A");
        let cname = content.get("cname").and_then(|v| v.as_str()).unwrap_or("");

        // Merge all answer lines into a single line (space-separated)
        let answer_line: String = answer
            .lines()
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" ");

        // Merge CNAME chain into a single line
        let cname_line: String = cname
            .lines()
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" ");

        if answer_line.is_empty() && cname_line.is_empty() {
            println!("{} => (empty)", label);
        } else if !cname_line.is_empty() && !answer_line.is_empty() {
            println!("{} => CNAME: {} | {}", label, cname_line, answer_line);
        } else if !cname_line.is_empty() {
            println!("{} => CNAME: {}", label, cname_line);
        } else {
            println!("{} => {}", label, answer_line);
        }
    }
}

/// Render simple sslinfo results
fn render_simple_sslinfo(labels: &[String], results: &[Value]) {
    println!("{}", "--- sslinfo ---".bright_cyan());

    for (i, result) in results.iter().enumerate() {
        let label = labels.get(i).map(|s| s.as_str()).unwrap_or("unknown");
        let status = result.get("status").and_then(|v| v.as_u64()).unwrap_or(0);

        if status != 200 {
            let msg = result
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown error");
            println!("{} => ERROR / {}", label.bright_black(), msg.bright_black());
            continue;
        }

        let content = result
            .get("data")
            .and_then(|d| d.get("content"))
            .cloned()
            .unwrap_or_default();
        let issuer = content
            .get("issuer")
            .and_then(|v| v.as_str())
            .unwrap_or("N/A");
        let valid_days = content
            .get("valid_days")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);

        // Truncate issuer to 20 chars (use char count, not byte length)
        let issuer_chars: Vec<char> = issuer.chars().collect();
        let issuer_display = if issuer_chars.len() > 20 {
            format!("{}...", issuer_chars.iter().take(20).collect::<String>())
        } else {
            issuer.to_string()
        };

        println!("{} => {}  {} days", label, issuer_display, valid_days);
    }
}

/// Render results as structured JSON array.
///
/// Each element has three sections:
/// - `endpoint`: client-side metadata `{label, host}`
/// - `error`: client-side error `{code, msg}` (empty `{}` if no error)
/// - `response`: server's raw JSON response (null if request failed)
///
/// Error codes:
/// - 0: no error (response received from server)
/// - 100: request timeout
/// - 101: DNS resolution / connection refused
/// - 102: other network error
/// - 103: response parse error (server returned non-JSON)
pub fn render_json_results(
    labels: &[String],
    endpoints: &[String],
    results: &[Value],
) -> anyhow::Result<()> {
    let mut enriched: Vec<Value> = Vec::with_capacity(results.len());

    for (i, result) in results.iter().enumerate() {
        let endpoint = endpoints.get(i).map(|s| s.as_str()).unwrap_or("unknown");
        let label = labels.get(i).map(|s| s.as_str()).unwrap_or(endpoint);

        let status = result.get("status").and_then(|v| v.as_u64()).unwrap_or(0);
        let message = result.get("message").and_then(|v| v.as_str()).unwrap_or("");

        // Determine client-side error from status code and message content
        let (error, response): (Value, Value) = if status == 0 {
            // Client-side failure (network error, timeout, parse error)
            let msg_lower = message.to_lowercase();
            let code = if msg_lower.contains("timeout") || msg_lower.contains("timed out") {
                100
            } else if msg_lower.contains("dns")
                || msg_lower.contains("connect")
                || msg_lower.contains("connection refused")
                || msg_lower.contains("resolution")
            {
                101
            } else if msg_lower.contains("json") || msg_lower.contains("parse") {
                103
            } else {
                102
            };
            (
                serde_json::json!({"code": code, "msg": message}),
                serde_json::Value::Null,
            )
        } else {
            // Success or server-side error — response is valid JSON from server
            (serde_json::json!({}), result.clone())
        };

        let entry = serde_json::json!({
            "endpoint": {
                "label": label,
                "host": endpoint,
            },
            "error": error,
            "response": response,
        });
        enriched.push(entry);
    }

    let json_array = serde_json::Value::Array(enriched);
    let pretty = serde_json::to_string_pretty(&json_array)?;
    println!("{}", pretty);
    Ok(())
}

/// Format unlock cell: icon only for errors, icon + region for ok
fn format_unlock_cell(item: &Value) -> String {
    let status = item
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");
    let region = item.get("region").and_then(|v| v.as_str()).unwrap_or("");

    let icon = match status {
        "ok" => "✅",
        "no" => "❌",
        "banned" => "🚫",
        "restricted" => "⚠️",
        "error" | "network_error" | "failed" => "❗️",
        _ => "❓",
    };

    // Always format as "icon XX" (5 display columns) for alignment
    // icon=2 cols + space=1 + region=2 cols = 5 cols total
    if status == "ok" && !region.is_empty() {
        let r = region.to_uppercase();
        // Truncate region to 2 chars (char-safe to avoid UTF-8 panic)
        let r2: String = r.chars().take(2).collect();
        format!("{} {}", icon, r2)
    } else {
        format!("{}   ", icon) // icon(2) + 3 spaces = 5 cols
    }
}

/// Render unlock results as TUI view (horizontal comparison table)
pub fn render_unlock_results(labels: &[String], results: &[Value]) -> anyhow::Result<()> {
    println!("{}", "=".repeat(80).bright_cyan());
    println!("{}", "  Action: unlock   Type: media unlock".bright_cyan());
    println!("{}", "=".repeat(80).bright_cyan());

    render_unlock_table(labels, results)?;

    println!("{}", "=".repeat(80));
    Ok(())
}

/// Render simple unlock results view (horizontal comparison table)
pub fn render_simple_unlock_results(labels: &[String], results: &[Value]) -> anyhow::Result<()> {
    println!("{}", "--- unlock ---".bright_cyan());
    render_unlock_table(labels, results)?;
    Ok(())
}

/// Shared table renderer for unlock results (vertical layout: endpoints as columns, platforms as rows)
fn render_unlock_table(labels: &[String], results: &[Value]) -> anyhow::Result<()> {
    // Max display width for label columns (7 CJK chars = 14 columns)
    const MAX_LABEL_W: usize = 14;

    // Collect platform names from the first successful result
    let mut platform_names: Vec<String> = Vec::new();
    for result in results {
        if let Some(items) = result
            .get("data")
            .and_then(|d| d.get("content"))
            .and_then(|c| c.get("items"))
            .and_then(|v| v.as_array())
        {
            platform_names = items
                .iter()
                .filter_map(|item| {
                    item.get("name")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                })
                .collect();
            break;
        }
    }

    if platform_names.is_empty() {
        // No successful results, print error messages
        for (i, result) in results.iter().enumerate() {
            let label = labels.get(i).map(|s| s.as_str()).unwrap_or("unknown");
            let status = result.get("status").and_then(|v| v.as_u64()).unwrap_or(0);
            if status != 200 {
                println!("{} => ❗️", label.bright_black());
            }
        }
        return Ok(());
    }

    // Column widths: content-driven, capped at MAX_LABEL_W
    // Use max of content width and header width, then clamp
    let label_width = {
        let content_max = platform_names
            .iter()
            .map(|n| display_width(n))
            .max()
            .unwrap_or(10);
        let header_w = display_width("platform");
        content_max.max(header_w).clamp(8, MAX_LABEL_W)
    };

    let endpoint_w = {
        let content_max = labels.iter().map(|l| display_width(l)).max().unwrap_or(10);
        let header_w = display_width("label");
        content_max.max(header_w).clamp(8, MAX_LABEL_W)
    };

    // Build per-endpoint platform maps
    let mut endpoint_maps: Vec<std::collections::HashMap<String, Value>> = Vec::new();
    let mut endpoint_errors: Vec<bool> = Vec::new();

    for result in results {
        let status = result.get("status").and_then(|v| v.as_u64()).unwrap_or(0);
        if status != 200 {
            endpoint_errors.push(true);
            endpoint_maps.push(std::collections::HashMap::new());
            continue;
        }

        endpoint_errors.push(false);
        let content = result
            .get("data")
            .and_then(|d| d.get("content"))
            .cloned()
            .unwrap_or_default();
        let items = content
            .get("items")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        let mut map = std::collections::HashMap::new();
        for item in items {
            if let Some(name) = item.get("name").and_then(|v| v.as_str()) {
                map.insert(name.to_string(), item.clone());
            }
        }
        endpoint_maps.push(map);
    }

    // Calculate total width
    let total_w = label_width + 3 + (endpoint_w + 3) * labels.len();
    let sep = "─".repeat(total_w);

    println!("{}", sep.bright_black());

    // Header row: platform | label1 | label2 | ...
    print!("{}", pad_str("platform", label_width, Align::Left));
    for label in labels {
        let display = truncate_to_width(label, endpoint_w);
        print!(" | {}", pad_str(&display, endpoint_w, Align::Center));
    }
    println!();
    println!("{}", sep.bright_black());

    // Data rows: one per platform
    for name in &platform_names {
        let display_name = truncate_to_width(name, label_width);
        print!("{}", pad_str(&display_name, label_width, Align::Left));

        for (ep_idx, ep_map) in endpoint_maps.iter().enumerate() {
            if endpoint_errors.get(ep_idx).copied().unwrap_or(false) {
                // Endpoint error: just icon
                print!(" | {}", pad_str("❗️", endpoint_w, Align::Center));
            } else if let Some(item) = ep_map.get(name.as_str()) {
                let cell = format_unlock_cell(item);
                print!(" | {}", pad_str(&cell, endpoint_w, Align::Center));
            } else {
                print!(" | {}", pad_str("❓", endpoint_w, Align::Center));
            }
        }
        println!();
    }

    // Legend
    println!();
    println!("图例： ✅ 可用  ❌ 不可用  🚫 封禁  ⚠️ 受限  ❗️ 错误  ❓ 未知");

    Ok(())
}

/// Render simple shell results view
pub fn render_simple_shell_results(labels: &[String], results: &[Value]) -> anyhow::Result<()> {
    println!("{}", "--- shell ---".bright_cyan());

    for (i, result) in results.iter().enumerate() {
        let label = labels.get(i).map(|s| s.as_str()).unwrap_or("unknown");
        let status = result.get("status").and_then(|v| v.as_u64()).unwrap_or(0);
        let message = result.get("message").and_then(|v| v.as_str()).unwrap_or("");

        if status != 200 {
            println!(
                "{} {} => ❗️ {}",
                "^".bright_yellow(),
                label.bright_red(),
                message
            );
            continue;
        }

        // Get items (execution results)
        let content = result.get("data").and_then(|d| d.get("content"));
        let items = content
            .and_then(|c| c.get("items"))
            .and_then(|v| v.as_array());

        if let Some(items) = items {
            if items.is_empty() {
                // Single server result (no items, content itself is the result)
                let stdout = content
                    .and_then(|c| c.get("stdout"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let stderr = content
                    .and_then(|c| c.get("stderr"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let exit_code = content
                    .and_then(|c| c.get("exit_code"))
                    .and_then(|v| v.as_i64())
                    .unwrap_or(-1);
                let duration_ms = content
                    .and_then(|c| c.get("duration_ms"))
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);

                render_shell_item(label, stdout, stderr, exit_code, duration_ms);
            } else {
                // Multiple server results
                for item in items {
                    let stdout = item.get("stdout").and_then(|v| v.as_str()).unwrap_or("");
                    let stderr = item.get("stderr").and_then(|v| v.as_str()).unwrap_or("");
                    let exit_code = item.get("exit_code").and_then(|v| v.as_i64()).unwrap_or(-1);
                    let duration_ms = item
                        .get("duration_ms")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);

                    render_shell_item(label, stdout, stderr, exit_code, duration_ms);
                }
            }
        } else {
            println!("{} => (no output)", label.bright_black());
        }
    }

    Ok(())
}

/// Render a single shell item (shared by single and multi-server results)
fn render_shell_item(label: &str, stdout: &str, stderr: &str, exit_code: i64, duration_ms: u64) {
    // Add yellow ^ before label for alignment
    if exit_code == 0 {
        println!(
            "{} {} {}",
            "^".bright_yellow(),
            label.bright_green(),
            format!("[{}ms]", duration_ms).bright_black()
        );
    } else {
        println!(
            "{} {} ❌ {}",
            "^".bright_yellow(),
            label.bright_red(),
            format!("[{}ms]", duration_ms).bright_black()
        );
    }

    // Display stdout with indentation and blank lines
    if !stdout.is_empty() {
        println!();
        print!("  {}", stdout.replace('\n', "\n  "));
        if !stdout.ends_with('\n') {
            println!();
        }
        println!();
    }

    // Display stderr with indentation
    if !stderr.is_empty() {
        eprintln!("  {}", stderr.bright_red().replace('\n', "\n  "));
    }

    // Display non-zero exit code
    if exit_code != 0 {
        println!("  exit code: {}", exit_code.to_string().bright_red());
    }
}

/// Render TUI shell results view (detailed)
pub fn render_shell_results(labels: &[String], results: &[Value]) -> anyhow::Result<()> {
    // For now, delegate to simple view
    render_simple_shell_results(labels, results)
}
