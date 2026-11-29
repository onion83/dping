# 设计说明

本文描述当前代码结构与运行边界，不作为未来功能计划。操作示例见 [使用场景](usage.md)，接口字段见 [API](api.md)，历史演进保留在 [开发记录](HISTORY.md)。

## 目标与测量模型

dping 将探测执行端与操作端分开：在不同运营商或地区部署 Server，CLI 选择节点、发起请求并汇总展示，从多个网络出口观察同一目标。节点通过客户端配置管理，不需要中心调度服务。

系统包含两种不同测量路径：

- **远程拨测**：CLI 发出控制请求，Server 访问目标并返回结果。ping、tcping、HTTP、DNS、MTR、证书与平台检测属于这一类。
- **端到端测速**：CLI 与 Server 直接交换测试数据。TCP/UDP speedtest 测量这两端之间的吞吐；httpload 则仍然测量 Server 与 HTTP 目标之间的路径。

```mermaid
flowchart LR
    CLI[dping-cli] -->|HTTP 或认证隧道 / TCP 6666| API[API 监听与路由]
    API --> Gate[访问策略检查]
    Gate --> Probe[探针与平台检测]
    Probe --> Target[远程目标]
    Gate --> Ops[Shell 与文件传输]
    Ops --> Host[节点进程与文件系统]
    CLI <-->|独立 TCP / UDP 6667| Speed[原生测速服务]
```

API 与测速数据通道分别监听；启用 API 加密不会加密测速数据。可选 iperf3 由服务端管理外部进程，使用配置指定的独立端口。

## Workspace 分工

| 位置 | 职责 |
|---|---|
| `src/config.rs` | 服务端、客户端 YAML 类型与默认值 |
| `src/endpoint.rs`、`target.rs`、`params.rs` | 节点地址、标签、目标解析与共享参数校验 |
| `src/proto.rs` | API 数据类型与测速协议结构 |
| `src/stats.rs`、`udp_stats.rs` | 探测统计与 UDP 序号接收统计 |
| `src/noise.rs` | 自定义隧道握手、密钥派生与加密流 |
| `crates/dping-server/src/main.rs` | 启动、监听、API 路由与响应组织 |
| `crates/dping-server/src/probes/`、`unlock/` | 各探针、平台规则及共享辅助函数 |
| `crates/dping-server/src/security.rs`、`noise_listener.rs` | 功能门禁、请求授权与连接身份识别 |
| `crates/dping-server/src/speedtest/` | TCP/UDP 测速与外部 iperf3 生命周期 |
| `crates/dping-server/src/shell/`、`remote.rs` | 系统命令及文件传输 |
| `crates/dping-cli/src/main.rs`、`client.rs` | CLI 参数、配置合并、节点执行和测速客户端 |
| `crates/dping-cli/src/tui.rs`、`noise_http.rs`、`remote.rs` | 结果展示、隧道 HTTP 客户端与文件传输 |

共享库统一两端的数据定义和公共逻辑；平台调用留在服务端，展示留在客户端。`poc/` 是独立实验代码，不属于默认 Workspace 或稳定接口。

## 一次拨测请求

1. CLI 读取 YAML 并合并命令行参数，按地址与标签解析节点；探测专属参数来自 `probe <类型> <目标>`。
2. 按 `order` 或 `parallel` 执行节点请求；配置密钥时建立隧道，整个 HTTP 请求和响应在隧道内传输。
3. 服务端识别连接、检查功能开关与加密策略，解析参数并分派到对应探针。
4. 探针在节点上解析目标、发起网络操作，按超时与次数收集结果。
5. 服务端返回统一响应，CLI 按节点显示简表、TUI 或 JSON。

响应由 `status`、`message`、`server`、`client`、`version`、`timestamp`、`data` 组成。`data` 携带探测类型、DNS 与实际目标等元数据，`content` 承载类型对应结果。应用层状态与 HTTP 状态需要分别查看，不能只凭 HTTP 请求完成就认定探测成功。

TCPing 当前两种模式都执行异步 TCP connect；HTTPing 关注首字节耗时，HTTPcheck 关注响应内容，SSLinfo 提取证书信息。MTR 与系统 ping 模式依赖外部工具，原生 ICMP 依赖系统 socket 权限。

## 配置与多节点执行

命令行优先于 YAML，YAML 优先于默认值。客户端会展开 YAML merge key；兼容性背景见 [YAML 配置说明](yaml-config-compatibility.md)。旧 probe `--type` / `--target` 参数仍作为隐藏兼容入口，当前文档统一采用子命令形式。

端点包含地址、标签和显示名称。多个标签采用 AND 匹配且不区分大小写，无标签节点始终保留；因此标签是选择工具，不是权限隔离机制。probe 与 speedtest 使用各自的 endpoint 配置，避免把控制端口和测速端口混用。

## 传输与授权边界

API 默认端口为 TCP 6666。同端口监听器检查连接前缀：`NOIS` 进入隧道握手，其余进入明文 HTTP。认证状态来自实际连接，外部传入的 `x-noise-tunnel` 头不能伪造身份。

隧道采用受 Noise 启发的自定义协议，使用预共享密钥、临时 X25519 密钥及 ChaCha20-Poly1305 帧；不兼容标准 Noise wire format，也未经过独立密码学审计。完整协议见 [加密说明](ENCRYPTION.md)。

- 普通 probe / unlock 遵循配置的加密策略；`/health` 不要求隧道认证。
- Shell / Remote 默认关闭，启用后每个请求都必须经过真实认证隧道，回环地址亦然。
- 握手统一使用 `probe.encrypt.key`，Remote 不建立独立密钥体系。
- 服务端拒绝旧 `X-Enc` 协议；启动阶段另有未配置密钥时的危险功能门禁。
- PSK 持有者可使用启用的能力；Shell 和 Remote 的权限最终取决于服务进程、执行用户与文件规则。

## 测速与统计

原生测速默认使用 TCP/UDP 6667。客户端按方向、时长与并发建立测速任务；`both` 先下载后上传，`pair` 同时运行双向。发送方与接收方统计用于对照，不应把发送量直接当成实际收到的数据量。

UDP 使用带序号的数据包与接收统计跟踪丢包、重复和乱序。共享 `udp_stats` 实现减少两端口径差异；最终报告不可用时保留已知的本地测量并告警，不将报告缺失直接当作整个测试无结果。部分未知计数可能显示为 0，需要结合告警解释。

吞吐为应用层数据速率。UDP jitter 是采样到达间隔变化的 EWMA，并非 RFC 3550 transit jitter。性能结果取决于网络、CPU、缓冲、并发和 payload，历史运行数字不作为保证。详细边界见 [UDP 测速说明](UDP_SPEEDTEST.md)。

## 外部能力与验证范围

平台检测按类别拆分实现，共享注册表与辅助请求逻辑；注册平台数量不等于当下可用覆盖率。第三方规则、地区策略和网络可达性需要在线验证。

Shell 按操作系统分实现；Remote 通过 API 传输文件，下载使用流式写入，上传受请求体大小与文件策略约束。系统 mtr、ping 和可选 iperf3 的可用性由运行环境决定。

Rust 测试用于验证内部逻辑，Hurl 用例覆盖 API 行为；实际 ICMP 权限、跨平台子进程、网络吞吐和平台检测还需要对应环境验证。构建与发布检查见 [部署说明](DEPLOYMENT.md)。NAT 探测尚未实现，当前设计不把计划文档中的待办视为已经具备的能力。
