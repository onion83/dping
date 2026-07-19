use super::helpers::item;
use super::UnlockStatus;
use dping::proto::UnlockItem;

/// BBC iPlayer (UK) — check via mediaselector API (matches Go implementation)
pub async fn check_bbc_iplayer(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://open.live.bbc.co.uk/mediaselector/6/select/version/2.0/mediaset/pc/vpid/bbc_one_london/format/json/jsfunc/JS_callbacks0")
        .send().await?;

    let status = resp.status();
    let body = resp.text().await?;

    if status == reqwest::StatusCode::OK {
        if body.contains("geolocation") {
            return Ok(item("BBC iPlayer", UnlockStatus::No, "", "Geo-blocked"));
        }
        return Ok(item("BBC iPlayer", UnlockStatus::Ok, "", ""));
    }

    if status == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("BBC iPlayer", UnlockStatus::No, "", ""));
    }

    Ok(item(
        "BBC iPlayer",
        UnlockStatus::Unexpected,
        "",
        &format!("HTTP {}", status),
    ))
}

/// ITVX (UK) — check accessibility
pub async fn check_itvx(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.itv.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("ITVX", UnlockStatus::Ok, "gb", ""))
    } else {
        Ok(item(
            "ITVX",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Channel 4 (UK) — check accessibility
pub async fn check_channel4(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.channel4.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Channel 4", UnlockStatus::Ok, "gb", ""))
    } else {
        Ok(item(
            "Channel 4",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Sky Go (EU) — check accessibility
pub async fn check_sky_go(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.sky.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Sky Go", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "Sky Go",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Sky Showtime (EU) — check accessibility
pub async fn check_sky_showtime(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.skyshowtime.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Sky Showtime", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "Sky Showtime",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Canal+ (FR) — check accessibility
pub async fn check_canal_plus(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.canalplus.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Canal+", UnlockStatus::Ok, "fr", ""))
    } else {
        Ok(item(
            "Canal+",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Molotov (FR) — check accessibility
pub async fn check_molotov(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.molotov.tv/").send().await?;
    if resp.status().is_success() {
        Ok(item("Molotov", UnlockStatus::Ok, "fr", ""))
    } else {
        Ok(item(
            "Molotov",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// France TV (FR) — check accessibility
pub async fn check_france_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.france.tv/").send().await?;
    if resp.status().is_success() {
        Ok(item("France TV", UnlockStatus::Ok, "fr", ""))
    } else {
        Ok(item(
            "France TV",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Rai Play (IT) — check accessibility
pub async fn check_rai_play(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.raiplay.it/").send().await?;
    if resp.status().is_success() {
        Ok(item("Rai Play", UnlockStatus::Ok, "it", ""))
    } else {
        Ok(item(
            "Rai Play",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// ZDF (DE) — check accessibility
pub async fn check_zdf(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.zdf.de/").send().await?;
    if resp.status().is_success() {
        Ok(item("ZDF", UnlockStatus::Ok, "de", ""))
    } else {
        Ok(item(
            "ZDF",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Joyn (DE) — check accessibility
pub async fn check_joyn(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.joyn.de/").send().await?;
    if resp.status().is_success() {
        Ok(item("Joyn", UnlockStatus::Ok, "de", ""))
    } else {
        Ok(item(
            "Joyn",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Viaplay (EU) — check accessibility
pub async fn check_viaplay(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://viaplay.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Viaplay", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "Viaplay",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Setanta Sports (EU) — check accessibility
pub async fn check_setanta_sports(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://setantasports.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Setanta Sports", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "Setanta Sports",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}
