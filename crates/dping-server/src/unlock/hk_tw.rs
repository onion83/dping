use super::helpers::item;
use super::UnlockStatus;
use dping::proto::UnlockItem;

/// MyTVSuper (HK) — check API accessibility
pub async fn check_mytv_super(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.mytvsuper.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("MyTVSuper", UnlockStatus::Ok, "hk", ""))
    } else {
        Ok(item(
            "MyTVSuper",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// ViuTV (HK) — check accessibility
pub async fn check_viutv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://viu.tv/").send().await?;
    if resp.status().is_success() {
        Ok(item("ViuTV", UnlockStatus::Ok, "hk", ""))
    } else {
        Ok(item(
            "ViuTV",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Hoy TV (HK) — check accessibility
pub async fn check_hoy_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.hoy.tv/").send().await?;
    if resp.status().is_success() {
        Ok(item("Hoy TV", UnlockStatus::Ok, "hk", ""))
    } else {
        Ok(item(
            "Hoy TV",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// TVBAnywhere (HK) — check accessibility
pub async fn check_tvb_anywhere(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.tvbanywhere.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("TVBAnywhere", UnlockStatus::Ok, "hk", ""))
    } else {
        Ok(item(
            "TVBAnywhere",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// EncoreTVB (HK/NA) — check accessibility
pub async fn check_encore_tvb(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.encoretvb.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("EncoreTVB", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "EncoreTVB",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// KKTV (TW) — check accessibility
pub async fn check_kktv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.kktv.me/").send().await?;
    if resp.status().is_success() {
        Ok(item("KKTV", UnlockStatus::Ok, "tw", ""))
    } else {
        Ok(item(
            "KKTV",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// LiTV (TW) — check accessibility
pub async fn check_litv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.litv.tv/").send().await?;
    if resp.status().is_success() {
        Ok(item("LiTV", UnlockStatus::Ok, "tw", ""))
    } else {
        Ok(item(
            "LiTV",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// MyVideo (TW) — check accessibility
pub async fn check_myvideo(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.myvideo.net.tw/").send().await?;
    if resp.status().is_success() {
        Ok(item("MyVideo", UnlockStatus::Ok, "tw", ""))
    } else {
        Ok(item(
            "MyVideo",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// HamiVideo (TW) — check accessibility
pub async fn check_hami_video(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://hamivideo.hinet.net/").send().await?;
    if resp.status().is_success() {
        Ok(item("HamiVideo", UnlockStatus::Ok, "tw", ""))
    } else {
        Ok(item(
            "HamiVideo",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// FridayVideo (TW) — check accessibility
pub async fn check_friday_video(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://video.friday.tw/").send().await?;
    if resp.status().is_success() {
        Ok(item("FridayVideo", UnlockStatus::Ok, "tw", ""))
    } else {
        Ok(item(
            "FridayVideo",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Catchplay (TW/SEA) — check accessibility
pub async fn check_catchplay(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.catchplay.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Catchplay", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "Catchplay",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// LineTV (TW/SEA) — check accessibility
pub async fn check_line_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.linetv.tw/").send().await?;
    if resp.status().is_success() {
        Ok(item("LineTV", UnlockStatus::Ok, "tw", ""))
    } else {
        Ok(item(
            "LineTV",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Bahamut Anime (TW) — check accessibility via API
pub async fn check_bahamut_anime(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://ani.gamer.com.tw/").send().await?;
    if resp.status().is_success() {
        Ok(item("Bahamut Anime", UnlockStatus::Ok, "tw", ""))
    } else {
        Ok(item(
            "Bahamut Anime",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// BiliBili (TW/SEA) — check accessibility
pub async fn check_bilibili(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.bilibili.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("BiliBili", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "BiliBili",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// iQiYi (TW/SEA) — check accessibility
pub async fn check_iqiyi(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.iq.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("iQiYi", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "iQiYi",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// WeTV (SEA) — check accessibility
pub async fn check_wetv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://wetv.vip/").send().await?;
    if resp.status().is_success() {
        Ok(item("WeTV", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "WeTV",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Viu (SEA) — check accessibility
pub async fn check_viu(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://viu.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Viu", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "Viu",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}
