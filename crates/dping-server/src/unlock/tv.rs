use super::helpers::item;
use super::UnlockStatus;
use dping::proto::UnlockItem;

/// Sling TV (US) — check via geo API with region detection
pub async fn check_sling_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://p-geo.movetv.com/geo").send().await?;
    let body = resp.text().await?;
    let geo: serde_json::Value = match serde_json::from_str(&body) {
        Ok(v) => v,
        Err(_) => {
            return Ok(item(
                "Sling TV",
                UnlockStatus::Unexpected,
                "",
                "parse failed",
            ))
        }
    };

    let country = geo["country"].as_str().unwrap_or("");
    let region = three_to_two_code(country);
    let ip_restricted = geo["ip_restricted"].as_bool().unwrap_or(true);

    if ip_restricted {
        Ok(item("Sling TV", UnlockStatus::No, &region, ""))
    } else {
        Ok(item("Sling TV", UnlockStatus::Ok, &region, ""))
    }
}

/// Convert 3-letter country code to 2-letter (ISO 3166-1 alpha-3 → alpha-2)
fn three_to_two_code(code: &str) -> String {
    match code.to_uppercase().as_str() {
        "USA" => "us",
        "GBR" => "gb",
        "CAN" => "ca",
        "AUS" => "au",
        "DEU" => "de",
        "FRA" => "fr",
        "JPN" => "jp",
        "KOR" => "kr",
        "CHN" => "cn",
        "HKG" => "hk",
        "TWN" => "tw",
        "SGP" => "sg",
        "MYS" => "my",
        "THA" => "th",
        "VNM" => "vn",
        "IDN" => "id",
        "PHL" => "ph",
        "IND" => "in",
        "BRA" => "br",
        "MEX" => "mx",
        "ARG" => "ar",
        "CHL" => "cl",
        "NZL" => "nz",
        "ZAF" => "za",
        "NGA" => "ng",
        "KEN" => "ke",
        "EGY" => "eg",
        "SAU" => "sa",
        "ARE" => "ae",
        "ISR" => "il",
        "TUR" => "tr",
        "RUS" => "ru",
        "UKR" => "ua",
        "POL" => "pl",
        "NLD" => "nl",
        "BEL" => "be",
        "SWE" => "se",
        "NOR" => "no",
        "DNK" => "dk",
        "FIN" => "fin",
        "CHE" => "ch",
        "AUT" => "at",
        "ITA" => "it",
        "ESP" => "es",
        "PRT" => "pt",
        "GRC" => "gr",
        "CZE" => "cz",
        "ROU" => "ro",
        "HUN" => "hu",
        "IRL" => "ie",
        "HRV" => "hr",
        "BGR" => "bg",
        "SVK" => "sk",
        "SVN" => "si",
        "LTU" => "lt",
        "LVA" => "lv",
        "EST" => "ee",
        "LUX" => "lux",
        "MLT" => "mt",
        "CYP" => "cy",
        _ => {
            // If it's already 2-letter, return as-is
            if code.len() == 2 {
                return code.to_lowercase();
            }
            ""
        }
    }
    .to_string()
}

/// Fubo TV (US) — check accessibility
pub async fn check_fubo_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.fubo.tv/").send().await?;
    if resp.status().is_success() {
        Ok(item("Fubo TV", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item(
            "Fubo TV",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Philo (US) — check accessibility
pub async fn check_philo(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://philo.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Philo", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item(
            "Philo",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// DirecTV Stream (US) — check accessibility
pub async fn check_directv_stream(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.directv.com/stream/").send().await?;
    if resp.status().is_success() {
        Ok(item("DirecTV Stream", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item(
            "DirecTV Stream",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// YouTube TV (US) — check accessibility
pub async fn check_youtube_tv(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://tv.youtube.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("YouTube TV", UnlockStatus::Ok, "us", ""))
    } else {
        Ok(item(
            "YouTube TV",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}
