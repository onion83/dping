use super::helpers::item;
use super::UnlockStatus;
use dping::proto::UnlockItem;

/// MeWatch (SG) — check accessibility
pub async fn check_mewatch(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.mewatch.sg/").send().await?;
    if resp.status().is_success() {
        Ok(item("MeWatch", UnlockStatus::Ok, "sg", ""))
    } else {
        Ok(item(
            "MeWatch",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// TrueID (TH) — check accessibility
pub async fn check_trueid(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.trueid.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("TrueID", UnlockStatus::Ok, "th", ""))
    } else {
        Ok(item(
            "TrueID",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// AIS Play (TH) — check accessibility
pub async fn check_ais_play(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://aisplay.ais.co.th/").send().await?;
    if resp.status().is_success() {
        Ok(item("AIS Play", UnlockStatus::Ok, "th", ""))
    } else {
        Ok(item(
            "AIS Play",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Hotstar (IN/SEA) — check accessibility
pub async fn check_hotstar(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.hotstar.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Hotstar", UnlockStatus::Ok, "in", ""))
    } else {
        Ok(item(
            "Hotstar",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// MX Player (IN) — check accessibility
pub async fn check_mx_player(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.mxplayer.in/").send().await?;
    if resp.status().is_success() {
        Ok(item("MX Player", UnlockStatus::Ok, "in", ""))
    } else {
        Ok(item(
            "MX Player",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// SonyLiv (IN) — check accessibility
pub async fn check_sonyliv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.sonyliv.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("SonyLiv", UnlockStatus::Ok, "in", ""))
    } else {
        Ok(item(
            "SonyLiv",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// JioCinema (IN) — check accessibility
pub async fn check_jiocinema(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.jiocinema.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("JioCinema", UnlockStatus::Ok, "in", ""))
    } else {
        Ok(item(
            "JioCinema",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Zee5 (IN) — check accessibility
pub async fn check_zee5(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.zee5.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Zee5", UnlockStatus::Ok, "in", ""))
    } else {
        Ok(item(
            "Zee5",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// DSTV (Africa) — check accessibility
pub async fn check_dstv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.dstv.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("DSTV", UnlockStatus::Ok, "za", ""))
    } else {
        Ok(item(
            "DSTV",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}
