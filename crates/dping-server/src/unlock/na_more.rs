use super::helpers::item;
use super::UnlockStatus;
use dping::proto::UnlockItem;

// ── Simple HTTP checks ──

/// Acorn TV — check accessibility
pub async fn check_acorn_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://acorn.tv/").send().await?;
    let status = resp.status();
    if status == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("Acorn TV", UnlockStatus::Banned, "", ""));
    }
    let body = resp.text().await?;
    if body.contains("Not yet available in your country") {
        return Ok(item("Acorn TV", UnlockStatus::No, "", ""));
    }
    Ok(item("Acorn TV", UnlockStatus::Ok, "", ""))
}

/// BritBox — check accessibility
pub async fn check_britbox(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.britbox.com/").send().await?;
    let body = resp.text().await?;
    if body.contains("locationnotsupported") {
        return Ok(item("BritBox", UnlockStatus::No, "", ""));
    }
    Ok(item("BritBox", UnlockStatus::Ok, "", ""))
}

/// CBC Gem (CA) — check accessibility
pub async fn check_cbc_gem(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://www.cbc.ca/g/stats/js/cbc-stats-top.js")
        .send()
        .await?;
    let body = resp.text().await?;
    if body.contains("\"country\":\"CA\"") {
        return Ok(item("CBC Gem", UnlockStatus::Ok, "ca", ""));
    }
    Ok(item("CBC Gem", UnlockStatus::No, "", ""))
}

/// Channel 9 (AU) — check accessibility
pub async fn check_channel9(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://login.nine.com.au").send().await?;
    let status = resp.status();
    if status == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("Channel 9", UnlockStatus::No, "", ""));
    }
    if status == reqwest::StatusCode::FOUND {
        return Ok(item("Channel 9", UnlockStatus::Ok, "au", ""));
    }
    Ok(item(
        "Channel 9",
        UnlockStatus::No,
        "",
        &format!("HTTP {}", status),
    ))
}

/// CW TV (US) — check accessibility
pub async fn check_cw_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.cwtv.com/").send().await?;
    let body = resp.text().await?;
    if body.contains("302 Found") {
        return Ok(item("CW TV", UnlockStatus::No, "", ""));
    }
    Ok(item("CW TV", UnlockStatus::Ok, "us", ""))
}

/// FXNOW (US) — check accessibility
pub async fn check_fxnow(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://fxnow.fxnetworks.com").send().await?;
    let body = resp.text().await?;
    if body.contains("is not accessible") {
        return Ok(item("FXNOW", UnlockStatus::No, "", ""));
    }
    Ok(item("FXNOW", UnlockStatus::Ok, "us", ""))
}

/// Shudder — check accessibility
pub async fn check_shudder(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.shudder.com/").send().await?;
    let body = resp.text().await?;
    if body.contains("not available") {
        return Ok(item("Shudder", UnlockStatus::No, "", ""));
    }
    Ok(item("Shudder", UnlockStatus::Ok, "", ""))
}

/// FOX (US) — check accessibility
pub async fn check_fox(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.fox.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("FOX", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item(
            "FOX",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// TLC GO (US) — check via API
pub async fn check_tlc_go(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://atlas.ngtv.io/v2/locate")
        .header("x-voltmx-app-id", "2a062636b4a54876a156b7420b3b720")
        .send()
        .await?;
    let body = resp.text().await?;
    if body.contains("\"country\": \"US\"") {
        return Ok(item("TLC GO", UnlockStatus::Ok, "us", ""));
    }
    Ok(item("TLC GO", UnlockStatus::No, "", ""))
}

// ── Medium complexity ──

/// AMC+ — check via redirects
pub async fn check_amc_plus(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.amcplus.com/").send().await?;
    let status = resp.status();
    if status == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("AMC+", UnlockStatus::Banned, "", ""));
    }
    // Check if redirected to geographic restriction page
    let final_url = resp.url().to_string();
    if final_url.contains("geographic-restriction") {
        return Ok(item("AMC+", UnlockStatus::No, "", ""));
    }
    if status.is_success() {
        // Try to extract country from URL path
        if let Some(seg) = final_url.split('/').nth(3) {
            if seg.len() == 2 && seg.chars().all(|c| c.is_ascii_alphabetic()) {
                return Ok(item("AMC+", UnlockStatus::Ok, &seg.to_lowercase(), ""));
            }
        }
        return Ok(item("AMC+", UnlockStatus::Ok, "us", ""));
    }
    Ok(item(
        "AMC+",
        UnlockStatus::No,
        "",
        &format!("HTTP {}", status),
    ))
}

/// Bing — check region from page
pub async fn check_bing(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.bing.com/").send().await?;
    let status = resp.status();
    if status == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("Bing", UnlockStatus::No, "", ""));
    }
    let body = resp.text().await?;
    if body.contains("cn.bing.com") {
        return Ok(item("Bing", UnlockStatus::No, "cn", ""));
    }
    // Try to extract Region:"XX"
    if let Some(start) = body.find("Region:\"") {
        let rest = &body[start + 8..];
        if rest.len() >= 2 {
            let region = &rest[..2];
            if region.chars().all(|c| c.is_ascii_alphabetic()) {
                if region == "CN" {
                    return Ok(item("Bing", UnlockStatus::No, "cn", ""));
                }
                return Ok(item("Bing", UnlockStatus::Ok, &region.to_lowercase(), ""));
            }
        }
    }
    Ok(item("Bing", UnlockStatus::Ok, "", ""))
}

/// Crave (CA) — check via manifest
pub async fn check_crave(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://capi.9c9media.com/destinations/se_atexace/platforms/desktop/bond/contents/2205173/contentpackages/4279732/manifest.mpd")
        .send().await?;
    let body = resp.text().await?;
    if body.contains("Geo Constraint Restrictions") {
        return Ok(item("Crave", UnlockStatus::No, "", ""));
    }
    Ok(item("Crave", UnlockStatus::Ok, "ca", ""))
}

/// DMM (JP) — check accessibility
pub async fn check_dmm(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://bitcoin.dmm.com").send().await?;
    let body = resp.text().await?;
    if body.contains("This page is not available in your area") {
        return Ok(item("DMM", UnlockStatus::No, "", ""));
    }
    if body.contains("暗号資産") {
        return Ok(item("DMM", UnlockStatus::Ok, "jp", ""));
    }
    Ok(item("DMM", UnlockStatus::Ok, "", ""))
}

/// Google Play Store — check region from page
pub async fn check_google_play_store(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://play.google.com/store/games")
        .send()
        .await?;
    let body = resp.text().await?;
    // Try to extract "zQmIje":"XX"
    if let Some(start) = body.find("zQmIje\":\"") {
        let rest = &body[start + 9..];
        if rest.len() >= 2 {
            let region = &rest[..2];
            if region.chars().all(|c| c.is_ascii_alphabetic()) {
                if region == "CN" {
                    return Ok(item("Google Play Store", UnlockStatus::No, "cn", ""));
                }
                return Ok(item(
                    "Google Play Store",
                    UnlockStatus::Ok,
                    &region.to_lowercase(),
                    "",
                ));
            }
        }
    }
    Ok(item("Google Play Store", UnlockStatus::Ok, "", ""))
}

/// J:COM On Demand (JP) — check accessibility
pub async fn check_j_com_on_demand(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://linkvod.myjcom.jp/auth/login")
        .send()
        .await?;
    let status = resp.status();
    if status == reqwest::StatusCode::FORBIDDEN || status == reqwest::StatusCode::BAD_GATEWAY {
        return Ok(item("J:COM On Demand", UnlockStatus::No, "", ""));
    }
    Ok(item("J:COM On Demand", UnlockStatus::Ok, "jp", ""))
}

/// K+ (VN) — check via API
pub async fn check_k_plus(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .post("https://tvapi-sgn.solocoo.tv/v1/provision")
        .header("content-type", "application/json")
        .body(r#"{"deviceId":"test","deviceName":"test","deviceType":"web","os":"windows","appVersion":"1.0.0"}"#)
        .send().await?;
    let body = resp.text().await?;
    if let Some(start) = body.find("\"geoCountryCode\":\"") {
        let rest = &body[start + 18..];
        if rest.len() >= 2 {
            let code = &rest[..2];
            if code == "VN" {
                return Ok(item("K+", UnlockStatus::Ok, "vn", ""));
            }
        }
    }
    Ok(item("K+", UnlockStatus::No, "", ""))
}

/// KBS (KR) — check accessibility
pub async fn check_kbs(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://vod.kbs.co.kr/index.html?source=episode&program_id=P0000121771&broadcast_complete_yn=Y&clip_info_page=1")
        .send().await?;
    let body = resp.text().await?;
    if body.contains("\"Domestic\": true") {
        return Ok(item("KBS", UnlockStatus::Ok, "kr", ""));
    }
    if body.contains(">새로고침<") {
        return Ok(item("KBS", UnlockStatus::No, "", ""));
    }
    Ok(item("KBS", UnlockStatus::Ok, "", ""))
}

/// Maori TV (NZ) — check via Brightcove API
pub async fn check_maori_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://edge.api.brightcove.com/playback/v1/accounts/1614493167001/videos/6278939271001")
        .header("Accept", "application/json;pk=BCpkADawqM0T8lW3nMChuAbrcunBBHmh4YkNl5e6ZrKQwPiK_Y83RAOF4DP5tyBF_ONBVgrEjqW6fbV0nKRuHvjRU3E8jdT9WMTOXfJODoPML6NUDCYTwTHxtNlr5YdyB0YA7Bvqk30uf8-H")
        .send().await?;
    let body = resp.text().await?;
    if body.contains("CLIENT_GEO") {
        return Ok(item("Maori TV", UnlockStatus::No, "", ""));
    }
    Ok(item("Maori TV", UnlockStatus::Ok, "nz", ""))
}

/// Movistar Plus+ (ES) — check accessibility
pub async fn check_movistar_plus(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://contratar.movistarplus.es/")
        .send()
        .await?;
    let status = resp.status();
    if status == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("Movistar Plus+", UnlockStatus::No, "", ""));
    }
    if status.is_success() {
        return Ok(item("Movistar Plus+", UnlockStatus::Ok, "es", ""));
    }
    Ok(item(
        "Movistar Plus+",
        UnlockStatus::No,
        "",
        &format!("HTTP {}", status),
    ))
}

/// NBC TV (US) — check via geolocation API
pub async fn check_nbc_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .post("https://geolocation.digitalsvc.apps.nbcuni.com/geolocation/live/nbc")
        .header("content-type", "application/json")
        .body("{}")
        .send()
        .await?;
    let body = resp.text().await?;
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
        let restricted = val
            .get("restricted")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        if !restricted {
            let country = val
                .get("requestInfo")
                .and_then(|v| v.get("countryCode"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            return Ok(item(
                "NBC TV",
                UnlockStatus::Ok,
                &country.to_lowercase(),
                "",
            ));
        }
        let code = val
            .get("restrictionDetails")
            .and_then(|v| v.get("code"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if code == "321" {
            return Ok(item("NBC TV", UnlockStatus::No, "", ""));
        }
    }
    Ok(item("NBC TV", UnlockStatus::No, "", ""))
}

/// PandaTV (KR) — check via API
pub async fn check_panda_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .post("https://api.pandalive.co.kr/v1/live/play")
        .header("content-type", "application/x-www-form-urlencoded")
        .body("action=watch&userId=test")
        .send()
        .await?;
    let status = resp.status();
    if status == reqwest::StatusCode::BAD_REQUEST {
        return Ok(item("Panda TV", UnlockStatus::Ok, "kr", ""));
    }
    if status == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("Panda TV", UnlockStatus::No, "", ""));
    }
    Ok(item("Panda TV", UnlockStatus::Ok, "", ""))
}

/// Reddit — check accessibility
pub async fn check_reddit(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.reddit.com/").send().await?;
    let status = resp.status();
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Ok(item("Reddit", UnlockStatus::Banned, "", ""));
    }
    if status.is_success() || status == reqwest::StatusCode::FOUND {
        return Ok(item("Reddit", UnlockStatus::Ok, "", ""));
    }
    if status == reqwest::StatusCode::FORBIDDEN {
        let body = resp.text().await?;
        if body.contains("blocked") {
            return Ok(item("Reddit", UnlockStatus::No, "", ""));
        }
    }
    Ok(item(
        "Reddit",
        UnlockStatus::No,
        "",
        &format!("HTTP {}", status),
    ))
}

/// SBS on Demand (AU) — check via API
pub async fn check_sbs_on_demand(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://www.sbs.com.au/api/v3/network?context=odwebsite")
        .send()
        .await?;
    let body = resp.text().await?;
    if body.contains("\"country_code\":\"AU\"") {
        return Ok(item("SBS on Demand", UnlockStatus::Ok, "au", ""));
    }
    Ok(item("SBS on Demand", UnlockStatus::No, "", ""))
}

/// Sky CH (CH) — check via API
pub async fn check_sky_ch(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .post("https://gateway.prd.sky.ch/user/customer/create")
        .header("content-type", "application/json")
        .body("{}")
        .send()
        .await?;
    let status = resp.status();
    if status == reqwest::StatusCode::FORBIDDEN {
        let body = resp.text().await?;
        if body.contains("GEO_BLOCKED") {
            return Ok(item("Sky CH", UnlockStatus::No, "", ""));
        }
        return Ok(item("Sky CH", UnlockStatus::Banned, "", ""));
    }
    if status == reqwest::StatusCode::METHOD_NOT_ALLOWED {
        return Ok(item("Sky CH", UnlockStatus::Ok, "ch", ""));
    }
    Ok(item(
        "Sky CH",
        UnlockStatus::No,
        "",
        &format!("HTTP {}", status),
    ))
}

/// Sky DE (DE) — check via Brightcove API
pub async fn check_sky_de(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://edge.api.brightcove.com/playback/v1/accounts/1050888051001/videos/6247131490001")
        .header("Accept", "application/json;pk=BCpkADawqM36_52vRwTHQWk0uVjcV2jyYBsW3WdOvvuSiUD884V9Q8iZV2Cp0jI8Ym7S0BiC0D0HL0H0BLb3Y0N0HL0H0BLb3Y0N0HL0H0BLb3Y0N0HL0H0BLb3Y0N")
        .send().await?;
    let body = resp.text().await?;
    if body.contains("CLIENT_GEO") {
        return Ok(item("Sky DE", UnlockStatus::No, "", ""));
    }
    Ok(item("Sky DE", UnlockStatus::Ok, "de", ""))
}

/// Sooka (MY) — check accessibility
pub async fn check_sooka(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://sooka.my/").send().await?;
    if resp.status().is_success() {
        Ok(item("Sooka", UnlockStatus::Ok, "my", ""))
    } else {
        Ok(item(
            "Sooka",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// TataPlay (IN) — check accessibility
pub async fn check_tata_play(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://watch.tataplay.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("TataPlay", UnlockStatus::Ok, "in", ""))
    } else {
        Ok(item(
            "TataPlay",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Wikipedia Editability — check zh.wikipedia.org sandbox edit
pub async fn check_wikipedia(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get(
            "https://zh.wikipedia.org/w/index.php?title=Wikipedia%3A%E6%B2%99%E7%9B%92&action=edit",
        )
        .send()
        .await?;
    let status = resp.status();
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Ok(item("Wikipedia", UnlockStatus::Banned, "", ""));
    }
    let body = resp.text().await?;
    if body.contains("Banned") {
        return Ok(item("Wikipedia", UnlockStatus::No, "", ""));
    }
    if status.is_success() {
        return Ok(item("Wikipedia", UnlockStatus::Ok, "", ""));
    }
    Ok(item(
        "Wikipedia",
        UnlockStatus::No,
        "",
        &format!("HTTP {}", status),
    ))
}

/// Max (formerly HBO Max) — check via API with VPN detection
pub async fn check_max(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let device_info = "beam/5.0.0 (desktop/desktop; Windows/10; afbb5daa-c327-461d-9460-d8e4b3ee4a1f/da0cdd94-5a39-42ef-aa68-54cbc1b852c3)";
    let disco_client = "WEB:10:beam:5.2.1";
    let disco_params = "realm=bolt";

    // Step 1: Get token
    let resp1 = client
        .get("https://default.any-any.prd.api.max.com/token?realm=bolt&deviceId=afbb5daa-c327-461d-9460-d8e4b3ee4a1f")
        .header("x-device-info", device_info)
        .header("x-disco-client", disco_client)
        .header("x-disco-params", disco_params)
        .send()
        .await?;
    let body1 = resp1.text().await?;
    let token = match serde_json::from_str::<serde_json::Value>(&body1) {
        Ok(v) => v["data"]["attributes"]["token"]
            .as_str()
            .unwrap_or("")
            .to_string(),
        Err(_) => {
            return Ok(item(
                "Max",
                UnlockStatus::Unexpected,
                "",
                "token parse failed",
            ))
        }
    };
    if token.is_empty() {
        return Ok(item("Max", UnlockStatus::No, "", "no token"));
    }

    // Step 2: Bootstrap to get tenant and region
    let resp2 = client
        .post("https://default.any-any.prd.api.max.com/session-context/headwaiter/v1/bootstrap")
        .header("Cookie", format!("st={}", token))
        .header("x-device-info", device_info)
        .header("x-disco-client", disco_client)
        .header("x-disco-params", disco_params)
        .header("Content-Type", "application/json")
        .body("{}")
        .send()
        .await?;
    let body2 = resp2.text().await?;
    let bootstrap: serde_json::Value = match serde_json::from_str(&body2) {
        Ok(v) => v,
        Err(_) => {
            return Ok(item(
                "Max",
                UnlockStatus::Unexpected,
                "",
                "bootstrap parse failed",
            ))
        }
    };

    let tenant = bootstrap["tenant"].as_str().unwrap_or("bolt");
    let home_market = bootstrap["attributes"]["homeMarket"].as_str().unwrap_or("");
    let region = home_market.to_lowercase();

    if region.is_empty() {
        return Ok(item("Max", UnlockStatus::No, "", "no region"));
    }

    // Step 3: Check playback for VPN detection
    let playback_url = format!(
        "https://default.{}-{}.any-any.prd.api.max.com/any/playback/v1/playbackInfo",
        tenant, home_market
    );
    let resp3 = client
        .get(&playback_url)
        .header("Cookie", format!("st={}", token))
        .header("x-device-info", device_info)
        .header("x-disco-client", disco_client)
        .header("x-disco-params", disco_params)
        .send()
        .await?;

    // Check for VPN in redirect or response
    if let Some(location) = resp3.headers().get("location") {
        let loc = location.to_str().unwrap_or("");
        if loc.contains("hbomax.com") || loc.contains("geo-availability") {
            return Ok(item("Max", UnlockStatus::No, &region, ""));
        }
    }

    if let Ok(body3) = resp3.text().await {
        if body3.contains("VPN") {
            return Ok(item("Max", UnlockStatus::Banned, &region, "VPN detected"));
        }
    }

    Ok(item("Max", UnlockStatus::Ok, &region, ""))
}
