use super::helpers::{extract_cf_loc, item};
use super::UnlockStatus;
use dping::proto::UnlockItem;
use serde_json;

/// Amediateka (RU) — check redirect
pub async fn check_amediateka(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.amediateka.ru/").send().await?;
    let status = resp.status();
    if status.is_redirection() {
        if let Some(loc) = resp.headers().get("location") {
            let loc_str = loc.to_str().unwrap_or("");
            if loc_str.contains("unavailable") {
                return Ok(item("Amediateka", UnlockStatus::No, "", ""));
            }
        }
        return Ok(item("Amediateka", UnlockStatus::Unexpected, "", ""));
    }
    if status == reqwest::StatusCode::OK {
        return Ok(item("Amediateka", UnlockStatus::Ok, "ru", ""));
    }
    if status.as_u16() == 503 || status.as_u16() == 445 {
        return Ok(item("Amediateka", UnlockStatus::Banned, "", ""));
    }
    Ok(item(
        "Amediateka",
        UnlockStatus::Unexpected,
        "",
        &format!("HTTP {}", status),
    ))
}

/// DirecTV GO (SA) — check status
pub async fn check_directv_go(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://www.directvgo.com/registrarse")
        .send()
        .await?;
    let status = resp.status();
    if status == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("DirecTV GO", UnlockStatus::No, "", ""));
    }
    if status.is_success() {
        return Ok(item("DirecTV GO", UnlockStatus::No, "", ""));
    }
    if status == reqwest::StatusCode::MOVED_PERMANENTLY {
        return Ok(item("DirecTV GO", UnlockStatus::Ok, "", ""));
    }
    Ok(item(
        "DirecTV GO",
        UnlockStatus::Unexpected,
        "",
        &format!("HTTP {}", status),
    ))
}

/// Ofiii (TW) — check API
pub async fn check_ofiii(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://cdi.ofiii.com/ofiii_cdi/video/urls?device_type=pc&device_id=b4e377ac-8870-43a4-957a-07f95549a03d&media_type=comic&asset_id=vod68157-020020M001&project_num=OFWEB00&puid=dcafe020-e335-49fb-b9c7-52bd9a15c305")
        .send().await?;
    let status = resp.status();
    if status == reqwest::StatusCode::OK {
        return Ok(item("Ofiii", UnlockStatus::Ok, "tw", ""));
    }
    if status == reqwest::StatusCode::BAD_REQUEST {
        return Ok(item("Ofiii", UnlockStatus::No, "", ""));
    }
    Ok(item(
        "Ofiii",
        UnlockStatus::Unexpected,
        "",
        &format!("HTTP {}", status),
    ))
}

/// Rakuten Magazine (JP) — check accessibility
pub async fn check_rakuten_magazine(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://data-cloudauthoring.magazine.rakuten.co.jp/rem_repository/////////.key")
        .send()
        .await?;
    let status = resp.status();
    if status == reqwest::StatusCode::NOT_FOUND {
        return Ok(item("Rakuten Magazine", UnlockStatus::Ok, "jp", ""));
    }
    if status == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("Rakuten Magazine", UnlockStatus::No, "", ""));
    }
    Ok(item(
        "Rakuten Magazine",
        UnlockStatus::Unexpected,
        "",
        &format!("HTTP {}", status),
    ))
}

/// Galaxy Play (VN) — check API
pub async fn check_galaxy_play(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://api.glxplay.io/account/device/new")
        .send()
        .await?;
    let status = resp.status();
    if status == reqwest::StatusCode::NOT_FOUND {
        return Ok(item("Galaxy Play", UnlockStatus::Ok, "vn", ""));
    }
    if status == reqwest::StatusCode::BAD_REQUEST {
        let body = resp.text().await?;
        if body.starts_with('<') {
            return Ok(item("Galaxy Play", UnlockStatus::No, "", ""));
        }
        if body.contains("495") || body.contains("not available in your region") {
            return Ok(item("Galaxy Play", UnlockStatus::No, "", ""));
        }
    }
    Ok(item(
        "Galaxy Play",
        UnlockStatus::Unexpected,
        "",
        &format!("HTTP {}", status),
    ))
}

/// ErogameScape (JP) — check accessibility
pub async fn check_erogamescape(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://erogamescape.org/~ap2/ero/toukei_kaiseki/")
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await;
    match resp {
        Ok(resp) => {
            let status = resp.status();
            if status.is_success() {
                let body = resp.text().await?;
                if body.contains("18歳") {
                    return Ok(item("ErogameScape", UnlockStatus::Ok, "jp", ""));
                }
                return Ok(item("ErogameScape", UnlockStatus::No, "", ""));
            }
            Ok(item(
                "ErogameScape",
                UnlockStatus::Unexpected,
                "",
                &format!("HTTP {}", status),
            ))
        }
        Err(_) => Ok(item("ErogameScape", UnlockStatus::No, "", "Timeout")),
    }
}

/// 4GTV (TW) — check POST API
pub async fn check_4gtv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .post("https://api2.4gtv.tv//Vod/GetVodUrl3")
        .header("content-type", "application/x-www-form-urlencoded")
        .body("value=D33jXJ0JVFkBqV%2BZSi1mhPltbejAbPYbDnyI9hmfqjKaQwRQdj7ZKZRAdb16%2FRUrE8vGXLFfNKBLKJv%2BfDSiD%2BZJlUa5Msps2P4IWuTrUP1%2BCnS255YfRadf%2BKLUhIPj")
        .send().await?;
    let status = resp.status();
    if status.is_success() {
        return Ok(item("4GTV", UnlockStatus::Ok, "tw", ""));
    }
    Ok(item(
        "4GTV",
        UnlockStatus::No,
        "",
        &format!("HTTP {}", status),
    ))
}

/// Channel 5 (GB) — check API
pub async fn check_channel5(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let url = format!(
        "https://cassie.channel5.com/api/v2/live_media/my5desktopng/C5.json?timestamp={}&auth=0_rZDiY0hp_TNcDyk2uD-Kl40HqDbXs7hOawxyqPnbI",
        timestamp
    );
    let resp = client.get(&url).send().await?;
    let body = resp.text().await?;
    if body.starts_with('<') {
        return Ok(item("Channel 5", UnlockStatus::Banned, "", ""));
    }
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
        let code = val.get("code").and_then(|v| v.as_str()).unwrap_or("");
        match code {
            "3000" => return Ok(item("Channel 5", UnlockStatus::No, "", "")),
            "3001" => return Ok(item("Channel 5", UnlockStatus::No, "", "Proxy Detected")),
            "4003" => return Ok(item("Channel 5", UnlockStatus::Ok, "gb", "")),
            _ => {}
        }
    }
    Ok(item("Channel 5", UnlockStatus::Unexpected, "", ""))
}

/// NLZIET (NL) — check via cdn-cgi/trace
pub async fn check_nlziet(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let body = client
        .get("https://nlziet.nl/cdn-cgi/trace")
        .send()
        .await?
        .text()
        .await?;
    let loc = match extract_cf_loc(&body) {
        Some(l) => l,
        None => {
            return Ok(item(
                "NLZIET",
                UnlockStatus::Unexpected,
                "",
                "No loc in trace",
            ))
        }
    };
    let supported = [
        "BE", "BG", "CZ", "DK", "DE", "EE", "IE", "EL", "ES", "FR", "HR", "IT", "CY", "LV", "LT",
        "LU", "HU", "MT", "NL", "AT", "PL", "PT", "RO", "SI", "SK", "FI", "SE",
    ];
    if supported.contains(&loc.as_str()) {
        return Ok(item("NLZIET", UnlockStatus::Ok, &loc.to_lowercase(), ""));
    }
    Ok(item("NLZIET", UnlockStatus::No, "", ""))
}

/// TNTSports (GB) — check page content
pub async fn check_tntsports(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.tntsports.co.uk/").send().await?;
    let status = resp.status();
    if status == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("TNTSports", UnlockStatus::Banned, "", ""));
    }
    if status == reqwest::StatusCode::TEMPORARY_REDIRECT {
        if let Some(loc) = resp.headers().get("location") {
            let loc_str = loc.to_str().unwrap_or("");
            if loc_str.contains("geoblocking") {
                return Ok(item("TNTSports", UnlockStatus::No, "", ""));
            }
        }
    }
    if status.is_success() {
        let body = resp.text().await?;
        if let Some(start) = body.find(r#""countryCode":""#) {
            let rest = &body[start + 15..];
            if rest.len() >= 3 && &rest[2..3] == "\"" {
                let code = &rest[..2];
                if code.chars().all(|c| c.is_ascii_alphabetic()) {
                    return Ok(item(
                        "TNTSports",
                        UnlockStatus::Ok,
                        &code.to_lowercase(),
                        "",
                    ));
                }
            }
        }
        if let Some(start) = body.find(r#"\"countryCode\":\""#) {
            let rest = &body[start + 17..];
            if rest.len() >= 4 && &rest[2..4] == "\"" {
                let code = &rest[..2];
                if code.chars().all(|c| c.is_ascii_alphabetic()) {
                    return Ok(item(
                        "TNTSports",
                        UnlockStatus::Ok,
                        &code.to_lowercase(),
                        "",
                    ));
                }
            }
        }
    }
    Ok(item("TNTSports", UnlockStatus::No, "", ""))
}

/// VideoLand (NL) — check GraphQL
pub async fn check_videoland(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .post("https://api.videoland.com/subscribe/videoland-account/graphql")
        .header("content-type", "application/json")
        .header("apollographql-client-name", "apollo_accounts_base")
        .header("origin", "https://www.videoland.com")
        .header("referer", "https://www.videoland.com/")
        .body(r#"{"operationName":"IsOnboardingGeoBlocked","variables":{},"query":"query IsOnboardingGeoBlocked {\n  isOnboardingGeoBlocked\n}\n"}"#)
        .send().await?;
    let body = resp.text().await?;
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
        let blocked = val
            .get("data")
            .and_then(|d| d.get("isOnboardingGeoBlocked"))
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        if blocked {
            return Ok(item("VideoLand", UnlockStatus::No, "", ""));
        }
        return Ok(item("VideoLand", UnlockStatus::Ok, "nl", ""));
    }
    Ok(item("VideoLand", UnlockStatus::Unexpected, "", ""))
}

/// Wowow (JP) — check playback auth API
pub async fn check_wowow(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .post("https://mapi.wowow.co.jp/api/v1/playback/auth")
        .header("content-type", "application/json")
        .body(r#"{"meta_id":81174}"#)
        .send()
        .await?;
    let status = resp.status();
    let body = resp.text().await?;
    if status == reqwest::StatusCode::FORBIDDEN {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
            let code = val
                .get("error")
                .and_then(|e| e.get("code"))
                .and_then(|c| c.as_i64())
                .unwrap_or(0);
            match code {
                2055 => return Ok(item("Wowow", UnlockStatus::No, "", "")),
                2041 | 2003 => return Ok(item("Wowow", UnlockStatus::Ok, "jp", "")),
                _ => {}
            }
        }
    }
    Ok(item(
        "Wowow",
        UnlockStatus::Unexpected,
        "",
        &format!("HTTP {}", status),
    ))
}

/// VideoMarket (JP) — check GraphQL API
pub async fn check_video_market(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .post("https://www.videomarket.jp/graphql")
        .header("content-type", "application/json")
        .header("authorization", "Bearer eyJhbGciOiJSUzI1NiIsInR5cCI6IkpXVCJ9.eyJleHAiOjQ4MTkxNTkyMDIsImlhdCI6MTY2NTU1OTIwMiwiaXNzIjoiaHR0cHM6Ly9hdXRoLnZpZGVvbWFya2V0LmpwIiwic3ViIjoiY2ZjZDIwODQ5NWQ1NjVlZjY2ZTdkZmY5Zjk4NzY0ZGEiLCJ1c2VyX3R5cGUiOjAsInNpdGVfdHlwZSI6MiwiY2xpZW50X2lkIjoiYmVkNDdkOTFiMDVhYjgzMGM4YzBhYmFiYjQwNTg5MTFhY2E5NTdkMDBkMTUzNjA2MjI3NzNhOTQ0Y2RlNzRhNSIsInZtaWQiOjB9.Tq18RCxpVz1oV1lja52uRmF0nT6Oa0QsZMTVlPfANwb-RrcSn7PwE9vh7GdNIBc0ydDxRoUMuhStz_Kbu8KxvAh25eafFh7hf0DDqWKKU4ayPMueaR12t74SjFIRC7Cla1NR4uRn3_mgJfZFqOkIf6L5OR9LOVIBhrQPkhbMyqwZyh_kxTH7ToJIQoINb036ftqcF1KfR8ndtBlkrrWWnDpfkmE7-fJQHh92oKKd9l98W5awuEQo0MFspIdSNgt3gLi9t1RRKPDISGlzJkwMLPkHIUlWWZaAmnEkwSeZCPj_WJaqUqBATYKhi3yJZNGlHsScQ_KgAopxlsI6-c88Gps8i6yHvPVYw3hQ9XYq9gVL_SpyW9dKKSPE9MY6I19JHLBXuFXi5OJccqtQzTnKm_ZQM3EcKt5s0cNlXm9RMt0fNdRTQdJ53noD9o-b6hUIxDcHScJ_-30Emiv-55g5Sq9t5KPWO6o0Ggokkj42zin69MxCiUSHXk5FgeY8rX76yGBeLPLPIaaRPXEC1Jeo1VO56xNnQpyX_WHqHWDKhmOh1qSzaxiAiC5POMsTfwGr19TwXHUldYXxuNMIfeAaPZmNTzR5J6XdenFkLnrssVzXdThdlqHpfguLFvHnXTCAm0ZhFIJmacMNw1IxGmCQfkM4HtgKB9ZnWm6P0jIISdg")
        .header("origin", "https://www.videomarket.jp")
        .header("referer", "https://www.videomarket.jp/")
        .body(r#"{"operationName":"repPacksOnTab","variables":{"fullTitleId":"292072","groupType":"SINGLE_CHOICE","page":{"current":1,"size":20}},"query":"query repPacksOnTab($fullTitleId: String!, $groupType: GroupType!, $page: PageInput!) {\n  repPacksOnTab(fullTitleId: $fullTitleId, groupType: $groupType, page: $page) {\n    repFullPackId\n    __typename\n  }\n}\n"}"#)
        .send().await?;
    let status = resp.status();
    if status == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("VideoMarket", UnlockStatus::Banned, "", ""));
    }
    let body = resp.text().await?;
    if body.contains("OverseasAccess") {
        return Ok(item("VideoMarket", UnlockStatus::No, "", ""));
    }
    if body.contains("292072") {
        return Ok(item("VideoMarket", UnlockStatus::Ok, "jp", ""));
    }
    Ok(item("VideoMarket", UnlockStatus::Unexpected, "", ""))
}
