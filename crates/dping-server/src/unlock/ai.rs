use super::helpers::{extract_cf_loc, extract_json_string, extract_meta_content, item, three_to_two_code};
use super::UnlockStatus;
use dping::proto::UnlockItem;

/// ChatGPT support country list (alpha-2 codes)
const GPT_SUPPORT: &[&str] = &[
    "AL", "DZ", "AD", "AO", "AG", "AR", "AM", "AU", "AT", "AZ", "BS", "BD", "BB", "BE", "BZ", "BJ",
    "BT", "BA", "BW", "BR", "BG", "BF", "CV", "CA", "CL", "CO", "KM", "CR", "HR", "CY", "DK", "DJ",
    "DM", "DO", "EC", "SV", "EE", "FJ", "FI", "FR", "GA", "GM", "GE", "DE", "GH", "GR", "GD", "GT",
    "GN", "GW", "GY", "HT", "HN", "HU", "IS", "IN", "ID", "IQ", "IE", "IL", "IT", "JM", "JP", "JO",
    "KZ", "KE", "KI", "KW", "KG", "LV", "LB", "LS", "LR", "LI", "LT", "LU", "MG", "MW", "MY", "MV",
    "ML", "MT", "MH", "MR", "MU", "MX", "MC", "MN", "ME", "MA", "MZ", "MM", "NA", "NR", "NP", "NL",
    "NZ", "NI", "NE", "NG", "MK", "NO", "OM", "PK", "PW", "PA", "PG", "PE", "PH", "PL", "PT", "QA",
    "RO", "RW", "KN", "LC", "VC", "WS", "SM", "ST", "SN", "RS", "SC", "SL", "SG", "SK", "SI", "SB",
    "ZA", "ES", "LK", "SR", "SE", "CH", "TH", "TG", "TO", "TT", "TN", "TR", "TV", "UG", "AE", "US",
    "UY", "VU", "ZM", "BO", "BN", "CG", "CZ", "VA", "FM", "MD", "PS", "KR", "TW", "TZ", "TL", "GB",
    "AQ",
];

/// Claude support country list (alpha-2 codes)
const CLAUDE_SUPPORT: &[&str] = &[
    "AL", "DZ", "AD", "AO", "AG", "AR", "AM", "AU", "AT", "AZ", "BS", "BH", "BD", "BB", "BE", "BZ",
    "BJ", "BT", "BO", "BA", "BW", "BR", "BN", "BG", "BF", "BI", "CV", "KH", "CM", "CA", "TD", "CL",
    "CO", "KM", "CG", "CR", "CI", "HR", "CY", "CZ", "DK", "DJ", "DM", "DO", "EC", "EG", "SV", "GQ",
    "EE", "SZ", "FJ", "FI", "FR", "GA", "GM", "GE", "DE", "GH", "GR", "GD", "GT", "GN", "GW", "GY",
    "HT", "HN", "HU", "IS", "IN", "ID", "IQ", "IE", "IL", "IT", "JM", "JP", "JO", "KZ", "KE", "KI",
    "KW", "KG", "LA", "LV", "LB", "LS", "LR", "LI", "LT", "LU", "MG", "MW", "MY", "MV", "MT", "MH",
    "MR", "MU", "MX", "FM", "MD", "MC", "MN", "ME", "MA", "MZ", "NA", "NR", "NP", "NL", "NZ", "NE",
    "NG", "MK", "NO", "OM", "PK", "PW", "PS", "PA", "PG", "PY", "PE", "PH", "PL", "PT", "QA", "RO",
    "RW", "KN", "LC", "VC", "WS", "SM", "ST", "SA", "SN", "RS", "SC", "SL", "SG", "SK", "SI", "SB",
    "ZA", "KR", "ES", "LK", "SR", "SE", "CH", "TW", "TJ", "TZ", "TH", "TL", "TG", "TO", "TT", "TN",
    "TR", "TM", "TV", "UG", "UA", "AE", "GB", "US", "UY", "UZ", "UZ", "VU", "VA", "VN", "ZM", "ZW",
];

/// Gemini support country list (alpha-2 codes)
const GEMINI_SUPPORT: &[&str] = &[
    "AX", "AL", "DZ", "AS", "AD", "AO", "AI", "AQ", "AG", "AR", "AM", "AW", "AU", "AT", "AZ", "BH",
    "BD", "BB", "BE", "BZ", "BJ", "BM", "BT", "BO", "BA", "BW", "BR", "IO", "VG", "BN", "BG", "BF",
    "BI", "CV", "KH", "CM", "CA", "BQ", "KY", "CF", "TD", "CL", "CX", "CC", "CO", "KM", "CK", "CR",
    "CI", "HR", "CW", "CZ", "CD", "DK", "DJ", "DM", "DO", "EC", "EG", "SV", "GQ", "ER", "EE", "SZ",
    "ET", "FK", "FO", "FJ", "FI", "FR", "GF", "PF", "TF", "GA", "GE", "DE", "GH", "GI", "GR", "GL",
    "GD", "GP", "GU", "GT", "GG", "GN", "GW", "GY", "HT", "HM", "HN", "HU", "IS", "IN", "ID", "IQ",
    "IE", "IM", "IL", "IT", "JM", "JP", "JE", "JO", "KZ", "KE", "KI", "XK", "KW", "KG", "LA", "LV",
    "LB", "LS", "LR", "LY", "LI", "LT", "LU", "MG", "MW", "MY", "MV", "ML", "MT", "MH", "MQ", "MR",
    "MU", "YT", "MX", "FM", "MD", "MC", "MN", "ME", "MS", "MA", "MZ", "MM", "NA", "NR", "NP", "NL",
    "NC", "NZ", "NI", "NE", "NG", "NU", "NF", "MK", "MP", "NO", "OM", "PK", "PW", "PS", "PA", "PG",
    "PY", "PE", "PH", "PN", "PL", "PT", "PR", "QA", "CY", "CG", "RE", "RO", "RW", "BL", "SH", "KN",
    "LC", "MF", "PM", "VC", "WS", "SM", "ST", "SA", "SN", "RS", "SC", "SL", "SG", "SX", "SK", "SI",
    "SB", "SO", "ZA", "GS", "KR", "SS", "ES", "LK", "SD", "SR", "SJ", "SE", "CH", "TW", "TJ", "TZ",
    "TH", "BS", "GM", "TL", "TG", "TK", "TO", "TT", "TN", "TR", "TM", "TC", "TV", "VI", "UG", "UA",
    "AE", "GB", "US", "UM", "UY", "UZ", "VU", "VA", "VE", "VN", "WF", "EH", "YE", "ZM", "ZW",
];

/// Grok restricted country list (alpha-2 codes)
const GROK_RESTRICTED: &[&str] = &["CN", "RU", "IR", "KP", "CU", "SY"];

/// Poe support country list (alpha-2 codes)
const POE_SUPPORT: &[&str] = &[
    "AD", "AL", "AG", "AR", "AU", "AT", "BS", "BB", "BE", "BA", "BW", "BR", "BN", "BG", "CA",
    "CL", "CO", "CR", "HR", "CY", "CZ", "DK", "DM", "DO", "EC", "SV", "EE", "FJ", "FI", "FR",
    "GM", "GE", "DE", "GH", "GR", "GD", "GT", "GY", "HT", "HN", "HU", "IS", "IN", "ID", "IQ",
    "IE", "IL", "IT", "JM", "JP", "JO", "KE", "KI", "KW", "LV", "LB", "LS", "LR", "LI", "LT",
    "LU", "MG", "MW", "MY", "MV", "MT", "MH", "MU", "MX", "FM", "MD", "MC", "MN", "ME", "MA",
    "MZ", "NR", "NP", "NL", "NZ", "NI", "NE", "NG", "MK", "NO", "OM", "PK", "PW", "PA", "PG",
    "PY", "PE", "PH", "PL", "PT", "QA", "RO", "RW", "KN", "LC", "VC", "WS", "SM", "ST", "SN",
    "RS", "SC", "SL", "SG", "SK", "SI", "SB", "ZA", "KR", "ES", "LK", "SR", "SE", "CH", "TH",
    "TG", "TO", "TT", "TN", "TR", "TV", "UG", "AE", "GB", "US", "UY", "VU", "ZM", "BO", "BN",
    "CG", "CZ", "VA", "FM", "MD", "PS", "KR", "TW", "TZ", "TL",
];

/// Mistral restricted country list (alpha-2 codes)
const MISTRAL_RESTRICTED: &[&str] = &["RU", "BY", "KP", "IR", "SY", "CU", "CN", "TM"];

/// ChatGPT — Cloudflare trace for location + VPN check + rate limit
pub async fn check_chatgpt(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://chatgpt.com/cdn-cgi/trace")
        .send()
        .await?;
    let body = resp.text().await?;

    let loc = match extract_cf_loc(&body) {
        Some(l) => l,
        None => {
            return Ok(item(
                "ChatGPT",
                UnlockStatus::Unexpected,
                "",
                "No loc in trace",
            ))
        }
    };

    // Second request to check VPN blocking and rate limit
    let resp2 = client.get("https://chatgpt.com").send().await?;
    let status2 = resp2.status();
    let body2 = resp2.text().await?;

    if body2.contains("VPN") {
        return Ok(item(
            "ChatGPT",
            UnlockStatus::Banned,
            &loc.to_lowercase(),
            "VPN Blocked",
        ));
    }
    if status2 == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Ok(item(
            "ChatGPT",
            UnlockStatus::Restricted,
            &loc.to_lowercase(),
            "429 Rate limit",
        ));
    }
    if loc == "T1" {
        return Ok(item("ChatGPT", UnlockStatus::Ok, "tor", ""));
    }
    if GPT_SUPPORT.contains(&loc.as_str()) {
        return Ok(item("ChatGPT", UnlockStatus::Ok, &loc.to_lowercase(), ""));
    }
    Ok(item("ChatGPT", UnlockStatus::No, &loc.to_lowercase(), ""))
}

/// Claude — Cloudflare trace for location + support country check + Tor detection
pub async fn check_claude(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://claude.ai/cdn-cgi/trace").send().await?;
    let body = resp.text().await?;

    let loc = match extract_cf_loc(&body) {
        Some(l) => l,
        None => {
            return Ok(item(
                "Claude",
                UnlockStatus::Unexpected,
                "",
                "No loc in trace",
            ))
        }
    };

    if loc == "T1" {
        return Ok(item("Claude", UnlockStatus::Ok, "tor", ""));
    }
    if CLAUDE_SUPPORT.contains(&loc.as_str()) {
        return Ok(item("Claude", UnlockStatus::Ok, &loc.to_lowercase(), ""));
    }
    Ok(item("Claude", UnlockStatus::No, &loc.to_lowercase(), ""))
}

/// Copilot — check accessibility
pub async fn check_copilot(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://copilot.microsoft.com/").send().await?;
    if resp.status().is_success() {
        Ok(item("Copilot", UnlockStatus::Ok, "", ""))
    } else {
        Ok(item(
            "Copilot",
            UnlockStatus::No,
            "",
            &format!("HTTP {}", resp.status()),
        ))
    }
}

/// Gemini — check with Cookie, extract 3-letter region code, convert to 2-letter
pub async fn check_gemini(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://gemini.google.com/?hl=en")
        .header("Cookie", "SOCS=CAISOAgeEitib3FfaWRlbnRpdHlmcm9udGVuZHVpc2VydmVyXzIwMjQwODExLjA4X3AwGgV6aC1DTiACGgYIgOfvtQY; NID=516=I_1jljreYQcLJzkCvUL8k6eIiBqaC8_mkGLq8XaPbFdY2MMgL9re9rZw7NC9scKoZJyI3pzxTfTqhklea0KVsKRKeRMyl-TOLZgzpb_rqoL2vH7J2_5Wlef7KTXVuLfArRqcGeFWF4OZ6HBfQqu7BQc_YiFfiXshUK1bAp19DZQOQ_nmzgacv-HSMnOG6wPOJsBD7qNXmf4IuQ;__Secure-ENID=delete")
        .send().await?;

    let status = resp.status();
    if status == reqwest::StatusCode::FORBIDDEN {
        return Ok(item("Gemini", UnlockStatus::Banned, "", ""));
    }
    if status == reqwest::StatusCode::FOUND {
        return Ok(item("Gemini", UnlockStatus::Failed, "", ""));
    }

    let body = resp.text().await?;

    // Extract 3-letter region code from pattern: ,2,1,200,"XXX"
    let region_3 = if let Some(start) = body.find(",2,1,200,\"") {
        let rest = &body[start + 10..];
        if rest.len() >= 3 {
            let code = &rest[..3];
            if code.chars().all(|c| c.is_ascii_uppercase()) {
                Some(code.to_string())
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    if let Some(ref code3) = region_3 {
        let code2 = three_to_two_code(code3);
        if !code2.is_empty() {
            if !GEMINI_SUPPORT.contains(&code2) {
                return Ok(item("Gemini", UnlockStatus::No, &code2.to_lowercase(), ""));
            }
            return Ok(item("Gemini", UnlockStatus::Ok, &code2.to_lowercase(), ""));
        }
    }

    Ok(item("Gemini", UnlockStatus::Unexpected, "", ""))
}

/// Perplexity — check accessibility with WAF block detection
pub async fn check_perplexity(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://www.perplexity.ai/").send().await?;
    let status = resp.status().as_u16();
    match status {
        200 => Ok(item("Perplexity", UnlockStatus::Ok, "", "")),
        403 => Ok(item(
            "Perplexity",
            UnlockStatus::Banned,
            "",
            "WAF block",
        )),
        451 => Ok(item("Perplexity", UnlockStatus::No, "", "Unavailable For Legal Reasons")),
        _ => Ok(item(
            "Perplexity",
            UnlockStatus::Unexpected,
            "",
            &format!("HTTP {}", status),
        )),
    }
}

/// Poe (Quora) — Cloudflare trace for location + support country check
pub async fn check_poe(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://poe.com/cdn-cgi/trace")
        .send()
        .await?;
    let body = resp.text().await?;

    let loc = match extract_cf_loc(&body) {
        Some(l) => l,
        None => return Ok(item("Poe", UnlockStatus::Unexpected, "", "No loc in trace")),
    };

    if POE_SUPPORT.contains(&loc.as_str()) {
        return Ok(item("Poe", UnlockStatus::Ok, &loc.to_lowercase(), ""));
    }
    Ok(item("Poe", UnlockStatus::No, &loc.to_lowercase(), ""))
}

/// Mistral AI — Cloudflare trace for location + restricted country check
pub async fn check_mistral(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://chat.mistral.ai/cdn-cgi/trace")
        .send()
        .await?;
    let body = resp.text().await?;

    let loc = match extract_cf_loc(&body) {
        Some(l) => l,
        None => {
            return Ok(item(
                "Mistral",
                UnlockStatus::Unexpected,
                "",
                "No loc in trace",
            ))
        }
    };

    if MISTRAL_RESTRICTED.contains(&loc.as_str()) {
        return Ok(item("Mistral", UnlockStatus::No, &loc.to_lowercase(), ""));
    }
    Ok(item("Mistral", UnlockStatus::Ok, &loc.to_lowercase(), ""))
}

/// Grok (x.AI) — Cloudflare trace for location + restricted country check
pub async fn check_grok(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://grok.com/cdn-cgi/trace")
        .send()
        .await?;
    let body = resp.text().await?;

    let loc = match extract_cf_loc(&body) {
        Some(l) => l,
        None => {
            return Ok(item(
                "Grok",
                UnlockStatus::Unexpected,
                "",
                "No loc in trace",
            ))
        }
    };

    if GROK_RESTRICTED.contains(&loc.as_str()) {
        return Ok(item("Grok", UnlockStatus::No, &loc.to_lowercase(), ""));
    }
    Ok(item("Grok", UnlockStatus::Ok, &loc.to_lowercase(), ""))
}

/// Coze (ByteDance) — API-based region detection
pub async fn check_coze(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client
        .get("https://www.coze.com/api/developer/get_login_info")
        .send()
        .await?;

    let status = resp.status().as_u16();
    if status != 200 {
        return Ok(item(
            "Coze",
            UnlockStatus::Unexpected,
            "",
            &format!("HTTP {}", status),
        ));
    }

    let body = resp.text().await?;

    // Check if forbidden region
    if body.contains(r#""IsForbiddenRegion":true"#) {
        return Ok(item("Coze", UnlockStatus::No, "", "Forbidden region"));
    }

    // Extract CountryCode from JSON
    let region = extract_json_string(&body, "CountryCode")
        .map(|s| s.to_lowercase())
        .unwrap_or_default();

    Ok(item("Coze", UnlockStatus::Ok, &region, ""))
}

/// DeepSeek — check availability + region via sign-in page
pub async fn check_deepseek(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    // Step 1: Check availability via chat.deepseek.com (matches upstream)
    let resp = client.get("https://chat.deepseek.com/").send().await?;
    let status = resp.status().as_u16();

    if status == 403 {
        return Ok(item("DeepSeek", UnlockStatus::Banned, "", ""));
    }
    if status != 200 {
        return Ok(item(
            "DeepSeek",
            UnlockStatus::Failed,
            "",
            &format!("HTTP {}", status),
        ));
    }

    // Step 2: Get region from sign-in page (hardcoded IP with Host header)
    // Upstream creates a fresh http.Client with InsecureSkipVerify + no connection pooling
    let region = match reqwest::Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(std::time::Duration::from_secs(10))
        .pool_idle_timeout(std::time::Duration::from_secs(0))
        .build()
    {
        Ok(insecure_client) => {
            match insecure_client
                .get("https://116.205.40.114/sign_in")
                .header("Host", "chat.deepseek.com")
                .send()
                .await
            {
                Ok(r) => match r.text().await {
                    Ok(body) => extract_meta_content(&body, "region").unwrap_or_default(),
                    Err(_) => String::new(),
                },
                Err(_) => String::new(),
            }
        }
        Err(_) => String::new(),
    };

    Ok(item("DeepSeek", UnlockStatus::Ok, &region.to_lowercase(), ""))
}

/// Kimi (Moonshot AI) — check availability + region via API
pub async fn check_kimi(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    // Step 1: Check availability
    let resp = client.get("https://kimi.moonshot.cn/").send().await?;
    let status = resp.status().as_u16();
    if status != 200 {
        return Ok(item(
            "Kimi",
            if status == 403 {
                UnlockStatus::No
            } else {
                UnlockStatus::Unexpected
            },
            "",
            &format!("HTTP {}", status),
        ));
    }

    // Step 2: Get region from API
    let region = match client
        .post("https://www.kimi.com/apiv2/kimi.gateway.order.v1.GoodsService/ListGoods")
        .header("Content-Type", "application/json")
        .body("{}")
        .send()
        .await
    {
        Ok(r) => match r.text().await {
            Ok(body) => {
                // Extract "useRegion":"REGION_XXX"
                extract_json_string(&body, "useRegion")
                    .map(|s| {
                        s.strip_prefix("REGION_")
                            .unwrap_or(&s)
                            .to_lowercase()
                    })
                    .unwrap_or_default()
            }
            Err(_) => String::new(),
        },
        Err(_) => String::new(),
    };

    Ok(item("Kimi", UnlockStatus::Ok, &region, ""))
}

/// Dola AI — check accessibility
pub async fn check_dola(client: &reqwest::Client) -> anyhow::Result<UnlockItem> {
    let resp = client.get("https://dola-ai.com/").send().await?;
    match resp.status().as_u16() {
        200 => Ok(item("Dola", UnlockStatus::Ok, "", "")),
        403 => Ok(item("Dola", UnlockStatus::No, "", "")),
        _ => Ok(item(
            "Dola",
            UnlockStatus::Unexpected,
            "",
            &format!("HTTP {}", resp.status()),
        )),
    }
}
