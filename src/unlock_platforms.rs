/// Platform metadata registry for media unlock detection.
///
/// Each platform has:
/// - `name`: display name (matches detection function name)
/// - `catalog`: content categories (video, tv, music, anime, sports, gaming, ai)
/// - `regions`: geographic relevance (global, hk, tw, jp, kr, na, sa, eu, af, sea, oceania)
pub struct PlatformMeta {
    pub name: &'static str,
    pub catalog: &'static [&'static str],
    pub regions: &'static [&'static str],
}

macro_rules! platform {
    ($name:expr, [$($cat:expr),*], [$($reg:expr),*]) => {
        PlatformMeta {
            name: $name,
            catalog: &[$($cat),*],
            regions: &[$($reg),*],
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
];

/// Known catalog names in display order
pub const CATALOG_ORDER: &[&str] = &["video", "tv", "music", "anime", "sports", "gaming", "ai"];

/// Known region names in display order
pub const REGION_ORDER: &[&str] = &["global", "hk", "tw", "jp", "kr", "na", "sa", "eu", "af", "sea", "oceania"];

/// Get all platform names
pub fn all_platform_names() -> Vec<&'static str> {
    PLATFORMS.iter().map(|p| p.name).collect()
}

/// Get platform metadata by name (case-insensitive)
pub fn get_platform_meta(name: &str) -> Option<&'static PlatformMeta> {
    PLATFORMS.iter().find(|p| p.name.eq_ignore_ascii_case(name))
}

/// Filter platforms by catalog tag
pub fn platforms_by_catalog(catalog: &str) -> Vec<&'static PlatformMeta> {
    PLATFORMS.iter()
        .filter(|p| p.catalog.contains(&catalog))
        .collect()
}

/// Filter platforms by region tag
pub fn platforms_by_region(region: &str) -> Vec<&'static PlatformMeta> {
    PLATFORMS.iter()
        .filter(|p| p.regions.contains(&region))
        .collect()
}

/// Resolve platform group names to individual platform names.
/// Groups are: "all", catalog names (video, music, ...), region names (hk, na, ...).
/// Individual platform names are also accepted.
pub fn resolve_platform_groups(
    platforms: &[String],
    groups: &[String],
) -> Vec<String> {
    use std::collections::HashSet;
    let mut result = HashSet::new();

    for g in groups {
        let g_lower = g.to_lowercase();
        match g_lower.as_str() {
            "all" => {
                for p in PLATFORMS { result.insert(p.name.to_string()); }
            }
            cat if CATALOG_ORDER.contains(&cat) => {
                for p in platforms_by_catalog(cat) { result.insert(p.name.to_string()); }
            }
            reg if REGION_ORDER.contains(&reg) => {
                for p in platforms_by_region(reg) { result.insert(p.name.to_string()); }
            }
            _ => {} // unknown group, ignore
        }
    }

    for p in platforms {
        if let Some(meta) = get_platform_meta(p) {
            result.insert(meta.name.to_string());
        } else {
            result.insert(p.clone());
        }
    }

    result.into_iter().collect()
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
