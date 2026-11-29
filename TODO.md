# dping TODO

> 2026-11-30：以下为历史阶段清单，不作为当前版本验收报告。使用说明见 README，发布迁移见 docs/RELEASE_NOTES.md；发布前仍需处理许可证、示例脱敏与干净构建验证。

## Phase 1: Core Infrastructure ✅
- [x] Cargo workspace setup (dping lib + dping-server + dping-cli)
- [x] Protocol types (ApiResponse, ProbeContent, PingContent, etc.)
- [x] Configuration system (YAML + clap, factory pattern, CLI > config > defaults)
- [x] Statistics engine (percentile, jitter, stddev, loss calculation)
- [x] Environment self-check (OS, kernel, CPU, memory, virtualization, mtr detection)
- [x] Basic CLI scaffolding for dping-server and dping-cli

## Phase 2: Probe Server Core ✅
- [x] HTTP server framework (axum, multi-port binding, dual-stack IPv4/IPv6)
- [x] Common API response builder (hostname, WAN/LAN IP detection)
- [x] Request router (/probe?type=ping&target=...)

## Phase 3: Probe Implementations (Server-side) ✅
- [x] ICMP ping probe — native ICMP via surge-ping (IPv4/IPv6, requires root/CAP_NET_RAW)
- [x] ICMP ping probe — system ping command fallback (portable, no root)
- [x] TCP ping probe — full handshake mode (TcpStream::connect_timeout)
- [x] HTTP ping probe (reqwest, first-byte/TTFB timing, URL priority)
- [x] HTTP check probe (status code, headers, body snippet)
- [x] DNS probe (hickory-resolver, A/AAAA/CNAME/MX/TXT/NS/SOA/SRV/CAA/HTTPS/SVCB/PTR/ANY)
- [x] MTR probe (capture mtr -j output)
- [x] SSL info probe (rustls + x509-parser certificate extraction)

## Phase 4: Speedtest Server ✅
- [x] TCP speedtest server (tokio, multi-connection, data streaming)
- [x] UDP speedtest server
- [x] Socket tuning (nodelay, reuseport, buffer sizes)
- [x] TCP 控制帧协议（magic + type + payload）
- [x] UDP 控制包协议（PROG/RESULT/DONE 文本协议）
- [x] SocketTweak 配置（packet_size、buffer_size、tcp_nodelay）

## Phase 5: Client ✅
- [x] HTTP client (reqwest, multi-endpoint parallel/sequential)
- [x] TUI/CLI display (formatted text output per probe type)
- [x] Speedtest client (TCP/UDP, Mbps calculation)
- [x] Result formatting per probe type
- [x] Speedtest download/upload 流程实现
- [x] Speedtest 进度条和结果 TUI 显示

## Phase 6: Polish (TODO)
- [x] API tests (Hurl-based, 9 test files, 57+ assertions)
- [ ] Integration tests (end-to-end with mock server)
- [ ] Docker container (Alpine)
- [x] README + usage docs（2026-11-30 更新公开预览说明）
- [ ] NAT test placeholder (stub only)
- [ ] Environment check stderr output separation

## Phase 9: iperf3 Server Integration ✅
- [x] iperf3 binary packaging (include_bytes! + cfg target_os/arch)
- [x] Runtime extraction to temp directory (versioned path)
- [x] Configuration system (Iperf3Config, port list)
- [x] Port availability check
- [x] Subprocess management (Iperf3Manager)
- [x] Platform support detection (is_iperf3_supported)
- [x] Configuration examples (server.yaml)
- [x] Documentation (HISTORY.md, PLAN_CURRENT.md)

## Phase 7: Code Review Fixes ✅
- [x] P0: SSL 证书解析假数据 → x509-parser
- [x] P0: DNS CNAME 未提取 → generic RecordType lookup
- [x] P1: 多 IP/接口绑定 + 源进源出 (dual-stack)
- [x] P1: TUI 横向表格 (ratatui)
- [x] P1: localdns 参数支持
- [x] P1: 客户端配置文件加载 (-c flag)
- [x] P1: httping 首字节时间 (send().await = TTFB)
- [x] P1: Probe server IPv6 双栈绑定
- [x] P1: sslinfo inet 参数过滤
- [x] P2: speedtest 客户端并发连接 (dl/ul_concurrency)
- [x] P2: DNS qtype 通用解析 (parse_record_type)
- [x] P2: UDP speedtest upload 修复
- [x] P2: Config YAML 结构修复 (serde rename)
- [x] P2: tcp_reuseport 实现 (SO_REUSEADDR)
- [x] P2: httpcheck inet 参数支持 (IPv4/IPv6)
- [x] P2: sslinfo 端口默认 443

## Phase 8: Media Unlock Detection ✅
- [x] unlock 子命令（原 unlockcheck 重命名）
- [x] 服务端并发检测（semaphore spawn 内获取）
- [x] CLI 多 endpoint 并发（probe_parallel）
- [x] 平台注册表 120+ 平台（catalog + regions 元数据）
- [x] --list-platform 列出所有平台（按目录、按分区）
- [x] --platform-group 支持分类名和分区名
- [x] 平台名大小写不敏感
- [x] CLI > config > default 优先级链
- [x] TUI 表格优化（CJK 截断、emoji 对齐、图例）
- [x] Clippy 清理（17 项警告修复）
- [x] YAML 锚点语法修复
- [x] API 测试用例（api-unlock.hurl）
- [x] 模块重构：mod.rs 拆分为 12 个分类文件（video/ai/music/hk_tw/japan/korea/europe/oceania/sports/gaming/sea_sa/tv）
- [x] 实现全部 185 个平台检测函数（原仅 9 个）
