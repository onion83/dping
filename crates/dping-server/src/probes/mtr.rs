use super::{ProbeParams, ProbeResult};
use dping::proto::ProbeContent;
use std::process::Command;
use std::time::Duration;

/// Overall timeout for mtr subprocess (10 seconds)
const MTR_SUBPROCESS_TIMEOUT_MS: u64 = 10000;

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeResult> {
    let domain = &params.target;
    let inet_arg = match params.inet.as_deref() {
        Some("ipv4") | Some("v4") => "-4",
        Some("ipv6") | Some("v6") => "-6",
        _ => "",
    };

    let mut cmd = Command::new("mtr");
    cmd.arg("-j"); // JSON output
    if !inet_arg.is_empty() {
        cmd.arg(inet_arg);
    }
    cmd.arg(domain);

    // Wrap the entire subprocess in a hard timeout
    let domain_owned = domain.clone();
    let output = tokio::time::timeout(
        Duration::from_millis(MTR_SUBPROCESS_TIMEOUT_MS),
        tokio::task::spawn_blocking(move || cmd.output()),
    )
    .await
    .map_err(|_| {
        anyhow::anyhow!(
            "mtr subprocess timed out after {}ms for {}",
            MTR_SUBPROCESS_TIMEOUT_MS,
            domain_owned
        )
    })?
    .map_err(|e| anyhow::anyhow!("mtr task join error: {}", e))?;

    let output = output?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("mtr command failed: {}", stderr);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let report: serde_json::Value = serde_json::from_str(&stdout)?;

    Ok(ProbeResult {
        content: Some(ProbeContent::Mtr(dping::proto::MtrContent { report })),
        dns_server: "system".to_string(), // MTR doesn't use custom DNS
        resolve_ip: String::new(),        // MTR resolves internally
        target_ip: domain.clone(),
        ping_mode: None,
        tcping_mode: None,
    })
}
