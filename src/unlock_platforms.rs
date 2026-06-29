/// Platform metadata registry for media unlock detection.
///
/// Each platform has:
/// - `name`: display name (matches detection function name)
/// - `catalog`: content categories (video, tv, music, anime, sports, gaming, ai)
/// - `regions`: geographic relevance (global, hk, tw, jp, kr, na, sa, eu, af, sea, oceania)
/// - `is_alias`: if true, this is an alternate name for another platform (deduped in listings)
pub struct PlatformMeta {
    pub name: &'static str,
    pub catalog: &'static [&'static str],
    pub regions: &'static [&'static str],
    pub is_alias: bool,
}

macro_rules! platform {
    ($name:expr, [$($cat:expr),*], [$($reg:expr),*]) => {
        PlatformMeta {
            name: $name,
            catalog: &[$($cat),*],
            regions: &[$($reg),*],
            is_alias: false,
        }
    };
}

macro_rules! platform_alias {
    ($name:expr, [$($cat:expr),*], [$($reg:expr),*]) => {
        PlatformMeta {
            name: $name,
            catalog: &[$($cat),*],
            regions: &[$($reg),*],
            is_alias: true,
        }
    };
}

/// All supported platforms with metadata.
/// Sorted by catalog, then alphabetically within each catalog.
pub static PLATFORMS: &[PlatformMeta] = &[
    // ── Video (Global) ──
    platform!("Netflix",            ["video"],         ["global"]),
    platform!("YouTube",            ["video"],         ["global"]),
    platform!("TikTok",             ["video"],         ["global"]),
    platform!("Amazon Prime Video", ["video"],         ["global"]),
    platform!("Disney+",            ["video"],         ["global"]),
    platform!("Hulu",               ["video"],         ["na"]),
    platform!("HBO Max",            ["video"],         ["na", "eu"]),
    platform!("Paramount+",        ["video"],         ["na"]),
    platform!("Peacock",            ["video"],         ["na"]),
    platform!("Apple TV+",          ["video"],         ["global"]),
    platform!("Discovery+",         ["video"],         ["na", "eu"]),
    platform!("Crunchyroll",        ["video", "anime"],["global"]),
    platform!("Funimation",         ["video", "anime"],["na"]),
    platform!("Dazn",               ["video", "sports"],["global"]),
    platform!("Tubi",               ["video"],         ["na"]),
    platform!("Pluto TV",           ["video"],         ["na"]),
    platform!("Roku Channel",       ["video"],         ["na"]),
    platform!("Plex",               ["video"],         ["global"]),

    // ── Video (Hong Kong) ──
    platform!("MyTVSuper",          ["video", "tv"],   ["hk"]),
    platform!("ViuTV",              ["video", "tv"],   ["hk"]),
    platform!("Hoy TV",             ["video", "tv"],   ["hk"]),
    platform!("TVBAnywhere",        ["video", "tv"],   ["hk"]),
    platform!("EncoreTVB",          ["video", "tv"],   ["hk"]),

    // ── Video (Taiwan) ──
    platform!("KKTV",               ["video", "tv"],   ["tw"]),
    platform!("LiTV",               ["video", "tv"],   ["tw"]),
    platform!("MyVideo",            ["video", "tv"],   ["tw"]),
    platform!("HamiVideo",          ["video", "tv"],   ["tw"]),
    platform!("FridayVideo",        ["video"],         ["tw"]),
    platform!("Catchplay",          ["video"],         ["tw", "sea"]),
    platform!("LineTV",             ["video"],         ["tw", "sea"]),

    // ── Video (Japan) ──
    platform!("U-NEXT",             ["video"],         ["jp"]),
    platform!("Hulu Japan",         ["video"],         ["jp"]),
    platform!("Lemino",             ["video"],         ["jp"]),
    platform!("TVer",               ["video", "tv"],   ["jp"]),
    platform!("FOD",                ["video", "tv"],   ["jp"]),
    platform!("Telasa",             ["video"],         ["jp"]),
    platform!("D Anime Store",      ["video", "anime"], ["jp"]),
    platform!("Abema",              ["video", "tv"],   ["jp"]),
    platform!("NHK+",               ["video", "tv"],   ["jp"]),
    platform!("Rakuten TV",         ["video"],         ["jp", "eu"]),

    // ── Video (Korea) ──
    platform!("Wavve",              ["video", "tv"],   ["kr"]),
    platform!("Tving",              ["video", "tv"],   ["kr"]),
    platform!("Coupang Play",       ["video"],         ["kr"]),
    platform!("Watcha",             ["video"],         ["kr"]),
    platform!("Naver TV",           ["video", "tv"],   ["kr"]),

    // ── Video (Southeast Asia) ──
    platform!("Viu",                ["video"],         ["sea"]),
    platform!("WeTV",               ["video"],         ["sea"]),
    platform!("iQiYi",              ["video"],         ["sea", "tw"]),
    platform!("BiliBili",           ["video", "anime"],["sea", "tw"]),
    platform!("MeWatch",            ["video", "tv"],   ["sea"]),
    platform!("TrueID",             ["video", "tv"],   ["sea"]),
    platform!("AIS Play",           ["video"],         ["sea"]),
    platform!("Hotstar",            ["video"],         ["sea"]),
    platform!("MX Player",          ["video"],         ["sea"]),

    // ── Video (South Asia) ──
    platform!("SonyLiv",            ["video"],         ["sa"]),
    platform!("JioCinema",          ["video"],         ["sa"]),
    platform!("Zee5",               ["video"],         ["sa"]),

    // ── Video (Europe) ──
    platform!("BBC iPlayer",        ["video", "tv"],   ["eu"]),
    platform!("ITVX",               ["video", "tv"],   ["eu"]),
    platform!("Channel 4",          ["video", "tv"],   ["eu"]),
    platform!("Sky Go",             ["video"],         ["eu"]),
    platform!("Sky Showtime",       ["video"],         ["eu"]),
    platform!("Canal+",             ["video"],         ["eu"]),
    platform!("Molotov",            ["video", "tv"],   ["eu"]),
    platform!("France TV",          ["video", "tv"],   ["eu"]),
    platform!("Rai Play",           ["video", "tv"],   ["eu"]),
    platform!("ZDF",                ["video", "tv"],   ["eu"]),
    platform!("Joyn",               ["video"],         ["eu"]),
    platform!("Viaplay",            ["video"],         ["eu"]),

    // ── Video (Oceania) ──
    platform!("Stan",               ["video"],         ["oceania"]),
    platform!("10 Play",            ["video", "tv"],   ["oceania"]),
    platform!("7Plus",              ["video", "tv"],   ["oceania"]),
    platform!("9Now",               ["video", "tv"],   ["oceania"]),
    platform!("ABC iView",          ["video", "tv"],   ["oceania"]),
    platform!("Neon",               ["video"],         ["oceania"]),
    platform!("ThreeNow",           ["video", "tv"],   ["oceania"]),
    platform!("DocPlay",            ["video"],         ["oceania"]),

    // ── Video (Africa) ──
    platform!("DSTV",               ["video"],         ["af"]),

    // ── TV (Global/Live) ──
    platform!("Sling TV",           ["tv"],            ["na"]),
    platform!("Fubo TV",            ["tv"],            ["na"]),
    platform!("Philo",              ["tv"],            ["na"]),
    platform!("DirecTV Stream",     ["tv"],            ["na"]),
    platform!("YouTube TV",         ["tv"],            ["na"]),

    // ── Music ──
    platform!("Spotify",            ["music"],         ["global"]),
    platform!("Apple Music",        ["music"],         ["global"]),
    platform!("YouTube Music",      ["music"],         ["global"]),
    platform!("Tidal",              ["music"],         ["global"]),
    platform!("Deezer",             ["music"],         ["eu", "global"]),
    platform!("Pandora",            ["music"],         ["na"]),
    platform!("SoundCloud",         ["music"],         ["global"]),
    platform!("Amazon Music",       ["music"],         ["global"]),
    platform!("Radiko",             ["music"],         ["jp"]),
    platform!("Karaoke@DAM",        ["music"],         ["jp"]),
    platform!("Music.jp",           ["music"],         ["jp"]),
    platform!("SOOP",               ["music"],         ["kr"]),

    // ── Anime ──
    platform!("Bahamut Anime",      ["anime"],         ["tw"]),
    platform!("AnimeFesta",         ["anime"],         ["jp"]),
    platform!("NicoNico",           ["anime"],         ["jp"]),
    platform!("Kancolle",           ["anime", "gaming"],["jp"]),
    platform!("Pretty Derby",       ["anime", "gaming"],["jp"]),
    platform!("PJSK",               ["anime", "gaming"],["jp"]),
    platform!("MGStage",            ["anime"],         ["jp"]),
    platform!("KOCOWA+",            ["anime"],         ["na", "kr"]),

    // ── Sports ──
    platform!("ESPN+",              ["sports"],        ["na"]),
    platform!("NFL+",               ["sports"],        ["na"]),
    platform!("NBA TV",             ["sports"],        ["global"]),
    platform!("Optus Sports",       ["sports"],        ["oceania"]),
    platform!("Kayo Sports",        ["sports"],        ["oceania"]),
    platform!("Spotv Now",          ["sports"],        ["kr"]),
    platform!("Setanta Sports",     ["sports"],        ["eu"]),

    // ── Gaming ──
    platform!("Steam",              ["gaming"],        ["global"]),
    platform!("Epic Games",         ["gaming"],        ["global"]),
    platform!("EA Play",            ["gaming"],        ["global"]),
    platform!("Xbox",               ["gaming"],        ["global"]),
    platform!("PlayStation",        ["gaming"],        ["global"]),
    platform!("Nintendo eShop",     ["gaming"],        ["global"]),
    platform!("GOG",                ["gaming"],        ["global"]),
    platform!("Roblox",             ["gaming"],        ["global"]),
    platform!("NowGG",              ["gaming"],        ["global"]),

    // ── AI ──
    platform!("ChatGPT",            ["ai"],            ["global"]),
    platform!("Claude",             ["ai"],            ["global"]),
    platform!("Copilot",            ["ai"],            ["global"]),
    platform!("Gemini",             ["ai"],            ["global"]),
    platform!("Perplexity",         ["ai"],            ["global"]),

    // ── Misc ──
    platform!("V2EX",               ["misc"],          ["global"]),

    // ── Additional Platforms (na_more) ──
    platform!("Acorn TV",           ["video"],         ["na", "eu", "oceania"]),
    platform!("BritBox",            ["video"],         ["na", "eu", "oceania"]),
    platform!("CBC Gem",            ["video"],         ["na"]),
    platform!("Channel 9",          ["video", "tv"],   ["oceania"]),
    platform!("CW TV",              ["video", "tv"],   ["na"]),
    platform!("FXNOW",              ["video", "tv"],   ["na"]),
    platform!("Shudder",            ["video"],         ["na"]),
    platform!("FOX",                ["video", "tv"],   ["na"]),
    platform!("TLC GO",             ["video", "tv"],   ["na"]),
    platform!("AMC+",               ["video"],         ["na", "oceania"]),
    platform!("Bing",               ["misc"],          ["global"]),
    platform!("Clip TV",            ["video"],         ["sea"]),
    platform!("Crave",              ["video"],         ["na"]),
    platform!("DMM",                ["video"],         ["jp"]),
    platform!("DMM TV",             ["video"],         ["jp"]),
    platform!("Google Play Store",  ["misc"],          ["global"]),
    platform!("J:COM On Demand",    ["video"],         ["jp"]),
    platform!("K+",                 ["video"],         ["sea"]),
    platform!("KBS",                ["video", "tv"],   ["kr"]),
    platform!("Maori TV",           ["video", "tv"],   ["oceania"]),
    platform!("Movistar Plus+",     ["video"],         ["eu"]),
    platform!("NBC TV",             ["video", "tv"],   ["na"]),
    platform!("Panda TV",           ["video"],         ["kr"]),
    platform!("Reddit",             ["misc"],          ["global"]),
    platform!("SBS on Demand",      ["video"],         ["oceania"]),
    platform!("Sky CH",             ["video"],         ["eu"]),
    platform!("Sky DE",             ["video"],         ["eu"]),
    platform!("Sooka",              ["video"],         ["sea"]),
    platform!("TataPlay",           ["video"],         ["sa"]),
    platform!("Wikipedia",          ["misc"],          ["global"]),

    // ── Remaining Platforms ──
    platform!("A&E TV",             ["video", "tv"],   ["na"]),
    platform!("4GTV",               ["video", "tv"],   ["tw"]),
    platform!("Amediateka",         ["video"],         ["eu"]),
    platform!("Channel 5",          ["video", "tv"],   ["eu"]),
    platform!("DirecTV GO",         ["video"],         ["sa"]),
    platform!("Discovery+ UK",      ["video"],         ["eu"]),
    platform!("ErogameScape",       ["anime"],         ["jp"]),
    platform!("Eurosport RO",       ["video", "sports"],["eu"]),
    platform!("Galaxy Play",        ["video"],         ["sea"]),
    platform!("MGM+",               ["video"],         ["na"]),
    platform!("Mora",               ["music"],         ["jp"]),
    platform!("NLZIET",             ["video", "tv"],   ["eu"]),
    platform!("NPO Start Plus",     ["video", "tv"],   ["eu"]),
    platform!("Ofiii",              ["video"],         ["tw"]),
    platform!("Rakuten Magazine",   ["misc"],          ["jp"]),
    platform!("Starz",              ["video"],         ["na"]),
    platform!("TNTSports",          ["video", "sports"],["eu"]),
    platform!("VideoLand",          ["video"],         ["eu"]),
    platform!("VideoMarket",        ["video"],         ["jp"]),
    platform!("Wowow",              ["video"],         ["jp"]),

    // ── Extras ──
    platform!("Netflix CDN",        ["video"],         ["global"]),
    platform!("YouTube CDN",        ["video"],         ["global"]),
    platform!("YouTube Premium",    ["video"],         ["global"]),
    platform!("Sky Go NZ",          ["video", "tv"],   ["oceania"]),
    platform!("Princess Connect Re:Dive Japan", ["anime", "gaming"], ["jp"]),

    // ── Aliases (server.yaml compatibility) ──
    platform_alias!("Spotify Registration", ["music"],       ["global"]),
    platform_alias!("Viu.TV",             ["video", "tv"],   ["hk"]),
    platform_alias!("Viu.com",            ["video"],         ["sea"]),
    platform_alias!("TVBAnywhere+",       ["video", "tv"],   ["hk"]),
    platform_alias!("Tata Play",          ["video"],         ["sa"]),
    platform_alias!("Pretty Derby Japan", ["anime", "gaming"],["jp"]),
    platform_alias!("Project Sekai: Colorful Stage", ["anime", "gaming"], ["jp"]),
    platform_alias!("Neon TV",            ["video"],         ["oceania"]),
    platform_alias!("Three Now",          ["video", "tv"],   ["oceania"]),
    platform_alias!("Doc Play",           ["video"],         ["oceania"]),
    platform_alias!("Hami Video",         ["video", "tv"],   ["tw"]),
    platform_alias!("CatchPlay+",         ["video"],         ["tw", "sea"]),
    platform_alias!("ParamountPlus",      ["video"],         ["na"]),
    platform_alias!("Peacock TV",         ["video"],         ["na"]),
    platform_alias!("Tubi TV",            ["video"],         ["na"]),
    platform_alias!("Bilibili Anime",     ["video", "anime"],["sea", "tw"]),
    platform_alias!("Wikipedia Editability", ["misc"],       ["global"]),
    platform_alias!("OpenAI ChatGPT",     ["ai"],            ["global"]),
    platform_alias!("Anthropic Claude",   ["ai"],            ["global"]),
    platform_alias!("Microsoft Copilot",  ["ai"],            ["global"]),
    platform_alias!("Google Gemini",      ["ai"],            ["global"]),
    platform_alias!("Max",                ["video"],         ["na", "eu"]),
    platform_alias!("Apple",              ["video"],         ["global"]),
    // ── Additional server.yaml aliases ──
    platform_alias!("FOD(Fuji TV)",       ["video", "tv"],   ["jp"]),
    platform_alias!("Friday Video",       ["video"],         ["tw"]),
    platform_alias!("Rakuten TV EU",      ["video"],         ["eu"]),
    platform_alias!("Rakuten TV JP",      ["video"],         ["jp"]),
    platform_alias!("SevenPlus",          ["video", "tv"],   ["oceania"]),
    platform_alias!("Sky Show Time",      ["video"],         ["eu"]),
    platform_alias!("Video Land",         ["video"],         ["eu"]),
];

/// Known catalog names in display order
pub const CATALOG_ORDER: &[&str] = &["video", "tv", "music", "anime", "sports", "gaming", "ai", "misc"];

/// Known region names in display order
pub const REGION_ORDER: &[&str] = &["global", "hk", "tw", "jp", "kr", "na", "sa", "eu", "af", "sea", "oceania"];

/// Calculate Levenshtein distance between two strings (for fuzzy matching)
fn levenshtein_distance(s1: &str, s2: &str) -> usize {
    let len1 = s1.len();
    let len2 = s2.len();
    let mut matrix = vec![vec![0; len2 + 1]; len1 + 1];

    for (i, row) in matrix.iter_mut().enumerate().take(len1 + 1) {
        row[0] = i;
    }
    for (j, val) in matrix[0].iter_mut().enumerate().take(len2 + 1) {
        *val = j;
    }

    let s1_bytes = s1.as_bytes();
    let s2_bytes = s2.as_bytes();

    for i in 1..=len1 {
        for j in 1..=len2 {
            let cost = if s1_bytes[i - 1] == s2_bytes[j - 1] { 0 } else { 1 };
            matrix[i][j] = (matrix[i - 1][j] + 1)
                .min(matrix[i][j - 1] + 1)
                .min(matrix[i - 1][j - 1] + cost);
        }
    }

    matrix[len1][len2]
}

/// Find similar platform names for suggestions (case-insensitive, max distance 3)
pub fn find_similar_platforms(name: &str) -> Vec<&'static str> {
    let name_lower = name.to_lowercase();
    let mut candidates: Vec<(&str, usize)> = PLATFORMS
        .iter()
        .map(|p| {
            let dist = levenshtein_distance(&name_lower, &p.name.to_lowercase());
            (p.name, dist)
        })
        .filter(|(_, dist)| *dist <= 3 && *dist > 0)
        .collect();

    candidates.sort_by_key(|(_, dist)| *dist);
    candidates.iter().take(3).map(|(name, _)| *name).collect()
}

/// Get all canonical platform names (excluding aliases)
pub fn all_platform_names() -> Vec<&'static str> {
    PLATFORMS.iter().filter(|p| !p.is_alias).map(|p| p.name).collect()
}

/// Get platform metadata by name (case-insensitive)
pub fn get_platform_meta(name: &str) -> Option<&'static PlatformMeta> {
    PLATFORMS.iter().find(|p| p.name.eq_ignore_ascii_case(name))
}

/// Filter platforms by catalog tag (excludes aliases)
pub fn platforms_by_catalog(catalog: &str) -> Vec<&'static PlatformMeta> {
    PLATFORMS.iter()
        .filter(|p| !p.is_alias && p.catalog.contains(&catalog))
        .collect()
}

/// Filter platforms by region tag (excludes aliases)
pub fn platforms_by_region(region: &str) -> Vec<&'static PlatformMeta> {
    PLATFORMS.iter()
        .filter(|p| !p.is_alias && p.regions.contains(&region))
        .collect()
}

/// Resolve platform group names to individual platform names.
/// Groups are: "all", catalog names (video, music, ...), region names (hk, na, ...).
/// Individual platform names are also accepted.
///
/// Returns (resolved_platforms, invalid_platforms) where invalid_platforms
/// contains names that don't match any known platform.
pub fn resolve_platform_groups(
    platforms: &[String],
    groups: &[String],
) -> (Vec<String>, Vec<String>) {
    use std::collections::HashSet;
    let mut result = HashSet::new();
    let mut invalid = Vec::new();

    for g in groups {
        let g_lower = g.to_lowercase();
        match g_lower.as_str() {
            "all" => {
                for name in all_platform_names() { result.insert(name.to_string()); }
            }
            cat if CATALOG_ORDER.contains(&cat) => {
                for p in platforms_by_catalog(cat) { result.insert(p.name.to_string()); }
            }
            reg if REGION_ORDER.contains(&reg) => {
                for p in platforms_by_region(reg) { result.insert(p.name.to_string()); }
            }
            _ => {
                invalid.push(g.clone());
            }
        }
    }

    for p in platforms {
        if let Some(meta) = get_platform_meta(p) {
            result.insert(meta.name.to_string());
        } else {
            invalid.push(p.clone());
        }
    }

    let mut sorted: Vec<String> = result.into_iter().collect();
    sorted.sort();
    (sorted, invalid)
}

/// Resolve platform group names to individual platform names (legacy API).
/// Invalid platform names are silently ignored.
pub fn resolve_platform_groups_compat(
    platforms: &[String],
    groups: &[String],
) -> Vec<String> {
    resolve_platform_groups(platforms, groups).0
}

/// Print all platforms grouped by catalog and region.
/// Used by `--list-platform` CLI flag.
pub fn print_platform_list() {
    const PER_LINE: usize = 6;
    // ANSI colors
    const YELLOW: &str = "\x1b[1;33m";
    const CYAN: &str = "\x1b[36m";
    const RESET: &str = "\x1b[0m";

    // ── All platforms (flat) ──
    println!("{}--- Supported Platforms（--platform）---{}", YELLOW, RESET);
    let names: Vec<&str> = all_platform_names();
    for (i, name) in names.iter().enumerate() {
        if i % PER_LINE == 0 { print!("  "); }
        print!("{}", name);
        if i + 1 < names.len() {
            print!("、");
            if (i + 1) % PER_LINE == 0 { println!(); }
        }
    }
    println!();

    // ── By Catalog ──
    println!();
    println!("{}--- By Catalog（--platform-group）---{}", YELLOW, RESET);
    for cat in CATALOG_ORDER {
        let items: Vec<&str> = platforms_by_catalog(cat).iter().map(|p| p.name).collect();
        if items.is_empty() { continue; }
        println!("^ {}{}{}", CYAN, cat, RESET);
        for (i, name) in items.iter().enumerate() {
            if i % PER_LINE == 0 { print!("  "); }
            print!("{}", name);
            if i + 1 < items.len() {
                print!("、");
                if (i + 1) % PER_LINE == 0 { println!(); }
            }
        }
        println!();
    }

    // ── By Region ──
    println!();
    println!("{}--- By Regions（--region）---{}", YELLOW, RESET);
    for reg in REGION_ORDER {
        let items: Vec<&str> = platforms_by_region(reg).iter().map(|p| p.name).collect();
        if items.is_empty() { continue; }
        println!("^ {}{}{}", CYAN, reg, RESET);
        for (i, name) in items.iter().enumerate() {
            if i % PER_LINE == 0 { print!("  "); }
            print!("{}", name);
            if i + 1 < items.len() {
                print!("、");
                if (i + 1) % PER_LINE == 0 { println!(); }
            }
        }
        println!();
    }
}
