use dping::proto::UnlockItem;
use super::UnlockStatus;
use super::helpers::item;

/// Spotify — check registration page availability
pub async fn check_spotify(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.spotify.com/").send().await?;
    let final_url = resp.url().to_string();
    let body = resp.text().await?;

    if final_url.contains("/gb/") || body.contains("United Kingdom") {
        return Ok(item("Spotify", UnlockStatus::Ok, "gb", ""));
    }
    // Extract region from URL path like /xx/
    if let Some(seg) = final_url.split('/').filter(|s| !s.is_empty()).nth(3) {
        if seg.len() == 2 && seg.chars().all(|c| c.is_ascii_alphabetic()) {
            return Ok(item("Spotify", UnlockStatus::Ok, &seg.to_lowercase(), ""));
        }
    }
    if body.contains("Spotify is currently not available") {
        return Ok(item("Spotify", UnlockStatus::No, "", "Not available"));
    }
    Ok(item("Spotify", UnlockStatus::Ok, "", ""))
}

/// Apple Music — check accessibility
pub async fn check_apple_music(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://music.apple.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Apple Music", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item("Apple Music", UnlockStatus::No, "", &format!("HTTP {}", resp.status())))
    }
}

/// YouTube Music — check accessibility
pub async fn check_youtube_music(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://music.youtube.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("YouTube Music", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item("YouTube Music", UnlockStatus::No, "", &format!("HTTP {}", resp.status())))
    }
}

/// Tidal — check accessibility
pub async fn check_tidal(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://tidal.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Tidal", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item("Tidal", UnlockStatus::No, "", &format!("HTTP {}", resp.status())))
    }
}

/// Deezer — check accessibility
pub async fn check_deezer(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.deezer.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Deezer", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item("Deezer", UnlockStatus::No, "", &format!("HTTP {}", resp.status())))
    }
}

/// Pandora — check accessibility (US only)
pub async fn check_pandora(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.pandora.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Pandora", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item("Pandora", UnlockStatus::No, "", &format!("HTTP {}", resp.status())))
    }
}

/// SoundCloud — check accessibility
pub async fn check_soundcloud(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://soundcloud.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("SoundCloud", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item("SoundCloud", UnlockStatus::No, "", &format!("HTTP {}", resp.status())))
    }
}

/// Amazon Music — check accessibility
pub async fn check_amazon_music(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://music.amazon.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Amazon Music", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item("Amazon Music", UnlockStatus::No, "", &format!("HTTP {}", resp.status())))
    }
}
