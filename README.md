# dping - Distributed Network Probing

A high-performance distributed network probing tool written in Rust.

## Architecture

```
┌──────────────┐     HTTP API (6666)     ┌──────────────────┐
│  dping-cli   │ ◄──────────────────────► │  dping-server    │
│  (TUI/CLI)   │                          │  ├─ probe-server │
│              │     TCP/UDP (6667)       │  └─ speedtest    │
│              │ ◄──────────────────────► │                  │
└──────────────┘                          └──────────────────┘
```

## Features

### Probe Types (8 total)
| Type | Description | Implementation |
|------|-------------|---------------|
| ping | ICMP ping | System ping command or native ICMP (surge-ping) |
| icmp | Native ICMP (ping alias) | surge-ping library (requires root) |
| tcping | TCP ping | Connect timing (SYN/full) |
| httping | HTTP ping | reqwest first-byte timing |
| httpcheck | HTTP check | Status, headers, body |
| dns | DNS resolution | hickory-resolver |
| mtr | Traceroute | System mtr -j |
| sslinfo | SSL certificate | rustls TLS |
| speedtest | TCP/UDP speed | tokio streaming |

### Server (dping-server)
- HTTP API on configurable ports (default: 6666)
- TCP/UDP speedtest server (default: 6667)
- IPv4/IPv6 dual-stack, multi-IP/interface binding
- Factory pattern config: CLI args > YAML config > defaults
- WAN/LAN IP auto-detection
- Environment self-check on startup

### Client (dping-cli)
- Sequential or parallel multi-endpoint probing
- Formatted text output with statistics
- Speedtest client with Mbps calculation

### Media Unlock Detection
- Check streaming service availability (Netflix, YouTube, TikTok, Disney+, etc.)
- 179 supported platforms with regional filtering
- Platform groups: video, tv, music, anime, sports, gaming, ai, misc
- Region groups: global, hk, tw, jp, kr, na, sa, eu, af, sea, oceania
- Concurrent detection with configurable parallelism
- Encrypted communication support
- JSON output for automation

### Shell Command Execution
- Execute shell commands on remote servers via API
- Batch command execution across multiple endpoints
- Process group isolation (setsid) — server exit auto-kills all children
- Configurable command timeout (default 30s)
- User switching support (run commands as specific user)
- Security: disabled by default, explicit enable required
- Encrypted communication support

## Quick Start

### Build
```bash
cargo build --release
```

### Start Server
```bash
# Default config (all defaults)
./target/release/dping-server

# With config file
./target/release/dping-server -c server.yaml

# Custom ports
./target/release/dping-server --probe-port 6666,16666
```

### Run Probes
```bash
# Ping
./target/release/dping-cli probe --endpoint 127.0.0.1:6666 --type ping --target 127.0.0.1 --count 3

# DNS lookup
./target/release/dping-cli probe --endpoint 127.0.0.1:6666 --type dns --target google.com --qtype A

# HTTP check
./target/release/dping-cli probe --endpoint 127.0.0.1:6666 --type httpcheck --target https://example.com

# Multi-endpoint parallel
./target/release/dping-cli probe --endpoint 192.168.1.1:6666,10.0.0.1:6666 --type ping --target 8.8.8.8 --sequence parallel

# Speedtest
./target/release/dping-cli speedtest --endpoint 127.0.0.1:6667 --mode tcp --bidir dl
# bidir: dl | ul | both (sequential) | pair (simultaneous)

# Unlock check (all platforms)
./target/release/dping-cli unlock --endpoint 127.0.0.1:6666

# Unlock specific platforms
./target/release/dping-cli unlock --endpoint 127.0.0.1:6666 --platform Netflix,TikTok,ChatGPT

# Unlock by region
./target/release/dping-cli unlock --endpoint 127.0.0.1:6666 --region hk,tw,jp

# List all supported platforms
./target/release/dping-cli unlock --list-platform

# Shell command execution
./target/release/dping-cli shell "uname -a" --endpoint 127.0.0.1:6666

# Shell with encryption
./target/release/dping-cli shell "df -h" --endpoint 127.0.0.1:6666 --enc dping-secret-key-2026
```

## Config Files

### Server (server.yaml)
```yaml
dping-server:
  name: dping-server
  version: "2026.06.22"
  network:
    bind-ip:
      - 0.0.0.0
      - "::"
  probe:
    port:
      - 6666
      - 16666
  speedtest:
    port:
      - 6667
    data: random
    tweak:
      tcp_nodelay: yes
```

## Project Structure

```
dping/
├── Cargo.toml          # Workspace root
├── src/                # Shared library (dping)
│   ├── lib.rs
│   ├── config.rs       # Server/client config types
│   ├── proto.rs        # API protocol types
│   ├── stats.rs        # Statistics (percentile, jitter)
│   ├── env_check.rs    # Environment detection
│   └── unlock_platforms.rs # Media unlock platform registry (179 platforms)
├── crates/
│   ├── dping-server/   # Server binary
│   │   └── src/
│   │       ├── main.rs
│   │       ├── probes/ # 7 probe implementations (ping, tcping, httping, httpcheck, dns, mtr, sslinfo)
│   │       ├── shell/  # Shell command execution
│   │       ├── speedtest/
│   │       └── unlock/ # Media unlock detection (Netflix, YouTube, TikTok, etc.)
│   └── dping-cli/      # Client binary
│       └── src/
│           ├── main.rs
│           ├── client.rs
│           └── tui.rs
├── docs/
│   └── PLAN.md         # Original design doc
├── TODO.md
└── README.md
```

## Requirements

- Rust 1.80+ (stable)
- `ping` command (for ping probe)
- `mtr` command (optional, for mtr probe)

## License

MIT
