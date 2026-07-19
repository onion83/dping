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
