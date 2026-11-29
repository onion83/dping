pub mod ai;
pub mod europe;
pub mod extras;
pub mod gaming;
pub mod helpers;
pub mod hk_tw;
pub mod japan;
pub mod korea;
pub mod misc;
pub mod music;
pub mod na_more;
pub mod oceania;
pub mod platforms;
pub mod remaining;
pub mod remaining_complex;
pub mod sea_sa;
pub mod sports;
pub mod tv;
pub mod video;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;

use dping::config::UnlockServerConfig;
use dping::proto::{UnlockContent, UnlockItem};

/// Status codes matching MediaUnlockTest Go implementation
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum UnlockStatus {
    Ok,
    NetworkError,
    Error,
    Restricted,
    No,
    Banned,
    Failed,
    Unexpected,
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

/// Media unlock checker
pub struct UnlockChecker {
    client: reqwest::Client,
    semaphore: Arc<Semaphore>,
    timeout: Duration,
}

impl UnlockChecker {
    pub fn new(config: &UnlockServerConfig) -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.timeout))
            .build()?;

        Ok(Self {
            client,
            semaphore: Arc::new(Semaphore::new(config.coroutine as usize)),
            timeout: Duration::from_secs(config.timeout),
        })
    }

    /// Dispatch to the correct platform detection function.
    /// Falls back to "no" + "Not implemented" for unknown platforms.
    async fn detect_platform(client: &reqwest::Client, name: &str) -> Result<UnlockItem> {
        let canonical = platforms::get_platform_meta(name)
            .map(|m| m.name)
            .unwrap_or(name);
        match canonical {
            // ── Video ──
            "Netflix" => video::check_netflix(client).await,
            "YouTube" => video::check_youtube(client).await,
            "TikTok" => video::check_tiktok(client).await,
            "Disney+" => video::check_disney_plus(client).await,
            "Amazon Prime Video" => video::check_prime_video(client).await,
            "Hulu" => video::check_hulu(client).await,
            "HBO Max" => video::check_hbo_go_asia(client).await,
            "Paramount+" => video::check_paramount_plus(client).await,
            "Peacock" => video::check_peacock(client).await,
            "Apple TV+" => video::check_apple_tv(client).await,
            "Discovery+" => video::check_discovery_plus(client).await,
            "Crunchyroll" => video::check_crunchyroll(client).await,
            "Funimation" => video::check_funimation(client).await,
            "Dazn" => video::check_dazn(client).await,
            "Tubi" => video::check_tubi(client).await,
            "Pluto TV" => video::check_pluto_tv(client).await,
            "Roku Channel" => video::check_roku_channel(client).await,
            "Plex" => video::check_plex(client).await,
            // ── TV ──
            "Sling TV" => tv::check_sling_tv(client).await,
            "Fubo TV" => tv::check_fubo_tv(client).await,
            "Philo" => tv::check_philo(client).await,
            "DirecTV Stream" => tv::check_directv_stream(client).await,
            "YouTube TV" => tv::check_youtube_tv(client).await,
            // ── AI ──
            "ChatGPT" => ai::check_chatgpt(client).await,
            "Claude" => ai::check_claude(client).await,
            "Copilot" => ai::check_copilot(client).await,
            "Gemini" => ai::check_gemini(client).await,
            "Perplexity" => ai::check_perplexity(client).await,
            "Poe" => ai::check_poe(client).await,
            "Mistral" => ai::check_mistral(client).await,
            "Grok" => ai::check_grok(client).await,
            "Coze" => ai::check_coze(client).await,
            "DeepSeek" => ai::check_deepseek(client).await,
            "Kimi" => ai::check_kimi(client).await,
            "Dola" => ai::check_dola(client).await,
            // ── Music ──
            "Spotify" => music::check_spotify(client).await,
            "Apple Music" => music::check_apple_music(client).await,
            "YouTube Music" => music::check_youtube_music(client).await,
            "Tidal" => music::check_tidal(client).await,
            "Deezer" => music::check_deezer(client).await,
            "Pandora" => music::check_pandora(client).await,
            "SoundCloud" => music::check_soundcloud(client).await,
            "Amazon Music" => music::check_amazon_music(client).await,
            // ── HK/TW ──
            "MyTVSuper" => hk_tw::check_mytv_super(client).await,
            "ViuTV" => hk_tw::check_viutv(client).await,
            "Hoy TV" => hk_tw::check_hoy_tv(client).await,
            "TVBAnywhere" => hk_tw::check_tvb_anywhere(client).await,
            "EncoreTVB" => hk_tw::check_encore_tvb(client).await,
            "KKTV" => hk_tw::check_kktv(client).await,
            "LiTV" => hk_tw::check_litv(client).await,
            "MyVideo" => hk_tw::check_myvideo(client).await,
            "HamiVideo" => hk_tw::check_hami_video(client).await,
            "FridayVideo" => hk_tw::check_friday_video(client).await,
            "Catchplay" => hk_tw::check_catchplay(client).await,
            "LineTV" => hk_tw::check_line_tv(client).await,
            "Bahamut Anime" => hk_tw::check_bahamut_anime(client).await,
            "BiliBili" => hk_tw::check_bilibili(client).await,
            "iQiYi" => hk_tw::check_iqiyi(client).await,
            "WeTV" => hk_tw::check_wetv(client).await,
            "Viu" => hk_tw::check_viu(client).await,
            // ── Japan ──
            "U-NEXT" => japan::check_unext(client).await,
            "Hulu Japan" => japan::check_hulu_japan(client).await,
            "Lemino" => japan::check_lemino(client).await,
            "TVer" => japan::check_tver(client).await,
            "FOD" => japan::check_fod(client).await,
            "Telasa" => japan::check_telasa(client).await,
            "D Anime Store" => japan::check_d_anime_store(client).await,
            "Abema" => japan::check_abema(client).await,
            "NHK+" => japan::check_nhk_plus(client).await,
            "Rakuten TV" => japan::check_rakuten_tv(client).await,
            "Radiko" => japan::check_radiko(client).await,
            "Karaoke@DAM" => japan::check_karaoke_dam(client).await,
            "Music.jp" => japan::check_music_jp(client).await,
            "NicoNico" => japan::check_niconico(client).await,
            "MGStage" => japan::check_mgstage(client).await,
            "AnimeFesta" => japan::check_animefesta(client).await,
            "Kancolle" => japan::check_kancolle(client).await,
            "Pretty Derby" => japan::check_pretty_derby(client).await,
            "PJSK" => japan::check_pjsk(client).await,
            // ── Korea ──
            "Wavve" => korea::check_wavve(client).await,
            "Tving" => korea::check_tving(client).await,
            "Coupang Play" => korea::check_coupang_play(client).await,
            "Watcha" => korea::check_watcha(client).await,
            "Naver TV" => korea::check_naver_tv(client).await,
            "SOOP" => korea::check_soop(client).await,
            "Spotv Now" => korea::check_spotv_now(client).await,
            "KOCOWA+" => korea::check_kocowa_plus(client).await,
            // ── Europe ──
            "BBC iPlayer" => europe::check_bbc_iplayer(client).await,
            "ITVX" => europe::check_itvx(client).await,
            "Channel 4" => europe::check_channel4(client).await,
            "Sky Go" => europe::check_sky_go(client).await,
            "Sky Showtime" => europe::check_sky_showtime(client).await,
            "Canal+" => europe::check_canal_plus(client).await,
            "Molotov" => europe::check_molotov(client).await,
            "France TV" => europe::check_france_tv(client).await,
            "Rai Play" => europe::check_rai_play(client).await,
            "ZDF" => europe::check_zdf(client).await,
            "Joyn" => europe::check_joyn(client).await,
            "Viaplay" => europe::check_viaplay(client).await,
            "Setanta Sports" => europe::check_setanta_sports(client).await,
            // ── Oceania ──
            "Stan" => oceania::check_stan(client).await,
            "10 Play" => oceania::check_10_play(client).await,
            "7Plus" => oceania::check_7plus(client).await,
            "9Now" => oceania::check_9now(client).await,
            "ABC iView" => oceania::check_abc_iview(client).await,
            "Neon" => oceania::check_neon(client).await,
            "ThreeNow" => oceania::check_three_now(client).await,
            "DocPlay" => oceania::check_docplay(client).await,
            // ── Sports ──
            "ESPN+" => sports::check_espn_plus(client).await,
            "NFL+" => sports::check_nfl_plus(client).await,
            "NBA TV" => sports::check_nba_tv(client).await,
            "Kayo Sports" => sports::check_kayo_sports(client).await,
            // ── Gaming ──
            "Steam" => gaming::check_steam(client).await,
            "Epic Games" => gaming::check_epic_games(client).await,
            "EA Play" => gaming::check_ea_play(client).await,
            "Xbox" => gaming::check_xbox(client).await,
            "PlayStation" => gaming::check_playstation(client).await,
            "Nintendo eShop" => gaming::check_nintendo_eshop(client).await,
            "GOG" => gaming::check_gog(client).await,
            "Roblox" => gaming::check_roblox(client).await,
            "NowGG" => gaming::check_nowgg(client).await,
            // ── SEA/SA/Africa ──
            "MeWatch" => sea_sa::check_mewatch(client).await,
            "TrueID" => sea_sa::check_trueid(client).await,
            "AIS Play" => sea_sa::check_ais_play(client).await,
            "Hotstar" => sea_sa::check_hotstar(client).await,
            "MX Player" => sea_sa::check_mx_player(client).await,
            "SonyLiv" => sea_sa::check_sonyliv(client).await,
            "JioCinema" => sea_sa::check_jiocinema(client).await,
            "Zee5" => sea_sa::check_zee5(client).await,
            "DSTV" => sea_sa::check_dstv(client).await,
            // ── Misc ──
            "V2EX" => misc::check_v2ex(client).await,
            "X" => misc::check_x(client).await,
            // ── NA More ──
            "Acorn TV" => na_more::check_acorn_tv(client).await,
            "BritBox" => na_more::check_britbox(client).await,
            "CBC Gem" => na_more::check_cbc_gem(client).await,
            "Channel 9" => na_more::check_channel9(client).await,
            "CW TV" => na_more::check_cw_tv(client).await,
            "FXNOW" => na_more::check_fxnow(client).await,
            "Shudder" => na_more::check_shudder(client).await,
            "FOX" => na_more::check_fox(client).await,
            "TLC GO" => na_more::check_tlc_go(client).await,
            "AMC+" => na_more::check_amc_plus(client).await,
            "Bing" => na_more::check_bing(client).await,
            "Crave" => na_more::check_crave(client).await,
            "DMM" => na_more::check_dmm(client).await,
            "Google Play Store" => na_more::check_google_play_store(client).await,
            "J:COM On Demand" => na_more::check_j_com_on_demand(client).await,
            "K+" => na_more::check_k_plus(client).await,
            "KBS" => na_more::check_kbs(client).await,
            "Maori TV" => na_more::check_maori_tv(client).await,
            "Movistar Plus+" => na_more::check_movistar_plus(client).await,
            "NBC TV" => na_more::check_nbc_tv(client).await,
            "Panda TV" => na_more::check_panda_tv(client).await,
            "Reddit" => na_more::check_reddit(client).await,
            "SBS on Demand" => na_more::check_sbs_on_demand(client).await,
            "Sky CH" => na_more::check_sky_ch(client).await,
            "Sky DE" => na_more::check_sky_de(client).await,
            "Sooka" => na_more::check_sooka(client).await,
            "TataPlay" => na_more::check_tata_play(client).await,
            "Wikipedia" => na_more::check_wikipedia(client).await,
            // ── Remaining ──
            "Amediateka" => remaining::check_amediateka(client).await,
            "DirecTV GO" => remaining::check_directv_go(client).await,
            "Ofiii" => remaining::check_ofiii(client).await,
            "Rakuten Magazine" => remaining::check_rakuten_magazine(client).await,
            "Galaxy Play" => remaining::check_galaxy_play(client).await,
            "ErogameScape" => remaining::check_erogamescape(client).await,
            "4GTV" => remaining::check_4gtv(client).await,
            "Channel 5" => remaining::check_channel5(client).await,
            "NLZIET" => remaining::check_nlziet(client).await,
            "TNTSports" => remaining::check_tntsports(client).await,
            "VideoLand" => remaining::check_videoland(client).await,
            "Wowow" => remaining::check_wowow(client).await,
            "VideoMarket" => remaining::check_video_market(client).await,
            // ── Remaining Complex ──
            "Starz" => remaining_complex::check_starz(client).await,
            "MGM+" => remaining_complex::check_mgm_plus(client).await,
            "Eurosport RO" => remaining_complex::check_eurosport_ro(client).await,
            "Mora" => remaining_complex::check_mora(client).await,
            "NPO Start Plus" => remaining_complex::check_npo_start_plus(client).await,
            "Discovery+ UK" => remaining_complex::check_discovery_plus_uk(client).await,
            "A&E TV" => remaining_complex::check_aetv(client).await,
            // ── Extras ──
            "Netflix CDN" => extras::check_netflix_cdn(client).await,
            "YouTube CDN" => extras::check_youtube_cdn(client).await,
            "YouTube Premium" => extras::check_youtube_premium(client).await,
            "Sky Go NZ" => extras::check_sky_go_nz(client).await,
            "Princess Connect Re:Dive Japan" => extras::check_princess_connect_jp(client).await,
            // ── Aliases (server.yaml compatibility) ──
            // get_platform_meta does case-insensitive lookup, so case variants
            // like "encoreTVB", "Niconico", "Youtube CDN", "Youtube Premium"
            // are handled by the canonical match arms above.
            "Spotify Registration" => music::check_spotify(client).await,
            "Viu.TV" => hk_tw::check_viutv(client).await,
            "Viu.com" => hk_tw::check_viu(client).await,
            "TVBAnywhere+" => hk_tw::check_tvb_anywhere(client).await,
            "Tata Play" => na_more::check_tata_play(client).await,
            "Pretty Derby Japan" => japan::check_pretty_derby(client).await,
            "Project Sekai: Colorful Stage" => japan::check_pjsk(client).await,
            "Neon TV" => oceania::check_neon(client).await,
            "Three Now" => oceania::check_three_now(client).await,
            "Doc Play" => oceania::check_docplay(client).await,
            "Hami Video" => hk_tw::check_hami_video(client).await,
            "CatchPlay+" => hk_tw::check_catchplay(client).await,
            "ParamountPlus" => video::check_paramount_plus(client).await,
            "Peacock TV" => video::check_peacock(client).await,
            "Tubi TV" => video::check_tubi(client).await,
            "Bilibili Anime" => hk_tw::check_bilibili(client).await,
            "Wikipedia Editability" => na_more::check_wikipedia(client).await,
            "OpenAI ChatGPT" => ai::check_chatgpt(client).await,
            "Anthropic Claude" => ai::check_claude(client).await,
            "Microsoft Copilot" => ai::check_copilot(client).await,
            "Google Gemini" => ai::check_gemini(client).await,
            "Max" => na_more::check_max(client).await,
            "Apple" => video::check_apple_tv(client).await,
            "FOD(Fuji TV)" => japan::check_fod(client).await,
            "Friday Video" => hk_tw::check_friday_video(client).await,
            "Rakuten TV EU" => japan::check_rakuten_tv(client).await,
            "Rakuten TV JP" => japan::check_rakuten_tv(client).await,
            "SevenPlus" => oceania::check_7plus(client).await,
            "Sky Show Time" => europe::check_sky_showtime(client).await,
            "Video Land" => remaining::check_videoland(client).await,
            // ── Fallback ──
            other => Ok(helpers::item(
                other,
                UnlockStatus::No,
                "",
                "Not implemented",
            )),
        }
    }

    pub async fn check_platforms(&self, platform_names: &[String]) -> Result<UnlockContent> {
        let start = Instant::now();
        let mut tasks = Vec::new();

        for name in platform_names {
            if platforms::get_platform_meta(name).is_some() {
                let client = self.client.clone();
                let platform_name = name.clone();
                let semaphore = self.semaphore.clone();
                let timeout = self.timeout;

                tasks.push(tokio::spawn(async move {
                    let _permit = match semaphore.acquire_owned().await {
                        Ok(p) => p,
                        Err(_) => {
                            return UnlockItem {
                                name: platform_name,
                                status: "error".into(),
                                region: String::new(),
                                info: "semaphore closed".into(),
                            }
                        }
                    };
                    let result = tokio::time::timeout(
                        timeout,
                        Self::detect_platform(&client, &platform_name),
                    )
                    .await;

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
        let error_count = items
            .iter()
            .filter(|i| i.status == "error" || i.status == "network_error" || i.status == "failed")
            .count() as u32;

        Ok(UnlockContent {
            items,
            duration_ms,
            total,
            ok_count,
            no_count,
            error_count,
        })
    }
}

/// Get list of all supported platforms
pub fn get_supported_platforms() -> Vec<String> {
    platforms::all_platform_names()
        .iter()
        .map(|s| s.to_string())
        .collect()
}
