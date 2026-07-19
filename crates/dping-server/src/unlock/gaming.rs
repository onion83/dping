use super::helpers::item;
use super::UnlockStatus;
use dping::proto::UnlockItem;

/// Steam — check store accessibility
pub async fn check_steam(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://store.steampowered.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Steam", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "Steam",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Epic Games — check store accessibility
pub async fn check_epic_games(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://www.epicgames.com/store/")
        .send()
        .await?;
    if resp.status().is_success() {
        Ok(item("Epic Games", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "Epic Games",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// EA Play — check accessibility
pub async fn check_ea_play(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.ea.com/ea-play").send().await?;
    if resp.status().is_success() {
        Ok(item("EA Play", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "EA Play",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Xbox — check accessibility
pub async fn check_xbox(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.xbox.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Xbox", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "Xbox",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// PlayStation — check store accessibility
pub async fn check_playstation(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://store.playstation.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("PlayStation", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "PlayStation",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Nintendo eShop — check store accessibility
pub async fn check_nintendo_eshop(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.nintendo.com/store/").send().await?;
    if resp.status().is_success() {
        Ok(item("Nintendo eShop", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "Nintendo eShop",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// GOG — check accessibility
pub async fn check_gog(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.gog.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("GOG", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "GOG",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Roblox — check accessibility
pub async fn check_roblox(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.roblox.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Roblox", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "Roblox",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// NowGG — check accessibility
pub async fn check_nowgg(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://now.gg/").send().await?;
    if resp.status().is_success() {
        Ok(item("NowGG", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "NowGG",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}
