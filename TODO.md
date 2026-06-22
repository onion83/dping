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
- [x] ICMP ping probe (uses system ping command, portable)
- [x] TCP ping probe (SYN mode + full handshake mode)
- [x] HTTP ping probe (reqwest, first-byte timing, URL priority)
- [x] HTTP check probe (status code, headers, body snippet)
- [x] DNS probe (hickory-resolver, A/AAAA/MX/TXT)
- [x] MTR probe (capture mtr -j output)
- [x] SSL info probe (rustls certificate extraction)

## Phase 4: Speedtest Server
- [ ] TCP speedtest server (tokio, multi-connection, data streaming)
- [ ] UDP speedtest server
- [ ] Socket tuning (nodelay, reuseport, buffer sizes)

## Phase 5: Client
- [ ] HTTP client (reqwest, multi-endpoint parallel/sequential)
- [ ] TUI table display (ratatui, multi-endpoint comparison)
- [ ] Speedtest client (TCP/UDP, concurrency, Mbps calculation)
- [ ] Result formatting per probe type

## Phase 6: Polish
- [ ] Integration tests
- [ ] Docker container (Alpine)
- [ ] README + usage docs
- [ ] NAT test placeholder (stub only)
