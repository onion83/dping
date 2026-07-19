use super::helpers::item;
use super::UnlockStatus;
use dping::proto::UnlockItem;

/// Wavve (KR) — check accessibility
pub async fn check_wavve(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.wavve.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Wavve", UnlockStatus::Ok, "kr", ""))
    } else {
        Ok(item(
            "Wavve",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Tving (KR) — check accessibility
pub async fn check_tving(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.tving.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Tving", UnlockStatus::Ok, "kr", ""))
    } else {
        Ok(item(
            "Tving",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Coupang Play (KR) — check accessibility
pub async fn check_coupang_play(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.coupangplay.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Coupang Play", UnlockStatus::Ok, "kr", ""))
    } else {
        Ok(item(
            "Coupang Play",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Watcha (KR) — check accessibility
pub async fn check_watcha(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://watcha.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Watcha", UnlockStatus::Ok, "kr", ""))
    } else {
        Ok(item(
            "Watcha",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Naver TV (KR) — check accessibility
pub async fn check_naver_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://tv.naver.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Naver TV", UnlockStatus::Ok, "kr", ""))
    } else {
        Ok(item(
            "Naver TV",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// SOOP (KR) — check accessibility
pub async fn check_soop(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.sooplive.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("SOOP", UnlockStatus::Ok, "kr", ""))
    } else {
        Ok(item(
            "SOOP",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Spotv Now (KR) — check accessibility
pub async fn check_spotv_now(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.spotvnow.co.kr/").send().await?;
    if resp.status().is_success() {
        Ok(item("Spotv Now", UnlockStatus::Ok, "kr", ""))
    } else {
        Ok(item(
            "Spotv Now",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// KOCOWA+ (NA/KR) — check accessibility
pub async fn check_kocowa_plus(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.kocowa.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("KOCOWA+", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "KOCOWA+",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}
