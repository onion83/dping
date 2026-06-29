# dping TODO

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

## Phase 5: Client ✅
- [x] HTTP client (reqwest, multi-endpoint parallel/sequential)
- [x] TUI/CLI display (formatted text output per probe type)
- [x] Speedtest client (TCP/UDP, Mbps calculation)
- [x] Result formatting per probe type

## Phase 6: Polish (TODO)
- [x] API tests (Hurl-based, 9 test files, 57+ assertions)
- [ ] Integration tests (end-to-end with mock server)
- [ ] Docker container (Alpine)
- [ ] README + usage docs
- [ ] NAT test placeholder (stub only)
- [ ] Environment check stderr output separation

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
