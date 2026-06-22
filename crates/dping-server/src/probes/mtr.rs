use super::ProbeParams;
use dping::proto::ProbeContent;
use std::process::Command;

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeContent> {
    let domain = params.domain.as_deref().unwrap_or(&params.host);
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

    let output = cmd.output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("mtr command failed: {}", stderr);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let report: serde_json::Value = serde_json::from_str(&stdout)?;

    Ok(ProbeContent::Mtr(dping::proto::MtrContent { report }))
}
