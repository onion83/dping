use dping::proto::UnlockItem;
use super::UnlockStatus;
use super::helpers::{item, extract_cf_loc};

/// ChatGPT — Cloudflare trace for location
pub async fn check_chatgpt(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://chatgpt.com/cdn-cgi/trace").send().await?;
    let body = resp.text().await?;

    if let Some(region) = extract_cf_loc(&body) {
        return Ok(item("ChatGPT", UnlockStatus::Ok, &region.to_lowercase(), ""));
    }
    Ok(item("ChatGPT", UnlockStatus::Ok, "", ""))
}

/// Claude — Cloudflare trace for location
pub async fn check_claude(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://claude.ai/cdn-cgi/trace").send().await?;
    let body = resp.text().await?;

    if let Some(region) = extract_cf_loc(&body) {
        return Ok(item("Claude", UnlockStatus::Ok, &region.to_lowercase(), ""));
    }
    Ok(item("Claude", UnlockStatus::Ok, "", ""))
}

/// Copilot — check accessibility
pub async fn check_copilot(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://copilot.microsoft.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Copilot", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item("Copilot", UnlockStatus::No, "", &format!("HTTP {}", resp.status())))
    }
}

/// Gemini — check accessibility
pub async fn check_gemini(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://gemini.google.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Gemini", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item("Gemini", UnlockStatus::No, "", &format!("HTTP {}", resp.status())))
    }
}

/// Perplexity — check accessibility
pub async fn check_perplexity(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.perplexity.ai/").send().await?;
    if resp.status().is_success() {
        Ok(item("Perplexity", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item("Perplexity", UnlockStatus::No, "", &format!("HTTP {}", resp.status())))
    }
}
