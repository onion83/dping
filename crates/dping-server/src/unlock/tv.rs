use super::helpers::item;
use super::UnlockStatus;
use dping::proto::UnlockItem;

/// Sling TV (US) — check accessibility
pub async fn check_sling_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.sling.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Sling TV", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item(
            "Sling TV",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Fubo TV (US) — check accessibility
pub async fn check_fubo_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.fubo.tv/").send().await?;
    if resp.status().is_success() {
        Ok(item("Fubo TV", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item(
            "Fubo TV",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Philo (US) — check accessibility
pub async fn check_philo(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://philo.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Philo", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item(
            "Philo",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// DirecTV Stream (US) — check accessibility
pub async fn check_directv_stream(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.directv.com/stream/").send().await?;
    if resp.status().is_success() {
        Ok(item("DirecTV Stream", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item(
            "DirecTV Stream",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// YouTube TV (US) — check accessibility
pub async fn check_youtube_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://tv.youtube.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("YouTube TV", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item(
            "YouTube TV",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}
