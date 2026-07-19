use super::helpers::item;
use super::UnlockStatus;
use dping::proto::UnlockItem;
use serde_json;

/// Spotify — POST to signup API to check country availability (matches Go implementation)
pub async fn check_spotify(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .post("https://spclient.wg.spotify.com/signup/public/v1/account")
        .header("Accept-Language", "en")
        .header("content-type", "application/x-www-form-urlencoded")
        .body("birth_day=11&birth_month=11&birth_year=2000&collect_personal_info=undefined&creation_flow=&creation_point=https%3A%2F%2Fwww.spotify.com%2Fhk-en%2F&displayname=Gay%20Lord&gender=male&iagree=1&key=a1e486e2729f46d6bb368d6b2bcda326&platform=www&referrer=&send-email=0&thirdpartyemail=0&identifier_token=AgE6YTvEzkReHNfJpO114514")
        .send().await?;

    let status = resp.status();
    if status == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("Spotify", UnlockStatus::Banned, "", ""));
    }

    let body = resp.text().await?;

    // Try to parse JSON response
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
        let s = val.get("status").and_then(|v| v.as_i64()).unwrap_or(0);
        let country = val.get("country").and_then(|v| v.as_str()).unwrap_or("");
        let launched = val
            .get("is_country_launched")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        if s == 320 {
            return Ok(item("Spotify", UnlockStatus::No, "", ""));
        }
        if s == 311 && launched {
            return Ok(item(
                "Spotify",
                UnlockStatus::Ok,
                &country.to_lowercase(),
                "",
            ));
        }
    }

    Ok(item("Spotify", UnlockStatus::No, "", ""))
}

/// Apple Music — check accessibility
pub async fn check_apple_music(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://music.apple.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Apple Music", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "Apple Music",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// YouTube Music — check accessibility
pub async fn check_youtube_music(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://music.youtube.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("YouTube Music", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "YouTube Music",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Tidal — check accessibility
pub async fn check_tidal(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://tidal.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Tidal", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "Tidal",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Deezer — check accessibility
pub async fn check_deezer(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.deezer.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Deezer", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "Deezer",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Pandora — check accessibility (US only)
pub async fn check_pandora(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.pandora.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Pandora", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item(
            "Pandora",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// SoundCloud — check accessibility
pub async fn check_soundcloud(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://soundcloud.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("SoundCloud", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "SoundCloud",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Amazon Music — check accessibility
pub async fn check_amazon_music(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://music.amazon.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Amazon Music", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "Amazon Music",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}
