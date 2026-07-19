use super::helpers::item;
use super::UnlockStatus;
use dping::proto::UnlockItem;

/// ESPN+ (US) — check accessibility
pub async fn check_espn_plus(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://plus.espn.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("ESPN+", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item(
            "ESPN+",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// NFL+ (US) — check accessibility
pub async fn check_nfl_plus(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.nfl.com/plus/").send().await?;
    if resp.status().is_success() {
        Ok(item("NFL+", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item(
            "NFL+",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// NBA TV — check accessibility
pub async fn check_nba_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.nba.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("NBA TV", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item(
            "NBA TV",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Optus Sports (AU) — check accessibility
pub async fn check_optus_sports(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://optus.com.au/sport").send().await?;
    if resp.status().is_success() {
        Ok(item("Optus Sports", UnlockStatus::Ok, "au", ""))
    } else {
        Ok(item(
            "Optus Sports",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Kayo Sports (AU) — check accessibility
pub async fn check_kayo_sports(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://kayosports.com.au/").send().await?;
    if resp.status().is_success() {
        Ok(item("Kayo Sports", UnlockStatus::Ok, "au", ""))
    } else {
        Ok(item(
            "Kayo Sports",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}
