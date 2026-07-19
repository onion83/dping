use super::helpers::item;
use super::UnlockStatus;
use dping::proto::UnlockItem;
use serde_json;

/// Netflix CDN — check via Fast.com API
pub async fn check_netflix_cdn(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://api.fast.com/netflix/speedtest/v2?https=true&token=YXNkZmFzZGxmbnNkYWZoYXNkZmhrYWxm&urlCount=5")
        .send().await?;
    let status = resp.status();
    if status == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("Netflix CDN", UnlockStatus::Banned, "", ""));
    }
    let body = resp.text().await?;
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
        if let Some(targets) = val.get("targets").and_then(|t| t.as_array()) {
            if let Some(first) = targets.first() {
                let country = first
                    .get("location")
                    .and_then(|l| l.get("country"))
                    .and_then(|c| c.as_str())
                    .unwrap_or("");
                if !country.is_empty() {
                    return Ok(item(
                        "Netflix CDN",
                        UnlockStatus::Ok,
                        &country.to_lowercase(),
                        "",
                    ));
                }
            }
        }
    }
    Ok(item("Netflix CDN", UnlockStatus::No, "", ""))
}

/// YouTube CDN — check via redirector
pub async fn check_youtube_cdn(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://redirector.googlevideo.com/report_mapping")
        .send()
        .await?;
    let status = resp.status();
    if status.is_success() {
        let body = resp.text().await?;
        // Extract region info from CDN mapping
        if let Some(line) = body.lines().next() {
            if let Some(idx) = line.find("=> ") {
                let info = &line[idx + 3..];
                return Ok(item("YouTube CDN", UnlockStatus::Ok, "", info.trim()));
            }
        }
        return Ok(item("YouTube CDN", UnlockStatus::Ok, "", ""));
    }
    Ok(item(
        "YouTube CDN",
        UnlockStatus::No,
        "",
        &format!("HTTP {}", status),
    ))
}

/// YouTube Premium — check via premium page
pub async fn check_youtube_premium(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://www.youtube.com/premium")
        .header("Cookie", "PREF=hl=en")
        .send()
        .await?;
    let body = resp.text().await?;
    if body.contains("www.google.cn") {
        return Ok(item("YouTube Premium", UnlockStatus::No, "cn", ""));
    }
    if body.contains("Premium is not available in your country") {
        return Ok(item("YouTube Premium", UnlockStatus::No, "", ""));
    }
    // Try to extract countryCode
    if let Some(start) = body.find(r#""countryCode":""#) {
        let rest = &body[start + 15..];
        if rest.len() >= 4 && &rest[2..4] == "\"" {
            let code = &rest[..2];
            if code.chars().all(|c| c.is_ascii_alphabetic()) {
                return Ok(item(
                    "YouTube Premium",
                    UnlockStatus::Ok,
                    &code.to_lowercase(),
                    "",
                ));
            }
        }
    }
    if body.contains("premiumPurchaseButton")
        || body.contains("manageSubscriptionButton")
        || body.contains("/month")
    {
        return Ok(item("YouTube Premium", UnlockStatus::Ok, "us", ""));
    }
    Ok(item("YouTube Premium", UnlockStatus::No, "", ""))
}

/// Sky Go NZ — check via stream access
pub async fn check_sky_go_nz(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://linear-s.stream.skyone.co.nz/sky-sport-1.mpd")
        .send()
        .await?;
    let status = resp.status();
    if status.is_success() {
        return Ok(item("Sky Go NZ", UnlockStatus::Ok, "nz", ""));
    }
    if status == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("Sky Go NZ", UnlockStatus::No, "", ""));
    }
    Ok(item(
        "Sky Go NZ",
        UnlockStatus::Unexpected,
        "",
        &format!("HTTP {}", status),
    ))
}

/// Princess Connect Re:Dive Japan — check via game API
pub async fn check_princess_connect_jp(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://api-priconne-redive.cygames.jp/")
        .header("User-Agent", "Dalvik/2.1.0 (Linux; U; Android 12; Pixel 5)")
        .send()
        .await?;
    let status = resp.status();
    if status == reqwest::StatusCode::NOT_FOUND {
        return Ok(item(
            "Princess Connect Re:Dive Japan",
            UnlockStatus::Ok,
            "jp",
            "",
        ));
    }
    if status == reqwest::StatusCode::FORBIDDEN {
        return Ok(item(
            "Princess Connect Re:Dive Japan",
            UnlockStatus::No,
            "",
            "",
        ));
    }
    Ok(item(
        "Princess Connect Re:Dive Japan",
        UnlockStatus::Unexpected,
        "",
        &format!("HTTP {}", status),
    ))
}
