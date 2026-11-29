use super::helpers::item;
use super::UnlockStatus;
use dping::proto::UnlockItem;

/// V2EX — check accessibility
pub async fn check_v2ex(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.v2ex.com/").send().await?;
    let status = resp.status();
    if status.is_success() {
        Ok(item("V2EX", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "V2EX",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", status),
        ))
    }
}

/// X (formerly Twitter) — check accessibility via API endpoint
pub async fn check_x(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://api.x.com/2/guest/activate")
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
        )
        .send()
        .await?;
    let status = resp.status().as_u16();
    match status {
        200 => {
            // Try to extract region from response headers
            let region = resp
                .headers()
                .get("x-geo-country-code")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_lowercase();
            Ok(item("X", UnlockStatus::Ok, &region, ""))
        }
        403 => Ok(item("X", UnlockStatus::Banned, "", "")),
        451 => Ok(item(
            "X",
            UnlockStatus::No,
            "",
            "Unavailable For Legal Reasons",
        )),
        _ => Ok(item(
            "X",
            UnlockStatus::Unexpected,
            "",
            &format!("HTTP {}", status),
        )),
    }
}
