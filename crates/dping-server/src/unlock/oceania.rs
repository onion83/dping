use super::helpers::item;
use super::UnlockStatus;
use dping::proto::UnlockItem;

/// Stan (AU) — check accessibility
pub async fn check_stan(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.stan.com.au/").send().await?;
    if resp.status().is_success() {
        Ok(item("Stan", UnlockStatus::Ok, "au", ""))
    } else {
        Ok(item(
            "Stan",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// 10 Play (AU) — check accessibility
pub async fn check_10_play(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://10play.com.au/").send().await?;
    if resp.status().is_success() {
        Ok(item("10 Play", UnlockStatus::Ok, "au", ""))
    } else {
        Ok(item(
            "10 Play",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// 7Plus (AU) — check accessibility
pub async fn check_7plus(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://7plus.com.au/").send().await?;
    if resp.status().is_success() {
        Ok(item("7Plus", UnlockStatus::Ok, "au", ""))
    } else {
        Ok(item(
            "7Plus",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// 9Now (AU) — check accessibility
pub async fn check_9now(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.9now.com.au/").send().await?;
    if resp.status().is_success() {
        Ok(item("9Now", UnlockStatus::Ok, "au", ""))
    } else {
        Ok(item(
            "9Now",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// ABC iView (AU) — check accessibility
pub async fn check_abc_iview(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://iview.abc.net.au/").send().await?;
    if resp.status().is_success() {
        Ok(item("ABC iView", UnlockStatus::Ok, "au", ""))
    } else {
        Ok(item(
            "ABC iView",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Neon (NZ) — check accessibility
pub async fn check_neon(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.neontv.co.nz/").send().await?;
    if resp.status().is_success() {
        Ok(item("Neon", UnlockStatus::Ok, "nz", ""))
    } else {
        Ok(item(
            "Neon",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// ThreeNow (NZ) — check accessibility
pub async fn check_three_now(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.threenow.co.nz/").send().await?;
    if resp.status().is_success() {
        Ok(item("ThreeNow", UnlockStatus::Ok, "nz", ""))
    } else {
        Ok(item(
            "ThreeNow",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// DocPlay (AU) — check accessibility
pub async fn check_docplay(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.docplay.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("DocPlay", UnlockStatus::Ok, "au", ""))
    } else {
        Ok(item(
            "DocPlay",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}
