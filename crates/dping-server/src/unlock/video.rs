use dping::proto::UnlockItem;
use super::UnlockStatus;
use super::helpers::{item, extract_quoted};

/// Netflix — 3-step: check title availability + extract region from redirect URL
pub async fn check_netflix(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    // Step 1: Check a region-locked title
    let url1 = "https://www.netflix.com/title/81280792";
    let resp1 = client.get(url1).send().await?;
    let status1 = resp1.status();

    if status1 == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("Netflix", UnlockStatus::Banned, "", "Banned"));
    }

    // Step 2: Check Originals-only title
    let url2 = "https://www.netflix.com/title/70143836";
    let resp2 = client.get(url2).send().await?;
    let status2 = resp2.status();

    if status1 == reqwest::StatusCode::NOT_FOUND && status2 == reqwest::StatusCode::NOT_FOUND {
        return Ok(item("Netflix", UnlockStatus::Restricted, "", "Originals Only"));
    }

    // Step 3: Extract region from redirect URL
    let url3 = "https://www.netflix.com/title/80018499";
    let resp3 = client.get(url3).send().await?;
    let final_url = resp3.url().to_string();

    // URL pattern: https://www.netflix.com/-/xx-...  or /xx/
    if let Some(seg) = final_url.split('/').nth(3) {
        // Handle "/-/tw-..." pattern
        let region = seg.split('-').next().unwrap_or("");
        if region.len() == 2 && region.chars().all(|c| c.is_ascii_alphabetic()) {
            return Ok(item("Netflix", UnlockStatus::Ok, &region.to_lowercase(), ""));
        }
        if seg.len() == 2 && seg.chars().all(|c| c.is_ascii_alphabetic()) {
            return Ok(item("Netflix", UnlockStatus::Ok, &seg.to_lowercase(), ""));
        }
    }

    Ok(item("Netflix", UnlockStatus::Ok, "us", ""))
}

/// YouTube Premium — check page body for availability + countryCode
pub async fn check_youtube(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let url = "https://www.youtube.com/premium";
    let resp = client.get(url).send().await?;
    let body = resp.text().await?;

    if body.contains("www.google.cn") {
        return Ok(item("YouTube", UnlockStatus::No, "cn", ""));
    }
    if body.contains("Premium is not available in your country") {
        return Ok(item("YouTube", UnlockStatus::No, "", "Premium not available"));
    }

    if let Some(region) = extract_quoted(&body, "\"countryCode\":\"") {
        return Ok(item("YouTube", UnlockStatus::Ok, &region.to_lowercase(), ""));
    }

    // Fallback: page has purchase/manage buttons means premium is available
    if body.contains("premiumPurchaseButton")
        || body.contains("manageSubscriptionButton")
        || body.contains("/月")
        || body.contains("/month")
    {
        return Ok(item("YouTube", UnlockStatus::Ok, "us", ""));
    }

    Ok(item("YouTube", UnlockStatus::Ok, "", ""))
}

/// TikTok — extract region from page body
pub async fn check_tiktok(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let url = "https://www.tiktok.com/explore";
    let resp = client.get(url).send().await?;
    let body = resp.text().await?;

    if body.contains("https://www.tiktok.com/hk/notfound") {
        return Ok(item("TikTok", UnlockStatus::No, "", "HK blocked"));
    }

    if let Some(region) = extract_quoted(&body, "\"region\":\"") {
        return Ok(item("TikTok", UnlockStatus::Ok, &region.to_lowercase(), ""));
    }

    Ok(item("TikTok", UnlockStatus::No, "", "Region not detected"))
}

/// Disney+ — 4-step token exchange (simplified: check GraphQL inSupportedLocation + countryCode)
pub async fn check_disney_plus(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    // Step 1: Device registration
    let device_body = r#"{"deviceFamily":"browser","applicationRuntime":"chrome","deviceProfile":"windows","attributes":{}}"#;
    let resp1 = client
        .post("https://disney.api.edge.bamgrid.com/devices")
        .header("authorization", "Bearer ZGlzbmV5JmJyb3dzZXImMS4wLjA.Cu56AgSfBTDag5NiRA81oLHkDZfu5L3CKadnefEAY84")
        .header("content-type", "application/json")
        .body(device_body)
        .send().await?;

    let body1 = resp1.text().await?;
    if body1.contains("403 ERROR") || body1.contains("forbidden") {
        return Ok(item("Disney+", UnlockStatus::No, "", "Region not supported"));
    }

    // Extract assertion
    let assertion = match extract_quoted(&body1, "\"assertion\":\"") {
        Some(a) => a,
        None => return Ok(item("Disney+", UnlockStatus::No, "", "Device registration failed")),
    };

    // Step 2: Token exchange
    let token_body = format!("grant_type=urn:ietf:params:oauth:grant-type:token-exchange&latitude=0&longitude=0&platform=browser&subject_token={}&subject_token_type=urn:bamtech:params:oauth:token-type:device", assertion);
    let resp2 = client
        .post("https://disney.api.edge.bamgrid.com/token")
        .header("authorization", "Bearer ZGlzbmV5JmJyb3dzZXImMS4wLjA.Cu56AgSfBTDag5NiRA81oLHkDZfu5L3CKadnefEAY84")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(token_body)
        .send().await?;

    let body2 = resp2.text().await?;
    if body2.contains("forbidden-location") || body2.contains("403") {
        return Ok(item("Disney+", UnlockStatus::No, "", "Forbidden location"));
    }

    let access_token = match extract_quoted(&body2, "\"access_token\":\"") {
        Some(t) => t,
        None => return Ok(item("Disney+", UnlockStatus::Ok, "", "")),
    };

    // Step 3: Check Disney+ homepage availability
    let resp3 = client.get("https://www.disneyplus.com/").send().await?;
    let final_url = resp3.url().to_string();
    if final_url.contains("preview") || final_url.contains("unavailable") {
        return Ok(item("Disney+", UnlockStatus::No, "", "Preview only"));
    }

    // Step 4: GraphQL query for inSupportedLocation + countryCode
    let graphql_body = r#"{"query":"mutation refreshToken($input:RefreshTokenInput!){refreshToken(refreshToken:$input){activeSession{sessionId}}}", "variables":{"input":{"refreshToken":"dummy"}}}"#;
    let resp4 = client
        .post("https://disney.api.edge.bamgrid.com/graph/v1/device/graphql")
        .header("authorization", format!("Bearer {}", access_token))
        .header("content-type", "application/json")
        .body(graphql_body)
        .send().await?;

    let body4 = resp4.text().await?;
    if body4.contains("\"inSupportedLocation\":false") {
        return Ok(item("Disney+", UnlockStatus::No, "", "Not supported location"));
    }

    if let Some(region) = extract_quoted(&body4, "\"countryCode\":\"") {
        return Ok(item("Disney+", UnlockStatus::Ok, &region.to_lowercase(), ""));
    }

    // If we got this far, token exchange succeeded -> likely available
    Ok(item("Disney+", UnlockStatus::Ok, "", ""))
}

/// Amazon Prime Video — extract currentTerritory from page
pub async fn check_prime_video(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let url = "https://www.primevideo.com/";
    let resp = client.get(url).send().await?;
    let body = resp.text().await?;

    if body.contains("api-services-support@amazon.com") {
        return Ok(item("Amazon Prime Video", UnlockStatus::No, "", "WAF/Captcha"));
    }

    if let Some(territory) = extract_quoted(&body, "\"currentTerritory\":\"") {
        return Ok(item("Amazon Prime Video", UnlockStatus::Ok, &territory.to_lowercase(), ""));
    }

    // Fallback: check storefront redirect
    if let Some(start) = body.find("storefront") {
        let rest = &body[start..];
        if let Some(href_start) = rest.find("href=\"") {
            let href = &rest[href_start + 6..];
            if let Some(end) = href.find('"') {
                let store_url = &href[..end];
                let resp2 = client.get(store_url).send().await?;
                let body2 = resp2.text().await?;
                if let Some(t) = extract_quoted(&body2, "\"currentTerritory\":\"") {
                    return Ok(item("Amazon Prime Video", UnlockStatus::Ok, &t.to_lowercase(), ""));
                }
            }
        }
    }

    Ok(item("Amazon Prime Video", UnlockStatus::Ok, "", ""))
}

/// Hulu (US) — POST login attempt, check error type
pub async fn check_hulu(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .post("https://auth.hulu.com/v4/web/password/authenticate")
        .header("content-type", "application/x-www-form-urlencoded")
        .body("user_email=test&password=test&scenario=web_password_login")
        .send().await?;

    let status = resp.status();
    if status == reqwest::StatusCode::NOT_ACCEPTABLE {
        return Ok(item("Hulu", UnlockStatus::Banned, "", "Banned"));
    }

    let body = resp.text().await?;
    if body.contains("GEO_BLOCKED") {
        return Ok(item("Hulu", UnlockStatus::No, "", "Geo blocked"));
    }
    if body.contains("LOGIN_FORBIDDEN") {
        return Ok(item("Hulu", UnlockStatus::Ok, "us", ""));
    }

    Ok(item("Hulu", UnlockStatus::No, "", &format!("HTTP {}", status)))
}

/// HBO Go Asia — JSON API geog check
pub async fn check_hbo_go_asia(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let url = "https://api2.hbogoasia.com/v1/geog?lang=undefined&version=0&bundleId=www.hbogoasia.com";
    let resp = client.get(url).send().await?;
    let body = resp.text().await?;

    let territory = extract_quoted(&body, "\"Territory\":\"").unwrap_or_default();
    if territory.is_empty() {
        return Ok(item("HBO Max", UnlockStatus::No, "", "Not available"));
    }
    let country = extract_quoted(&body, "\"Country\":\"").unwrap_or_default();
    Ok(item("HBO Max", UnlockStatus::Ok, &country.to_lowercase(), &territory))
}

/// Paramount+ — check HTTP status
pub async fn check_paramount_plus(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.paramountplus.com/").send().await?;
    let status = resp.status();
    if status.is_success() {
        Ok(item("Paramount+", UnlockStatus::Ok, "us", ""))
    } else if status == reqwest::StatusCode::FORBIDDEN {
        Ok(item("Paramount+", UnlockStatus::Banned, "", ""))
    } else {
        Ok(item("Paramount+", UnlockStatus::No, "", &format!("HTTP {}", status)))
    }
}

/// Peacock — check HTTP status
pub async fn check_peacock(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.peacocktv.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Peacock", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item("Peacock", UnlockStatus::No, "", &format!("HTTP {}", resp.status())))
    }
}

/// Apple TV+ — check page accessibility
pub async fn check_apple_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://tv.apple.com/").send().await?;
    let final_url = resp.url().to_string();
    let body = resp.text().await?;

    if final_url.contains("503") || body.contains("unavailable") {
        return Ok(item("Apple TV+", UnlockStatus::No, "", "Unavailable"));
    }
    // Apple TV doesn't expose region easily, default OK
    Ok(item("Apple TV+", UnlockStatus::Ok, "", ""))
}

/// Discovery+ — check accessibility
pub async fn check_discovery_plus(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.discoveryplus.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Discovery+", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item("Discovery+", UnlockStatus::No, "", &format!("HTTP {}", resp.status())))
    }
}

/// Crunchyroll — check page for region
pub async fn check_crunchyroll(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.crunchyroll.com/").send().await?;
    let success = resp.status().is_success();
    let body = resp.text().await?;
    if let Some(region) = extract_quoted(&body, "\"countryCode\":\"") {
        return Ok(item("Crunchyroll", UnlockStatus::Ok, &region.to_lowercase(), ""));
    }
    if success {
        Ok(item("Crunchyroll", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item("Crunchyroll", UnlockStatus::No, "", ""))
    }
}

/// Funimation — check accessibility
pub async fn check_funimation(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.funimation.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Funimation", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item("Funimation", UnlockStatus::No, "", &format!("HTTP {}", resp.status())))
    }
}

/// Dazn — check accessibility via API
pub async fn check_dazn(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.dazn.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Dazn", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item("Dazn", UnlockStatus::No, "", &format!("HTTP {}", resp.status())))
    }
}

/// Tubi — check accessibility
pub async fn check_tubi(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://tubitv.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Tubi", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item("Tubi", UnlockStatus::No, "", &format!("HTTP {}", resp.status())))
    }
}

/// Pluto TV — check accessibility
pub async fn check_pluto_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://pluto.tv/").send().await?;
    if resp.status().is_success() {
        Ok(item("Pluto TV", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item("Pluto TV", UnlockStatus::No, "", &format!("HTTP {}", resp.status())))
    }
}

/// Roku Channel — check accessibility
pub async fn check_roku_channel(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://therokuchannel.roku.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Roku Channel", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item("Roku Channel", UnlockStatus::No, "", &format!("HTTP {}", resp.status())))
    }
}

/// Plex — check accessibility
pub async fn check_plex(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.plex.tv/").send().await?;
    if resp.status().is_success() {
        Ok(item("Plex", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item("Plex", UnlockStatus::No, "", &format!("HTTP {}", resp.status())))
    }
}
