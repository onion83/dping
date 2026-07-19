# dping - Distributed Network Probing

A high-performance distributed network probing tool written in Rust.

## Architecture

```
┌──────────────┐   HTTP API (6666,      ┌──────────────────┐
│  dping-cli   │   明文/Noise 隧道      │  dping-server    │
│    (CLI)     │ ◄────────────────────► │  ├─ probe-server │
│              │   TCP/UDP (6667)       │  ├─ speedtest    │
│              │ ◄────────────────────► │  ├─ unlock       │
│              │                        │  ├─ shell        │
│              │                        │  └─ remote       │
└──────────────┘                        └──────────────────┘
```

## Features

### Probe Types (8 total)
| Type | Description | Implementation |
|------|-------------|---------------|
| ping | ICMP ping | Native ICMP via surge-ping (default) or system ping command; switch with `--ping-mode native\|os` |
| tcping | TCP ping | Connect timing (SYN/full) |
| httping | HTTP ping | reqwest first-byte timing |
| httpcheck | HTTP check | Status, headers, body |
| dns | DNS resolution | hickory-resolver |
| mtr | Traceroute | System mtr -j |
| sslinfo | SSL certificate | rustls TLS |
| speedtest | TCP/UDP speed | tokio streaming; UDP 带防伪造 challenge 握手 |

### Noise 加密隧道
- 整个 HTTP 交换在 Noise_NN_psk0（25519 + ChaChaPoly + SHA256）加密流内传输
- 服务器同一端口自动识别明文 / 隧道连接（4 字节 magic），无需额外端口
- 前向保密（每会话全新临时 DH）、双向 PSK 认证、元数据隐藏（URL/头部也加密）
- 客户端加 `--enc <key>` 即自动使用隧道；`require-enc: yes|no|follow` 控制服务端策略
- 详见 [docs/ENCRYPTION.md](docs/ENCRYPTION.md)

### Server (dping-server)
- HTTP API on configurable ports (default: 6666)
- TCP/UDP speedtest server (default: 6667)，内嵌 iperf3 v3.21 服务端
- IPv4/IPv6 dual-stack, multi-IP/interface binding
- Factory pattern config: CLI args > YAML config > defaults
- WAN/LAN IP auto-detection
- Environment self-check on startup
- 安全门禁：未配置 `encrypt.key` 且监听非回环地址时，强制禁用 shell/remote

### Client (dping-cli)
- Sequential or parallel multi-endpoint probing
- Formatted text output with statistics
- Speedtest client with Mbps calculation

### Media Unlock Detection
- Check streaming service availability (Netflix, YouTube, TikTok, Disney+, etc.)
- 224 supported platforms (185 main + 39 aliases) with regional filtering
- Platform groups: video, tv, music, anime, sports, gaming, ai, misc
- Region groups: global, hk, tw, jp, kr, na, sa, eu, af, sea, oceania
- Concurrent detection with configurable parallelism
- JSON output for automation

### Shell Command Execution
- Execute shell commands on remote servers via API
- Batch command execution across multiple endpoints
- Process group isolation (setsid) — server exit auto-kills all children
- Configurable command timeout (default 30s)，输出 4 MiB 上限
- User switching support (run commands as specific user)
- Security: disabled by default, explicit enable required

### Remote File Transfer
- `remote get`：从服务器下载文件或 URL 内容（流式，带排除过滤器）
- `remote put`：上传文件到服务器（目录或文件路径，防 symlink 写穿）
- 通过 Noise 隧道加密（`--enc`）
- Security: disabled by default, explicit enable required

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
Probe subcommands follow the form `probe <TYPE> <TARGET> [options]`
(legacy `probe --type <TYPE> --target <TARGET>` still works but is hidden from help;
priority: subcommand > --type > config file > default).

```bash
# Ping
./target/release/dping-cli probe ping 127.0.0.1 --endpoint 127.0.0.1:6666 --count 3

# DNS lookup
./target/release/dping-cli probe dns google.com --endpoint 127.0.0.1:6666 --qtype A

# HTTP check
./target/release/dping-cli probe httpcheck https://example.com --endpoint 127.0.0.1:6666

# Multi-endpoint parallel
./target/release/dping-cli probe ping 8.8.8.8 --endpoint 192.168.1.1:6666,10.0.0.1:6666 --sequence parallel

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

# Shell with encryption (Noise tunnel)
./target/release/dping-cli shell "df -h" --endpoint 127.0.0.1:6666 --enc dping-secret-key-2026

# Remote file transfer
./target/release/dping-cli remote get /var/log/app.log ./downloads --endpoint 127.0.0.1:6666 --enc dping-secret-key-2026
./target/release/dping-cli remote put ./report.pdf /tmp/reports --endpoint 127.0.0.1:6666 --enc dping-secret-key-2026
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
│   ├── noise.rs        # Noise handshake + transport stream
│   ├── params.rs       # Shared parameter parsing / UDP protocol constants
│   ├── target.rs       # Target URL/host parsing
│   ├── endpoint.rs     # Multi-endpoint parsing / filtering
│   ├── stats.rs        # Statistics (percentile, jitter)
│   ├── env_check.rs    # Environment detection
│   ├── system_tuning.rs# Socket buffer / TCP tuning
│   └── unlock_platforms.rs # Media unlock platform registry (185 platforms + 39 aliases)
├── crates/
│   ├── dping-server/   # Server binary
│   │   └── src/
│   │       ├── main.rs
│   │       ├── noise_listener.rs # 单端口明文/隧道自动识别监听
│   │       ├── remote.rs         # 远程文件传输
│   │       ├── probes/ # 8 probe implementations
│   │       ├── shell/  # Shell command execution
│   │       ├── speedtest/        # TCP/UDP/iperf3 servers
│   │       └── unlock/ # Media unlock detection
│   └── dping-cli/      # Client binary
│       └── src/
│           ├── main.rs
│           ├── client.rs
│           ├── noise_http.rs     # Noise 隧道 HTTP 客户端
│           ├── remote.rs         # 文件传输客户端
│           └── tui.rs
├── docs/               # 设计与记录文档（ENCRYPTION.md、HISTORY.md 等）
├── examples/           # 配置示例
├── apitest/            # Hurl API 测试
├── TODO.md
└── README.md
```

## Requirements

- Rust 1.80+ (stable)
- `ping` command (for ping probe)
- `mtr` command (optional, for mtr probe)

## License

MIT
