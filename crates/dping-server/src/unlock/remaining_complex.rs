use super::helpers::item;
use super::UnlockStatus;
use dping::proto::UnlockItem;
use serde_json;

/// Starz (US) — check geolocation API
pub async fn check_starz(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp1 = client
        .get("https://www.starz.com/sapi/header/v1/starz/us/109448574b2147ccbc494b429ff5ef1b")
        .header("referer", "https://www.starz.com/us/en/")
        .send()
        .await?;
    if resp1.status() == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("Starz", UnlockStatus::Banned, "", ""));
    }
    let authorization = resp1.text().await?;

    let resp2 = client
        .get("https://auth.starz.com/api/v4/User/geolocation")
        .header("AuthTokenAuthorization", &authorization)
        .header("BestAvailableToken", "true")
        .header("Origin", "https://www.starz.com")
        .header("Referer", "https://www.starz.com/")
        .header("X-Client-Features", "DeviceCount")
        .send()
        .await?;
    let body2 = resp2.text().await?;
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body2) {
        let allowed_access = val
            .get("isAllowedAccess")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let allowed_country = val
            .get("isAllowedCountry")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let known_proxy = val
            .get("isKnownProxy")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        if allowed_access && allowed_country && !known_proxy {
            return Ok(item("Starz", UnlockStatus::Ok, "", ""));
        }
    }
    Ok(item("Starz", UnlockStatus::No, "", ""))
}

/// MGM+ (US) — check via session + GraphQL
pub async fn check_mgm_plus(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp1 = client
        .post("https://api.epix.com/v2/sessions")
        .header("content-type", "application/json")
        .header("origin", "https://www.mgmplus.com")
        .header("referer", "https://www.mgmplus.com/")
        .body(r#"{"device":{"guid":"7a0baaaf-384c-45cd-a21d-310ca5d3002a","format":"console","os":"web","display_width":1865,"display_height":942,"app_version":"1.0.2","model":"browser","manufacturer":"google"},"apikey":"53e208a9bbaee479903f43b39d7301f7"}"#)
        .send().await?;
    let body1 = resp1.text().await?;
    if body1.contains("error code") {
        return Ok(item("MGM+", UnlockStatus::No, "", ""));
    }
    if body1.contains("blocked") {
        return Ok(item("MGM+", UnlockStatus::Banned, "", ""));
    }
    let session_token = serde_json::from_str::<serde_json::Value>(&body1)
        .ok()
        .and_then(|v| {
            v.get("device_session")?
                .get("session_token")?
                .as_str()
                .map(String::from)
        })
        .unwrap_or_default();

    let graphql = r#"{"operationName":"PlayFlow","variables":{"id":"c2VyaWVzOzEwMTc=","supportedActions":["open_url","show_notice","start_billing","play_content","log_in","noop","confirm_provider","unlinked_provider"],"streamTypes":[{"encryptionScheme":"CBCS","packagingSystem":"DASH"},{"encryptionScheme":"CENC","packagingSystem":"DASH"},{"encryptionScheme":"NONE","packagingSystem":"HLS"},{"encryptionScheme":"SAMPLE_AES","packagingSystem":"HLS"}]},"query":"query PlayFlow($id: String!, $supportedActions: [PlayFlowActionEnum!]!) {\n  playFlow(id: $id, supportedActions: $supportedActions) {\n    ... on StartBilling { type __typename }\n    ... on PlayContent { type __typename }\n    ... on ShowNotice { type title __typename }\n    __typename\n  }\n}"}"#;
    let resp2 = client
        .post("https://api.epix.com/graphql")
        .header("content-type", "application/json")
        .header("x-session-token", &session_token)
        .header("origin", "https://www.mgmplus.com")
        .header("referer", "https://www.mgmplus.com/")
        .body(graphql)
        .send()
        .await?;
    let body2 = resp2.text().await?;
    if body2.contains("Restricted") {
        return Ok(item("MGM+", UnlockStatus::No, "", ""));
    }
    if body2.contains("StartBilling") || body2.contains("PlayContent") {
        return Ok(item("MGM+", UnlockStatus::Ok, "", ""));
    }
    Ok(item("MGM+", UnlockStatus::Unexpected, "", ""))
}

/// Eurosport RO — check via token + playback
pub async fn check_eurosport_ro(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp1 = client
        .get("https://eu3-prod-direct.eurosport.ro/token?realm=eurosport")
        .header("accept", "*/*")
        .header("origin", "https://www.eurosport.ro")
        .header("referer", "https://www.eurosport.ro/")
        .header(
            "x-device-info",
            "escom/0.295.1 (unknown/unknown; Windows/10; d1a4a5d25212400d1e6985984604d740)",
        )
        .header("x-disco-client", "WEB:UNKNOWN:escom:0.295.1")
        .send()
        .await?;
    let body1 = resp1.text().await?;
    let token = serde_json::from_str::<serde_json::Value>(&body1)
        .ok()
        .and_then(|v| {
            v.get("data")?
                .get("attributes")?
                .get("token")?
                .as_str()
                .map(String::from)
        })
        .unwrap_or_default();

    let resp2 = client
        .get("https://eu3-prod-direct.eurosport.ro/playback/v2/videoPlaybackInfo/sourceSystemId/eurosport-vid2133403?usePreAuth=true")
        .header("Authorization", &format!("Bearer {}", token))
        .send().await?;
    let body2 = resp2.text().await?;
    if body2.contains("access.denied.geoblocked") {
        return Ok(item("Eurosport RO", UnlockStatus::No, "", ""));
    }
    if body2.contains("eurosport-vod") {
        return Ok(item("Eurosport RO", UnlockStatus::Ok, "ro", ""));
    }
    Ok(item("Eurosport RO", UnlockStatus::Unexpected, "", ""))
}

/// Mora (JP) — check via redirect
pub async fn check_mora(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let _ = client
        .post("https://mora.jp/env/regist")
        .header("content-type", "application/x-www-form-urlencoded")
        .body("returnUrl=%2Fbuy&userAgent=Mozilla%2F5.0&onTouchend=true")
        .send()
        .await;

    let resp2 = client
        .get("https://mora.jp/buy?__requestToken=1713764407153&returnUrl=https%3A%2F%2Fmora.jp%2Fpackage%2F43000087%2FTFDS01006B00Z")
        .send().await?;
    let status = resp2.status();
    if status == reqwest::StatusCode::FORBIDDEN
        || status == reqwest::StatusCode::INTERNAL_SERVER_ERROR
    {
        return Ok(item("Mora", UnlockStatus::No, "", ""));
    }
    if status.is_redirection() {
        if let Some(loc) = resp2.headers().get("location") {
            let loc_str = loc.to_str().unwrap_or("");
            if loc_str.contains("error") {
                return Ok(item("Mora", UnlockStatus::No, "", ""));
            }
            if loc_str.contains("signin") {
                return Ok(item("Mora", UnlockStatus::Ok, "jp", ""));
            }
        }
    }
    Ok(item(
        "Mora",
        UnlockStatus::Unexpected,
        "",
        &format!("HTTP {}", status),
    ))
}

/// NPO Start Plus (NL) — check via token + stream-link
pub async fn check_npo_start_plus(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp1 = client
        .get("https://npo.nl/start/api/domain/player-token?productId=LI_NL1_4188102")
        .header("referer", "https://npo.nl/start/live?channel=NPO1")
        .send()
        .await?;
    if resp1.status() == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("NPO Start Plus", UnlockStatus::Banned, "", ""));
    }
    let body1 = resp1.text().await?;
    let token = serde_json::from_str::<serde_json::Value>(&body1)
        .ok()
        .and_then(|v| v.get("token")?.as_str().map(String::from))
        .unwrap_or_default();

    let resp2 = client
        .post("https://prod.npoplayer.nl/stream-link")
        .header("content-type", "application/json")
        .header("authorization", &token)
        .header("referer", "https://npo.nl/")
        .header("origin", "https://npo.nl")
        .body(r#"{"profileName":"dash","drmType":"playready","referrerUrl":"https://npo.nl/start/live?channel=NPO1"}"#)
        .send().await?;
    let status = resp2.status();
    if status == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("NPO Start Plus", UnlockStatus::Banned, "", ""));
    }
    if status.as_u16() == 451 || status == reqwest::StatusCode::UNAUTHORIZED {
        return Ok(item("NPO Start Plus", UnlockStatus::No, "", ""));
    }
    if status == reqwest::StatusCode::OK {
        return Ok(item("NPO Start Plus", UnlockStatus::Ok, "nl", ""));
    }
    Ok(item(
        "NPO Start Plus",
        UnlockStatus::Unexpected,
        "",
        &format!("HTTP {}", status),
    ))
}

/// Discovery+ UK (GB) — check via token + users/me
pub async fn check_discovery_plus_uk(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp1 = client
        .get("https://disco-api.discoveryplus.co.uk/token?realm=questuk&deviceId=61ee588b07c4df08c02861ecc1366a592c4ad02d08e8228ecfee67501d98bf47&shortlived=true")
        .send().await?;
    let body1 = resp1.text().await?;
    let token = serde_json::from_str::<serde_json::Value>(&body1)
        .ok()
        .and_then(|v| {
            v.get("data")?
                .get("attributes")?
                .get("token")?
                .as_str()
                .map(String::from)
        })
        .unwrap_or_default();

    let resp2 = client
        .get("https://disco-api.discoveryplus.co.uk/users/me")
        .header("Cookie", &format!("st={}", token))
        .send()
        .await?;
    let body2 = resp2.text().await?;
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body2) {
        let territory = val
            .get("data")
            .and_then(|d| d.get("attributes"))
            .and_then(|a| a.get("currentLocationTerritory"))
            .and_then(|t| t.as_str())
            .unwrap_or("");
        if territory == "gb" {
            return Ok(item("Discovery+ UK", UnlockStatus::Ok, "gb", ""));
        }
    }
    Ok(item("Discovery+ UK", UnlockStatus::No, "", ""))
}

/// AETV (US) — check via Google DAI + Argus
pub async fn check_aetv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let step1_url = "https://dai.google.com/ondemand/hls/content/2540935/vid/2400478275868/streams";
    let step1_data = "dai-dlid=default_delivery_60101&afid=59946479&adobe_id=17218268117322661452685981206066538688&asnw=171213&caid=305489&resp=vmap1&cld=1&ctv=0&correlator=3412237903465914&ptt=20&osd=2&sdr=1&sdki=41&sdkv=h.3.740.0";
    let resp1 = client
        .post(step1_url)
        .header(
            "content-type",
            "application/x-www-form-urlencoded;charset=UTF-8",
        )
        .header("origin", "https://play.aetv.com")
        .header("referer", "https://play.aetv.com/")
        .body(step1_data)
        .send()
        .await?;
    let status1 = resp1.status();
    if status1 != reqwest::StatusCode::OK && status1 != reqwest::StatusCode::CREATED {
        return Ok(item(
            "A&E TV",
            UnlockStatus::Unexpected,
            "",
            &format!("Step1 HTTP {}", status1),
        ));
    }
    let body1 = resp1.text().await?;
    let manifest_url = serde_json::from_str::<serde_json::Value>(&body1)
        .ok()
        .and_then(|v| v.get("stream_manifest")?.as_str().map(String::from))
        .unwrap_or_default();
    if manifest_url.is_empty() {
        return Ok(item(
            "A&E TV",
            UnlockStatus::Unexpected,
            "",
            "No stream manifest",
        ));
    }
    // Extract originpath from manifest URL query
    let origin_path = if let Some(idx) = manifest_url.find("originpath=") {
        let rest = &manifest_url[idx + 11..];
        let end = rest.find('&').unwrap_or(rest.len());
        &rest[..end]
    } else {
        ""
    };
    let step2_url = format!(
        "https://argus.media.aetnd.com/?bestCdn=fastly&brand=aetv&dfpOp={}&client=tve-web-theo&sig=00697b29892c60831e3de250beaec91bd6ab73901a0ffb723b533130425058484d6c62",
        origin_path
    );
    let resp2 = client
        .get(&step2_url)
        .header("origin", "https://play.aetv.com")
        .header("referer", "https://play.aetv.com/")
        .send()
        .await?;
    let status2 = resp2.status();
    if status2 == reqwest::StatusCode::FORBIDDEN {
        let body2 = resp2.text().await?;
        if body2.contains("GeoLocationBlocked") {
            return Ok(item("A&E TV", UnlockStatus::No, "", ""));
        }
        if body2.contains("JWTExpiredSignature") {
            return Ok(item("A&E TV", UnlockStatus::Ok, "", ""));
        }
    }
    Ok(item(
        "A&E TV",
        UnlockStatus::Unexpected,
        "",
        &format!("Step2 HTTP {}", status2),
    ))
}
