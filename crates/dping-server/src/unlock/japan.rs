use super::helpers::item;
use super::UnlockStatus;
use dping::proto::UnlockItem;

/// U-NEXT (JP) — check accessibility
pub async fn check_unext(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://video.unext.jp/").send().await?;
    if resp.status().is_success() {
        Ok(item("U-NEXT", UnlockStatus::Ok, "jp", ""))
    } else {
        Ok(item(
            "U-NEXT",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Hulu Japan — check redirect for restrict
pub async fn check_hulu_japan(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://id.hulu.jp/").send().await?;
    let status = resp.status();
    let final_url = resp.url().to_string();

    if final_url.contains("restrict") {
        return Ok(item("Hulu Japan", UnlockStatus::No, "", "Restricted"));
    }
    if status == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("Hulu Japan", UnlockStatus::Banned, "", ""));
    }
    if status.is_redirection() || status.is_success() {
        return Ok(item("Hulu Japan", UnlockStatus::Ok, "jp", ""));
    }
    Ok(item(
        "Hulu Japan",
        UnlockStatus::No,
        "",
        &format!("HTTP {}", status),
    ))
}

/// Lemino (JP) — check accessibility
pub async fn check_lemino(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://lemino.docomo.ne.jp/").send().await?;
    if resp.status().is_success() {
        Ok(item("Lemino", UnlockStatus::Ok, "jp", ""))
    } else {
        Ok(item(
            "Lemino",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// TVer (JP) — check accessibility
pub async fn check_tver(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://tver.jp/").send().await?;
    if resp.status().is_success() {
        Ok(item("TVer", UnlockStatus::Ok, "jp", ""))
    } else {
        Ok(item(
            "TVer",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// FOD (JP) — check accessibility
pub async fn check_fod(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://fod.fujitv.co.jp/").send().await?;
    if resp.status().is_success() {
        Ok(item("FOD", UnlockStatus::Ok, "jp", ""))
    } else {
        Ok(item(
            "FOD",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Telasa (JP) — check accessibility
pub async fn check_telasa(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.telasa.jp/").send().await?;
    if resp.status().is_success() {
        Ok(item("Telasa", UnlockStatus::Ok, "jp", ""))
    } else {
        Ok(item(
            "Telasa",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// D Anime Store (JP) — check accessibility
pub async fn check_d_anime_store(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://animestore.docomo.ne.jp/")
        .send()
        .await?;
    if resp.status().is_success() {
        Ok(item("D Anime Store", UnlockStatus::Ok, "jp", ""))
    } else {
        Ok(item(
            "D Anime Store",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Abema (JP) — check accessibility
pub async fn check_abema(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://abema.tv/").send().await?;
    if resp.status().is_success() {
        Ok(item("Abema", UnlockStatus::Ok, "jp", ""))
    } else {
        Ok(item(
            "Abema",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// NHK+ (JP) — check accessibility
pub async fn check_nhk_plus(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://plus.nhk.jp/").send().await?;
    if resp.status().is_success() {
        Ok(item("NHK+", UnlockStatus::Ok, "jp", ""))
    } else {
        Ok(item(
            "NHK+",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Rakuten TV (JP/EU) — check accessibility
pub async fn check_rakuten_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://rakuten.tv/").send().await?;
    if resp.status().is_success() {
        Ok(item("Rakuten TV", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "Rakuten TV",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Radiko (JP) — check accessibility
pub async fn check_radiko(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://radiko.jp/").send().await?;
    if resp.status().is_success() {
        Ok(item("Radiko", UnlockStatus::Ok, "jp", ""))
    } else {
        Ok(item(
            "Radiko",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Karaoke@DAM (JP) — check accessibility
pub async fn check_karaoke_dam(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.clubdam.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Karaoke@DAM", UnlockStatus::Ok, "jp", ""))
    } else {
        Ok(item(
            "Karaoke@DAM",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Music.jp (JP) — check accessibility
pub async fn check_music_jp(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://music-book.jp/").send().await?;
    if resp.status().is_success() {
        Ok(item("Music.jp", UnlockStatus::Ok, "jp", ""))
    } else {
        Ok(item(
            "Music.jp",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// NicoNico (JP) — check accessibility
pub async fn check_niconico(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.nicovideo.jp/").send().await?;
    if resp.status().is_success() {
        Ok(item("NicoNico", UnlockStatus::Ok, "jp", ""))
    } else {
        Ok(item(
            "NicoNico",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// MGStage (JP) — check accessibility
pub async fn check_mgstage(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.mgstage.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("MGStage", UnlockStatus::Ok, "jp", ""))
    } else {
        Ok(item(
            "MGStage",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// AnimeFesta (JP) — check accessibility
pub async fn check_animefesta(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://animefesta.jp/").send().await?;
    if resp.status().is_success() {
        Ok(item("AnimeFesta", UnlockStatus::Ok, "jp", ""))
    } else {
        Ok(item(
            "AnimeFesta",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Kancolle (JP) — check accessibility
pub async fn check_kancolle(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://www.dmm.com/netgame/feature/kancolle.html")
        .send()
        .await?;
    if resp.status().is_success() {
        Ok(item("Kancolle", UnlockStatus::Ok, "jp", ""))
    } else {
        Ok(item(
            "Kancolle",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Pretty Derby (JP) — check accessibility
pub async fn check_pretty_derby(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://dmg.umamusume.jp/").send().await?;
    if resp.status().is_success() {
        Ok(item("Pretty Derby", UnlockStatus::Ok, "jp", ""))
    } else {
        Ok(item(
            "Pretty Derby",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// PJSK (JP) — check accessibility
pub async fn check_pjsk(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://pjsekai.sega.jp/").send().await?;
    if resp.status().is_success() {
        Ok(item("PJSK", UnlockStatus::Ok, "jp", ""))
    } else {
        Ok(item(
            "PJSK",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}
