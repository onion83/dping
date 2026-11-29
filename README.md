# dping · 分布式网络拨测

dping 是使用 Rust 编写的多节点网络诊断工具。💡灵感来源于运营商的分拨式拨测，能力包括且不限于ping、tcping，具有更有趣和更实用的功能，通过您的自建节点去探索整个世界。将 `dping-server` 部署在不同运营商或地区的节点上，通过 `dping-cli` 统一发起探测、测速并比较结果，适合多线接入、IPv4/IPv6 排障和自建网络实验环境。

当前处于公开预览阶段。功能已实现不等于所有平台和网络环境均已验证；历史测试数据不作为当前版本的性能承诺。

![dping-cli 命令概览与帮助](docs/screenshot/dping-cli_help.png)
![ICMP Ping 多节点及 IPv6 探测结果](docs/screenshot/dping-cli_probe_ping.png)

## 功能

| 功能 | 说明 |
|---|---|
| `probe ping` | 原生 ICMP 或系统 ping，延迟分位数、丢包和抖动 |
| `probe tcping` | TCP 连接耗时；具体模式边界见 API 文档 |
| `probe httping` / `httpcheck` | HTTP 首字节耗时、状态码、响应头和正文摘要 |
| `probe dns` / `mtr` / `sslinfo` | DNS 查询、路由跟踪、TLS 证书信息 |
| `probe httpload` | 从服务端节点到目标 URL 的 HTTP 下载/上传负载测试 |
| `speedtest` | CLI 与 Server 之间的 TCP/UDP 吞吐测试 |
| `unlock` | 流媒体、AI 等平台可用性检测，支持分类与地区筛选 |
| `shell` / `remote` | 可选远程命令和文件传输，默认关闭，要求认证隧道 |

支持多 endpoint 顺序或并行执行、标签筛选、IPv4/IPv6 和 YAML 配置。平台清单通过 `dping-cli unlock --list-platform` 查询；第三方服务规则会变化，检测结果仅代表节点当次请求的观察。

场景操作与功能截图见 [使用说明](docs/usage.md)，包括多节点排障、IPv4/IPv6 对比、测速、平台检测与文件传输。

## 架构与端口

| 通道 | 默认端口 | 用途与边界 |
|---|---|---|
| HTTP / 加密隧道 | TCP 6666 | 同端口识别明文 HTTP 与 dping 自定义 Noise 风格隧道 |
| 原生测速 | TCP + UDP 6667 | 独立数据通道，不受 `--enc` 保护 |
| 可选 iperf3 | 配置指定 | 调用 PATH 中的外部 `iperf3`，默认关闭 |

拨测发生在 **Server → 目标**；原生测速发生在 **CLI ↔ Server**。`httpload` 测量 Server 到 HTTP 目标的路径，不代表 CLI 到 Server 的带宽。

## 构建与快速开始

使用当前稳定版 Rust；尚未验证最低支持版本（MSRV）。默认构建无需本地 vendor 二进制或初始化子模块。

```bash
cargo build --release --workspace --locked

# 默认监听 127.0.0.1，API 6666，测速 6667
./target/release/dping-server
```

另开终端：

```bash
./target/release/dping-cli probe tcping example.com --port 443 --endpoint 127.0.0.1:6666 --count 3
./target/release/dping-cli probe dns example.com --endpoint 127.0.0.1:6666 --qtype A
./target/release/dping-cli probe httpcheck https://example.com --endpoint 127.0.0.1:6666
./target/release/dping-cli speedtest --endpoint 127.0.0.1:6667 --mode tcp --bidir both
./target/release/dping-cli unlock --list-platform
```

原生 ICMP 依赖操作系统权限，Linux 通常需要 root 或 `CAP_NET_RAW`；`--ping-mode os` 使用系统 `ping`，仍受系统权限策略约束。`mtr` 探测需要安装系统 `mtr`。只有启用 iperf3 集成时才需要安装 `iperf3`。

## 配置与远程节点

将以下内容保存为 `server.yaml`，替换密钥与监听地址：

```yaml
dping-server:
  network:
    bind-ip: [127.0.0.1]  # 远程使用时改为节点实际地址
    port: [6666]
  probe:
    enable: true
    encrypt:
      key: "REPLACE_WITH_A_LONG_RANDOM_SECRET"
      require-enc: yes
  speedtest:
    enable: true
    port: [6667]
    data: random
    iperf3:
      enable: false
  shell:
    enable: false
  remote:
    enable: false
```

```bash
./target/release/dping-server -c server.yaml
./target/release/dping-cli probe tcping example.com --port 443 --endpoint 127.0.0.1:6666 --enc 'REPLACE_WITH_A_LONG_RANDOM_SECRET'

# API 多端口覆盖使用 --port，不是 --probe-port
./target/release/dping-server -c server.yaml --port 6666,16666

# 多节点比较（先启动对应节点）
./target/release/dping-cli probe ping 1.1.1.1 --endpoint 192.0.2.10:6666,192.0.2.20:6666 --sequence parallel --enc 'REPLACE_WITH_A_LONG_RANDOM_SECRET'
```

优先级为命令行参数 > YAML > 默认值。客户端配置通过 `dping-cli -c client.yaml ...` 加载：

```yaml
dping-cli:
  probe:
    endpoint: ["127.0.0.1:6666"]
    sequence: parallel
    encrypt:
      key: "REPLACE_WITH_A_LONG_RANDOM_SECRET"
```

`network.port` 是共享 API 端口；旧的 `network.noise-port` 已弃用。完整配置类型见 `src/config.rs`，迁移说明见 [配置兼容性](docs/yaml-config-compatibility.md)。仓库 `examples/` 中包含开发配置，使用前需要替换 endpoint、路径和密钥。

## 测速结果如何解读

- `dl`：Server → CLI；`ul`：CLI → Server；`both`：先下载再上传；`pair`：同时双向。
- 吞吐统计基于应用数据字节，不是以太网线速。并发、CPU、socket 缓冲、MTU 和虚拟网络都会影响结果。
- UDP 不限速发送可能超过路径容量；高丢包不能直接判断为线路故障。公网 payload 建议从 1400 字节开始，避免 IP 分片。
- UDP jitter 是采样到达间隔变化的 EWMA，不能当作 RFC 3550 单向 transit jitter。
- 最终 UDP 报告丢失时会保留部分结果并告警；未知接收量可能显示为 0，不能解释成真实零流量。详见 [UDP 测速说明](docs/UDP_SPEEDTEST.md)。

## 访问与加密

普通拨测默认允许明文；跨不可信网络使用时应配置 PSK 和 `require-enc: yes`，并限制可访问来源。`/health` 不要求隧道认证。

Shell 与文件传输即使在 `follow` 模式、回环地址上也要求真实认证隧道。握手密钥统一来自 `probe.encrypt.key`；配置 `remote.encrypt.key` 不会建立独立密钥。启用这些功能意味着将服务进程的命令执行及文件权限交给持有 PSK 的客户端。

隧道采用自定义协议，**不与标准 Noise 实现线兼容**，也未经过独立密码学审计。`--enc` 仅保护 API 通道，不保护独立 TCP/UDP 测速或外部 iperf3。协议及策略见 [加密说明](docs/ENCRYPTION.md)。

## 验证与贡献

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Hurl API 用例位于 `apitest/`，部分依赖外网、系统工具或特定配置，不能把单元测试通过等同于全部在线探测有效。提交问题时请提供版本、两端操作系统、命令、脱敏配置和预期/实际结果。

仅构建使用 Cargo 命令；现有 **`make dist` 会调用 Ansible 部署**。发布检查及已知交付限制见 [构建与发布](docs/DEPLOYMENT.md)。

## 文档导航

| 文档 | 内容 |
|---|---|
| [使用说明](docs/usage.md) | 节点配置、场景命令、结果解读与截图 |
| [设计说明](docs/design.md) | 架构、测量路径、模块分工与访问边界 |
| [开发记录](docs/HISTORY.md) | 现有历史更新记录 |
| [API](docs/api.md) | 请求参数与响应结构，部分章节保留历史示例 |
| [加密](docs/ENCRYPTION.md) | 隧道协议、密钥、访问策略与故障排查 |
| [UDP 测速](docs/UDP_SPEEDTEST.md) | 统计口径、部分结果与测量限制 |
| [构建与发布](docs/DEPLOYMENT.md) | 本地构建、发布核验和私有部署边界 |
| [发布变更](docs/RELEASE_NOTES.md) | 本轮行为变化及迁移事项 |

Workspace 包括共享库 `src/`、服务端 `crates/dping-server/` 和客户端 `crates/dping-cli/`。`poc/` 为实验代码，不属于默认 Workspace 或稳定接口。NAT 探测尚未实现。

## 许可证

项目许可证为 [MIT](LICENSE)，共享库、Server 与 CLI 的 Cargo 元数据均声明为 MIT。第三方依赖及移植代码仍须遵守各自适用的许可条款，详见 [发布变更](docs/RELEASE_NOTES.md#许可证) 与 [解锁模块的许可证与上游授权](docs/unlock-check-platforms.md#许可证与上游授权)。
