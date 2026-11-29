# Unlock Check Platforms

本文档说明媒体解锁检测功能的平台、平台组、区域组关系及程序用法。

## 上游版本

本功能基于 [MediaUnlockTest](https://github.com/Molly-2/MediaUnlockTest) Go 项目移植为纯 Rust 实现。

| 项目 | 值 |
|------|-----|
| 仓库路径 | `vendor/MediaUnlockTest` |
| 上游版本 | `v1.9.7` |
| Git Commit | `2ddb3e53104100a8457282ad7d7506b0a72bcd3f` |
| 同步日期 | 2026-07-20 |

> **更新方法**：`cd vendor/MediaUnlockTest && git pull`，然后 `git log --oneline <旧commit>..HEAD` 查看增量变更，对照更新 Rust 实现。

## 许可证与上游授权

dping 的项目许可证为 [MIT](../LICENSE)，共享库、Server 与 CLI 的 Cargo 元数据均声明为 MIT。该声明不替代第三方代码的许可证或授权，也不表示所有上游来源均已完成授权核验。

本模块的移植来源与版本见上表。截至 2026-11-30，本地 `vendor/MediaUnlockTest` 副本的根目录未找到独立 LICENSE 或 COPYING 文件，因此尚未确认所用上游版本的具体许可条款。此记录不等于断言上游没有授权；仍需核实对应提交的许可证、文件内声明或维护者的明确授权。

正式对外分发前，应确认移植代码的授权范围与 MIT 的兼容性，并按适用条款保留上游版权和许可声明。Rust 重写或语言移植本身不能作为免除上游授权要求的依据。

## 概念说明

### 平台 (Platform)
每个平台代表一个可检测的媒体服务，如 Netflix、YouTube 等。平台有两种类型：
- **主平台**：独立的检测目标（如 `Netflix`、`YouTube`）
- **别名**：主平台的替代名称，用于兼容性（如 `Apple` 是 `Apple TV+` 的别名）

### 平台组 (Catalog)
平台按内容类型分组，一个平台可以属于**多个**平台组。

| 平台组 | 说明 | 示例平台 |
|--------|------|----------|
| `video` | 视频流媒体 | Netflix, YouTube, Disney+ |
| `tv` | 电视直播 | Sling TV, Fubo TV, YouTube TV |
| `music` | 音乐流媒体 | Spotify, Apple Music, Tidal |
| `anime` | 动漫平台 | Crunchyroll, Funimation, Bahamut Anime |
| `sports` | 体育直播 | ESPN+, NBA TV, Dazn |
| `gaming` | 游戏平台 | Steam, Epic Games, PlayStation |
| `ai` | AI 服务 | ChatGPT, Claude, Copilot, Gemini, Perplexity, Poe, Mistral, Grok, Coze, DeepSeek, Kimi, Dola |
| `misc` | 其他 | V2EX, Wikipedia, Reddit |

**示例**：
- `Crunchyroll` 属于 `video` 和 `anime` 两个平台组
- `Dazn` 属于 `video` 和 `sports` 两个平台组

### 区域组 (Region)
平台按地理区域分组，一个平台可以属于**多个**区域组。

| 区域组 | 说明 | 示例平台 |
|--------|------|----------|
| `global` | 全球性平台 | Netflix, YouTube, Spotify |
| `hk` | 香港 | MyTVSuper, ViuTV, Hoy TV |
| `tw` | 台湾 | KKTV, LiTV, Bahamut Anime |
| `jp` | 日本 | U-NEXT, Hulu Japan, NicoNico |
| `kr` | 韩国 | Wavve, Tving, Coupang Play |
| `na` | 北美 | Hulu, HBO Max, ESPN+ |
| `sa` | 南美 | SonyLiv, JioCinema, Zee5 |
| `eu` | 欧洲 | BBC iPlayer, ITVX, Canal+ |
| `af` | 非洲 | DSTV |
| `sea` | 东南亚 | Viu, WeTV, iQiYi |
| `oceania` | 大洋洲 | Stan, 10 Play, 7Plus |

**示例**：
- `HBO Max` 属于 `na` 和 `eu` 两个区域组
- `Crunchyroll` 属于 `global` 区域组

## 检测结果展示

按平台与节点交叉展示检测状态及识别到的地区，便于比较不同线路的服务可用性。图例区分可用、不可用、封禁、受限、错误与未知；错误或未知不能直接当作区域封锁结论，结果仅代表当次检测。

![Unlock 多节点平台可用性与地区对照](screenshot/dping-cli_unlock.png)

## 程序用法

### CLI 命令

```bash
# 检测单个平台
dping-cli unlock --platform Netflix

# 检测多个平台（逗号分隔）
dping-cli unlock --platform Netflix,YouTube,TikTok

# 按平台组检测
dping-cli unlock --platform-group video

# 按区域检测
dping-cli unlock --region na

# 组合使用（平台组 + 区域）
dping-cli unlock --platform-group anime --region jp

# 检测所有平台
dping-cli unlock --platform all

# 列出所有支持的平台
dping-cli unlock --list-platform

# 自定义并发数和超时
dping-cli unlock --platform Netflix --coroutine 10 --timeout 5
```

### API 端点

**GET 请求**：
```
GET /unlock?platforms=Netflix,TikTok&coroutine=5&timeout=10
```

**POST 请求**（支持加密）：
```json
POST /unlock
{
  "platforms": "Netflix,TikTok",
  "coroutine": "5",
  "timeout": "10"
}
```

**参数说明**：
- `platforms`：平台名称，逗号分隔
- `platform-groups`：平台组名称，逗号分隔
- `regions`：区域组名称，逗号分隔
- `coroutine`：并发数（默认 10）
- `timeout`：超时时间，秒（默认 10）

### 响应状态码
- `ok`：解锁成功
- `no`：不支持
- `banned`：被封禁
- `restricted`：受限
- `error`：检测错误
- `failed`：检测失败
- `unexpected`：意外响应

## 支持的平台列表

### 按平台组分类

#### video（视频流媒体）
Netflix, YouTube, TikTok, Amazon Prime Video, Disney+, Hulu, HBO Max, Paramount+, Peacock, Apple TV+, Discovery+, Crunchyroll, Funimation, Dazn, Tubi, Pluto TV, Roku Channel, Plex, MyTVSuper, ViuTV, Hoy TV, TVBAnywhere, EncoreTVB, KKTV, LiTV, MyVideo, HamiVideo, FridayVideo, Catchplay, LineTV, U-NEXT, Hulu Japan, Lemino, TVer, FOD, Telasa, D Anime Store, Abema, NHK+, Rakuten TV, Wavve, Tving, Coupang Play, Watcha, Naver TV, Viu, WeTV, iQiYi, BiliBili, MeWatch, TrueID, AIS Play, Hotstar, MX Player, SonyLiv, JioCinema, Zee5, BBC iPlayer, ITVX, Channel 4, Sky Go, Sky Showtime, Canal+, Molotov, France TV, Rai Play, ZDF, Joyn, Viaplay, Stan, 10 Play, 7Plus, 9Now, ABC iView, Neon, ThreeNow, DocPlay, DSTV, Acorn TV, BritBox, CBC Gem, Channel 9, CW TV, FXNOW, Shudder, FOX, TLC GO, AMC+, Clip TV, Crave, DMM, DMM TV, J:COM On Demand, K+, KBS, Maori TV, Movistar Plus+, NBC TV, Panda TV, SBS on Demand, Sky CH, Sky DE, Sooka, TataPlay, A&E TV, 4GTV, Amediateka, Channel 5, DirecTV GO, Discovery+ UK, ErogameScape, Eurosport RO, Galaxy Play, MGM+, Mora, NLZIET, NPO Start Plus, Ofiii, Starz, TNTSports, VideoLand, VideoMarket, Wowow, Netflix CDN, YouTube CDN, YouTube Premium, Sky Go NZ

#### tv（电视直播）
MyTVSuper, ViuTV, Hoy TV, TVBAnywhere, EncoreTVB, KKTV, LiTV, MyVideo, HamiVideo, TVer, FOD, Abema, NHK+, Wavve, Tving, Naver TV, MeWatch, TrueID, Sling TV, Fubo TV, Philo, DirecTV Stream, YouTube TV, 10 Play, 7Plus, 9Now, ABC iView, ThreeNow, Channel 9, CW TV, FXNOW, FOX, TLC GO, KBS, Maori TV, NBC TV, A&E TV, 4GTV, Channel 5, NLZIET, NPO Start Plus, Sky Go NZ, BBC iPlayer, ITVX, Channel 4, Canal+, Molotov, France TV, Rai Play, ZDF

#### music（音乐流媒体）
Spotify, Apple Music, YouTube Music, Tidal, Deezer, Pandora, SoundCloud, Amazon Music, Radiko, Karaoke@DAM, Music.jp, SOOP, Mora

#### anime（动漫平台）
Crunchyroll, Funimation, Bahamut Anime, AnimeFesta, NicoNico, Kancolle, Pretty Derby, PJSK, MGStage, KOCOWA+, BiliBili, iQiYi, D Anime Store, ErogameScape, Princess Connect Re:Dive Japan

#### sports（体育直播）
Dazn, ESPN+, NFL+, NBA TV, Kayo Sports, Spotv Now, Setanta Sports, Eurosport RO, TNTSports

#### gaming（游戏平台）
Steam, Epic Games, EA Play, Xbox, PlayStation, Nintendo eShop, GOG, Roblox, NowGG, Kancolle, Pretty Derby, PJSK, Princess Connect Re:Dive Japan

#### ai（AI 服务）
ChatGPT, Claude, Copilot, Gemini, Perplexity, Poe, Mistral, Grok, Coze, DeepSeek, Kimi, Dola

#### misc（其他）
V2EX, Bing, Google Play Store, Reddit, Wikipedia, Rakuten Magazine

### 按区域组分类

#### global（全球性平台）
Netflix, YouTube, TikTok, Amazon Prime Video, Disney+, Apple TV+, Plex, Spotify, Apple Music, YouTube Music, Tidal, Deezer, SoundCloud, Amazon Music, NBA TV, Steam, Epic Games, EA Play, Xbox, PlayStation, Nintendo eShop, GOG, Roblox, NowGG, ChatGPT, Claude, Copilot, Gemini, Perplexity, Poe, Mistral, Grok, Coze, DeepSeek, Kimi, Dola, X, V2EX, Netflix CDN, YouTube CDN, YouTube Premium, Bing, Google Play Store, Reddit, Wikipedia, Rakuten Magazine

#### hk（香港）
MyTVSuper, ViuTV, Hoy TV, TVBAnywhere, EncoreTVB

#### tw（台湾）
KKTV, LiTV, MyVideo, HamiVideo, FridayVideo, Catchplay, LineTV, Bahamut Anime, 4GTV, Ofiii, iQiYi, BiliBili

#### jp（日本）
U-NEXT, Hulu Japan, Lemino, TVer, FOD, Telasa, D Anime Store, Abema, NHK+, Rakuten TV, AnimeFesta, NicoNico, Kancolle, Pretty Derby, PJSK, MGStage, Radiko, Karaoke@DAM, Music.jp, DMM, ErogameScape, J:COM On Demand, Mora, Rakuten Magazine, VideoMarket, Wowow, Princess Connect Re:Dive Japan

#### kr（韩国）
Wavve, Tving, Coupang Play, Watcha, Naver TV, SOOP, Spotv Now, KBS, Panda TV, KOCOWA+

#### na（北美）
Hulu, HBO Max, Paramount+, Peacock, Discovery+, Funimation, Tubi, Pluto TV, Roku Channel, Sling TV, Fubo TV, Philo, DirecTV Stream, YouTube TV, Pandora, ESPN+, NFL+, Acorn TV, BritBox, CBC Gem, CW TV, FXNOW, Shudder, FOX, TLC GO, AMC+, Crave, MGM+, NBC TV, Starz, A&E TV, DirecTV Stream, Discovery+, EncoreTVB, Hotstar, KOCOWA+, SonyLiv, Viaplay, ParamountPlus, Peacock TV, Tubi TV, Philo, Pluto TV, Shudder, Sling TV, Starz, TLC GO

#### sa（南美）
SonyLiv, JioCinema, Zee5, DirecTV GO, TataPlay

#### eu（欧洲）
BBC iPlayer, ITVX, Channel 4, Sky Go, Sky Showtime, Canal+, Molotov, France TV, Rai Play, ZDF, Joyn, Viaplay, Deezer, HBO Max, Discovery+, Rakuten TV, Setanta Sports, Eurosport RO, TNTSports, Acorn TV, BritBox, Amediateka, Channel 5, Discovery+ UK, Movistar Plus+, NLZIET, NPO Start Plus, Sky CH, Sky DE, Video Land, VideoLand

#### af（非洲）
DSTV

#### sea（东南亚）
Viu, WeTV, iQiYi, BiliBili, MeWatch, TrueID, AIS Play, Hotstar, MX Player, Catchplay, LineTV, Galaxy Play, K+, Sooka, SonyLiv, Zee5

#### oceania（大洋洲）
Stan, 10 Play, 7Plus, 9Now, ABC iView, Neon, ThreeNow, DocPlay, Kayo Sports, Acorn TV, BritBox, AMC+, Channel 9, Maori TV, SBS on Demand, Sky Go NZ, Neon TV, Three Now, Doc Play, SevenPlus, KOCOWA+, ParamountPlus, SonyLiv

### 所有平台（按字母顺序）

**主平台**（186个）：
10 Play, 4GTV, 7Plus, 9Now, A&E TV, ABC iView, Abema, Acorn TV, AIS Play, Amazon Music, Amazon Prime Video, AMC+, Amediateka, AnimeFesta, Apple TV+, Apple Music, Bahamut Anime, BBC iPlayer, BiliBili, Bing, BritBox, Canal+, Catchplay, CBC Gem, Channel 4, Channel 5, Channel 9, ChatGPT, Claude, Copilot, Coupang Play, Coze, Crave, Crunchyroll, CW TV, D Anime Store, Dazn, DeepSeek, Deezer, DirecTV GO, DirecTV Stream, Discovery+, Discovery+ UK, Disney+, DMM, Dola, DocPlay, DSTV, EA Play, EncoreTVB, Epic Games, ErogameScape, ESPN+, Eurosport RO, FOX, France TV, FridayVideo, Fubo TV, FOD, FXNOW, Funimation, Galaxy Play, Gemini, GOG, Google Play Store, Grok, HamiVideo, HBO Max, Hotstar, Hoy TV, Hulu, Hulu Japan, ITVX, iQiYi, JioCinema, J:COM On Demand, Joyn, K+, Kancolle, Karaoke@DAM, Kayo Sports, KBS, Kimi, KKTV, KOCOWA+, Lemino, LiTV, LineTV, Maori TV, Max, MeWatch, MGM+, MGStage, Mistral, Molotov, Mora, Movistar Plus+, Music.jp, MX Player, MyTVSuper, MyVideo, NBA TV, NBC TV, Neon, Netflix, Netflix CDN, NFL+, NHK+, NicoNico, Nintendo eShop, NLZIET, NPO Start Plus, NowGG, Ofiii, Pandora, Paramount+, Panda TV, Peacock, Perplexity, Philo, Poe, PlayStation, Pluto TV, Plex, Pretty Derby, PJSK, Princess Connect Re:Dive Japan, Radiko, Rai Play, Rakuten Magazine, Rakuten TV, Reddit, Roku Channel, SBS on Demand, Setanta Sports, Shudder, Sky CH, Sky DE, Sky Go, Sky Go NZ, Sky Showtime, Sling TV, Sooka, SOOP, SonyLiv, SoundCloud, Spotify, Spotv Now, Stan, Starz, Steam, TataPlay, Telasa, ThreeNow, Tidal, TikTok, TLC GO, TNTSports, TrueID, Tubi, Tving, TVBAnywhere, TVer, U-NEXT, Viaplay, Viu, ViuTV, V2EX, VideoLand, VideoMarket, Watcha, Wavve, WeTV, Wikipedia, Wowow, X, Xbox, YouTube, YouTube CDN, YouTube Music, YouTube Premium, YouTube TV, ZDF, Zee5

**别名**（43个）：
Spotify Registration, Viu.TV, Viu.com, TVBAnywhere+, Tata Play, Pretty Derby Japan, Project Sekai: Colorful Stage, Neon TV, Three Now, Doc Play, Hami Video, CatchPlay+, ParamountPlus, Peacock TV, Tubi TV, Bilibili Anime, Wikipedia Editability, OpenAI ChatGPT, Anthropic Claude, Microsoft Copilot, Google Gemini, OpenAI Perplexity, x.AI Grok, ByteDance Coze, Quora Poe, Mistral AI, Moonshot Kimi, Dola AI, DeepSeek AI, Twitter, Max, Apple, FOD(Fuji TV), Friday Video, Rakuten TV EU, Rakuten TV JP, SevenPlus, Sky Show Time, Video Land

## 数据来源

本文档数据来自 `src/unlock_platforms.rs` 中的 `PLATFORMS` 静态数组，与代码保持同步。

**注意**：`examples/server.yaml` 中的 `support-list` 部分已删除，以本文档为准。