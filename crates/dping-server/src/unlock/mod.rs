pub mod platforms;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;
use anyhow::Result;

use dping::proto::{UnlockItem, UnlockContent};
use dping::config::UnlockServerConfig;

/// Status codes matching MediaUnlockTest Go implementation
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum UnlockStatus {
    Ok,           // 1: unlocked
    NetworkError, // -1: network error
    Error,        // -2: general error
    Restricted,   // 2: restricted
    No,           // 3: not supported
    Banned,       // 4: banned
    Failed,       // 5: failed
    Unexpected,   // 6: unexpected
}

impl UnlockStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            UnlockStatus::Ok => "ok",
            UnlockStatus::NetworkError => "network_error",
            UnlockStatus::Error => "error",
            UnlockStatus::Restricted => "restricted",
            UnlockStatus::No => "no",
            UnlockStatus::Banned => "banned",
            UnlockStatus::Failed => "failed",
            UnlockStatus::Unexpected => "unexpected",
        }
    }

}

/// Platform definition (name and v6 support)
#[allow(dead_code)]
struct PlatformDef {
    name: &'static str,
    supports_v6: bool,
}

/// Media unlock checker
pub struct UnlockChecker {
    client: reqwest::Client,
    platforms: HashMap<String, PlatformDef>,
    semaphore: Arc<Semaphore>,
    #[allow(dead_code)]
    timeout: Duration,
}

impl UnlockChecker {
    pub fn new(config: &UnlockServerConfig) -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.timeout))
            .build()?;

        let mut platforms = HashMap::new();
        
        // Register all supported platforms
        Self::register_platforms(&mut platforms);

        Ok(Self {
            client,
            platforms,
            semaphore: Arc::new(Semaphore::new(config.coroutine as usize)),
            timeout: Duration::from_secs(config.timeout),
        })
    }

    fn register_platforms(platforms: &mut HashMap<String, PlatformDef>) {
        for meta in platforms::PLATFORMS {
            platforms.insert(meta.name.to_string(), PlatformDef {
                name: meta.name,
                supports_v6: false, // TODO: per-platform v6 support
            });
        }
    }

    /// Dispatch to the correct platform detection function
    async fn detect_platform(client: &reqwest::Client, name: &str) -> Result<UnlockItem> {
        // Normalize to canonical name for case-insensitive matching
        let canonical = platforms::get_platform_meta(name)
            .map(|m| m.name)
            .unwrap_or(name);
        match canonical {
            "Netflix" => Self::check_netflix(client).await,
            "YouTube" => Self::check_youtube(client).await,
            "TikTok" => Self::check_tiktok(client).await,
            "Disney+" => Self::check_disney_plus(client).await,
            "Amazon Prime Video" => Self::check_prime_video(client).await,
            "ChatGPT" => Self::check_chatgpt(client).await,
            "Claude" => Self::check_claude(client).await,
            "Copilot" => Self::check_copilot(client).await,
            "Gemini" => Self::check_gemini(client).await,
            _ => anyhow::bail!("Unknown platform: {}", name),
        }
    }

    pub async fn check_platforms(&self, platform_names: &[String]) -> Result<UnlockContent> {
        let start = Instant::now();
        let mut tasks = Vec::new();

        for name in platform_names {
            // Case-insensitive lookup (name is already normalized by lib, but be safe)
            let canonical = self.platforms.keys()
                .find(|k| k.eq_ignore_ascii_case(name));
            if canonical.is_some() {
                let client = self.client.clone();
                let platform_name = name.clone();
                let semaphore = self.semaphore.clone();
                
                // Acquire permit INSIDE spawn so all tasks are submitted immediately
                tasks.push(tokio::spawn(async move {
                    let _permit = semaphore.acquire_owned().await.unwrap();
                    let result = tokio::time::timeout(
                        Duration::from_secs(15),
                        Self::detect_platform(&client, &platform_name)
                    ).await;
                    
                    match result {
                        Ok(Ok(item)) => item,
                        Ok(Err(e)) => UnlockItem {
                            name: platform_name,
                            status: UnlockStatus::Error.as_str().to_string(),
                            region: String::new(),
                            info: format!("Error: {}", e),
                        },
                        Err(_) => UnlockItem {
                            name: platform_name,
                            status: UnlockStatus::NetworkError.as_str().to_string(),
                            region: String::new(),
                            info: "Timeout".to_string(),
                        },
                    }
                }));
            }
        }

        let mut items = Vec::new();
        for task in tasks {
            items.push(task.await?);
        }

        let duration_ms = start.elapsed().as_millis() as u64;
        let total = items.len() as u32;
        let ok_count = items.iter().filter(|i| i.status == "ok").count() as u32;
        let no_count = items.iter().filter(|i| i.status == "no").count() as u32;
        let error_count = items.iter().filter(|i| 
            i.status == "error" || i.status == "network_error" || i.status == "failed"
        ).count() as u32;

        Ok(UnlockContent {
            items,
            duration_ms,
            total,
            ok_count,
            no_count,
            error_count,
        })
    }

    // Platform detection implementations
    async fn check_netflix(client: &reqwest::Client) -> Result<UnlockItem> {
        // Check Netflix region by accessing title page
        let url = "https://www.netflix.com/title/81280792";
        let response = client.get(url).send().await?;
        
        let status = response.status();
        let final_url = response.url().to_string();
        
        if status == 403 {
            return Ok(UnlockItem {
                name: "Netflix".to_string(),
                status: UnlockStatus::Banned.as_str().to_string(),
                region: String::new(),
                info: "Banned".to_string(),
            });
        }
        
        if status == 404 {
            return Ok(UnlockItem {
                name: "Netflix".to_string(),
                status: UnlockStatus::Ok.as_str().to_string(),
                region: String::new(),
                info: "Originals Only".to_string(),
            });
        }
        
        // Extract region from URL
        if let Some(region) = final_url.split('/').nth(3) {
            if region.len() == 2 {
                return Ok(UnlockItem {
                    name: "Netflix".to_string(),
                    status: UnlockStatus::Ok.as_str().to_string(),
                    region: region.to_lowercase(),
                    info: String::new(),
                });
            }
        }
        
        Ok(UnlockItem {
            name: "Netflix".to_string(),
            status: UnlockStatus::No.as_str().to_string(),
            region: String::new(),
            info: String::new(),
        })
    }

    async fn check_youtube(client: &reqwest::Client) -> Result<UnlockItem> {
        // Check YouTube Premium availability
        let url = "https://www.youtube.com/premium";
        let response = client.get(url).send().await?;
        
        let body = response.text().await?;
        
        if body.contains("Premium is not available in your country") {
            return Ok(UnlockItem {
                name: "YouTube".to_string(),
                status: UnlockStatus::No.as_str().to_string(),
                region: String::new(),
                info: "Premium not available".to_string(),
            });
        }
        
        // Extract region from response
        if let Some(region_start) = body.find("\"countryCode\":\"") {
            let region_start = region_start + 15;
            if let Some(region_end) = body[region_start..].find('"') {
                let region = &body[region_start..region_start + region_end];
                return Ok(UnlockItem {
                    name: "YouTube".to_string(),
                    status: UnlockStatus::Ok.as_str().to_string(),
                    region: region.to_lowercase(),
                    info: String::new(),
                });
            }
        }
        
        Ok(UnlockItem {
            name: "YouTube".to_string(),
            status: UnlockStatus::Ok.as_str().to_string(),
            region: String::new(),
            info: String::new(),
        })
    }

    async fn check_tiktok(client: &reqwest::Client) -> Result<UnlockItem> {
        let url = "https://www.tiktok.com/explore";
        let response = client.get(url).send().await?;
        
        let body = response.text().await?;
        
        if let Some(region_start) = body.find("\"region\":\"") {
            let region_start = region_start + 10;
            if let Some(region_end) = body[region_start..].find('"') {
                let region = &body[region_start..region_start + region_end];
                return Ok(UnlockItem {
                    name: "TikTok".to_string(),
                    status: UnlockStatus::Ok.as_str().to_string(),
                    region: region.to_lowercase(),
                    info: String::new(),
                });
            }
        }
        
        Ok(UnlockItem {
            name: "TikTok".to_string(),
            status: UnlockStatus::No.as_str().to_string(),
            region: String::new(),
            info: "Region not detected".to_string(),
        })
    }

    async fn check_disney_plus(client: &reqwest::Client) -> Result<UnlockItem> {
        // Disney+ uses a complex token-based system
        // For simplicity, we'll check if the service is accessible
        let url = "https://www.disneyplus.com/";
        let response = client.get(url).send().await?;
        
        let status = response.status();
        
        if status.is_success() {
            Ok(UnlockItem {
                name: "Disney+".to_string(),
                status: UnlockStatus::Ok.as_str().to_string(),
                region: String::new(),
                info: String::new(),
            })
        } else if status == 403 {
            Ok(UnlockItem {
                name: "Disney+".to_string(),
                status: UnlockStatus::Banned.as_str().to_string(),
                region: String::new(),
                info: "Banned".to_string(),
            })
        } else {
            Ok(UnlockItem {
                name: "Disney+".to_string(),
                status: UnlockStatus::No.as_str().to_string(),
                region: String::new(),
                info: format!("HTTP {}", status),
            })
        }
    }

    async fn check_prime_video(client: &reqwest::Client) -> Result<UnlockItem> {
        let url = "https://www.primevideo.com/";
        let response = client.get(url).send().await?;
        
        let body = response.text().await?;
        
        // Extract territory from response
        if let Some(territory_start) = body.find("currentTerritory\":\"") {
            let territory_start = territory_start + 19;
            if let Some(territory_end) = body[territory_start..].find('"') {
                let territory = &body[territory_start..territory_start + territory_end];
                return Ok(UnlockItem {
                    name: "Amazon Prime Video".to_string(),
                    status: UnlockStatus::Ok.as_str().to_string(),
                    region: territory.to_lowercase(),
                    info: String::new(),
                });
            }
        }
        
        Ok(UnlockItem {
            name: "Amazon Prime Video".to_string(),
            status: UnlockStatus::Ok.as_str().to_string(),
            region: String::new(),
            info: String::new(),
        })
    }

    async fn check_chatgpt(client: &reqwest::Client) -> Result<UnlockItem> {
        let url = "https://chatgpt.com/cdn-cgi/trace";
        let response = client.get(url).send().await?;
        
        let body = response.text().await?;
        
        if let Some(loc_start) = body.find("loc=") {
            let loc_start = loc_start + 4;
            if let Some(loc_end) = body[loc_start..].find('\n') {
                let region = body[loc_start..loc_start + loc_end].trim();
                return Ok(UnlockItem {
                    name: "ChatGPT".to_string(),
                    status: UnlockStatus::Ok.as_str().to_string(),
                    region: region.to_lowercase(),
                    info: String::new(),
                });
            }
        }
        
        Ok(UnlockItem {
            name: "ChatGPT".to_string(),
            status: UnlockStatus::Ok.as_str().to_string(),
            region: String::new(),
            info: String::new(),
        })
    }

    async fn check_claude(client: &reqwest::Client) -> Result<UnlockItem> {
        let url = "https://claude.ai/cdn-cgi/trace";
        let response = client.get(url).send().await?;
        
        let body = response.text().await?;
        
        if let Some(loc_start) = body.find("loc=") {
            let loc_start = loc_start + 4;
            if let Some(loc_end) = body[loc_start..].find('\n') {
                let region = body[loc_start..loc_start + loc_end].trim();
                return Ok(UnlockItem {
                    name: "Claude".to_string(),
                    status: UnlockStatus::Ok.as_str().to_string(),
                    region: region.to_lowercase(),
                    info: String::new(),
                });
            }
        }
        
        Ok(UnlockItem {
            name: "Claude".to_string(),
            status: UnlockStatus::Ok.as_str().to_string(),
            region: String::new(),
            info: String::new(),
        })
    }

    async fn check_copilot(client: &reqwest::Client) -> Result<UnlockItem> {
        let url = "https://copilot.microsoft.com/";
        let response = client.get(url).send().await?;
        
        if response.status().is_success() {
            Ok(UnlockItem {
                name: "Copilot".to_string(),
                status: UnlockStatus::Ok.as_str().to_string(),
                region: String::new(),
                info: String::new(),
            })
        } else {
            Ok(UnlockItem {
                name: "Copilot".to_string(),
                status: UnlockStatus::No.as_str().to_string(),
                region: String::new(),
                info: format!("HTTP {}", response.status()),
            })
        }
    }

    async fn check_gemini(client: &reqwest::Client) -> Result<UnlockItem> {
        let url = "https://gemini.google.com/";
        let response = client.get(url).send().await?;
        
        if response.status().is_success() {
            Ok(UnlockItem {
                name: "Gemini".to_string(),
                status: UnlockStatus::Ok.as_str().to_string(),
                region: String::new(),
                info: String::new(),
            })
        } else {
            Ok(UnlockItem {
                name: "Gemini".to_string(),
                status: UnlockStatus::No.as_str().to_string(),
                region: String::new(),
                info: format!("HTTP {}", response.status()),
            })
        }
    }
}

/// Get list of all supported platforms
pub fn get_supported_platforms() -> Vec<String> {
    platforms::all_platform_names().iter().map(|s| s.to_string()).collect()
}
