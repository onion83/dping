# dping TODO

## Phase 1: Core Infrastructure ✅
- [x] Cargo workspace setup (dping lib + dping-server + dping-cli)
- [x] Protocol types (ApiResponse, ProbeContent, PingContent, etc.)
- [x] Configuration system (YAML + clap, factory pattern, CLI > config > defaults)
- [x] Statistics engine (percentile, jitter, stddev, loss calculation)
- [x] Environment self-check (OS, kernel, CPU, memory, virtualization, mtr detection)
- [x] Basic CLI scaffolding for dping-server and dping-cli

## Phase 2: API Server Core ✅
- [x] HTTP server framework (axum, multi-port binding)
- [x] Common API response builder (hostname, WAN/LAN IP detection)
- [x] Request router (/api?type=ping&host=...)

## Phase 3: Probe Implementations (Server-side) ✅
- [x] ICMP ping probe — raw socket (libc), IPv4/IPv6, requires root/CAP_NET_RAW
- [x] ICMP ping probe — system ping command fallback (portable, no root)
- [x] TCP ping probe — SYN mode (non-blocking connect + poll, measures SYN→SYN-ACK)
- [x] TCP ping probe — full handshake mode (TcpStream::connect_timeout)
- [x] HTTP ping probe (reqwest, first-byte timing, URL priority)
- [x] HTTP check probe (status code, headers, body snippet)
- [x] DNS probe (hickory-resolver, A/AAAA/MX/TXT)
- [x] MTR probe (capture mtr -j output)
- [x] SSL info probe (rustls certificate extraction)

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
- [ ] Integration tests (end-to-end with mock server)
- [ ] Docker container (Alpine)
- [ ] README + usage docs
- [ ] NAT test placeholder (stub only)
- [ ] Speedtest port reuse issue (bind error on restart)
- [ ] Environment check stderr output separation
