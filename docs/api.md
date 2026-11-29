# dping API 文档

> 发布核对：2026-11-30。正文部分参数及示例来自早期版本；当前快速开始见 [README](../README.md)，安全策略见 [加密说明](ENCRYPTION.md)。Shell/Remote 强制要求认证隧道，iperf3 使用外部程序，不能按下文旧描述推断。
> 最后完整编写：2026-07-06
> 版本：2.0.0（API 重构版）
> CLI 版本：dping-cli 2026.7.6（probe 子命令 + shell 子命令）

## 目录

- [概述](#概述)
- [API 设计原则](#api-设计原则)
- [服务器端 API](#服务器端-api)
  - [基础信息](#基础信息)
  - [通用响应格式](#通用响应格式)
  - [错误处理](#错误处理)
  - [API 端点](#api-端点)
  - [健康检查](#健康检查)
  - [媒体解锁检测](#媒体解锁检测)
  - [探测 API](#探测-api)
- [客户端](#客户端)
  - [命令行参数](#命令行参数)
  - [测速结果展示](#测速结果展示)
  - [文件传输](#文件传输)
  - [配置文件](#配置文件)
- [各探测类型详细参数](#各探测类型详细参数)
- [状态码与错误类型](#状态码与错误类型)

---

## 概述

dping 是一个分布式网络拨测系统，采用 C/S 架构：

- **dping-server**：HTTP API 服务器，提供网络探测功能
- **dping-cli**：命令行客户端，支持 TUI 界面展示结果

支持的探测类型：
| 类型 | 说明 | 实现状态 |
|------|------|----------|
| `ping` | ICMP Ping（`ping_mode=native` 原生 ICMP，需 root；`ping_mode=os` 系统命令） | ✅ 已实现 |
| `tcping` | TCP 连接测试 | ✅ 已实现 |
| `httping` | HTTP TTFB 测量 | ✅ 已实现 |
| `httpcheck` | HTTP 响应检查 |  ❗️ 已实现,显示未做优化 |
| `dns` | DNS 解析查询 | ✅ 已实现 |
| `mtr` | 路由跟踪 | ❗️ 已实现,显示未做优化 |
| `sslinfo` | SSL 证书信息 | ✅ 已实现 |
| `httpload` | HTTP 下载/上传测速 | ✅ 已实现（多协程，P95 Mbps） |
| `speedtest` | 网络测速 | ✅ 已实现（独立端口；可选外部 iperf3） |
| `unlock` | 媒体解锁检测 | ✅ 已实现（185 平台） |

---

## API 设计原则

### 1. 统一目标参数 `target`

所有探测类型使用统一的 `target` 参数：

### 2. 统一参数命名

| 参数 | 说明 | 适用类型 |
|------|------|----------|
| `target` | 目标（域名/IP/URL） | 所有 |
| `port` | 端口 | tcping, httping, sslinfo |
| `count` | 次数 | ping, tcping, httping |
| `interval` | 间隔（ms） | ping, tcping, httping |
| `timeout` | 超时（ms） | 所有 |
| `inet` | IP 版本 | 所有 |
| `dns` | 自定义 DNS 服务器（IP） | 所有（域名目标时生效） |
| `ua` | User-Agent | httping, httpcheck |
| `method` | HTTP 方法 | httping |
| `path` | HTTP 路径 | httping |
| `ssl` | 使用 HTTPS | httping |
| `qtype` | DNS 查询类型 | dns |
| `tcping_mode` | TCP 模式 | tcping |
| `ping_mode` | Ping 模式 | ping |

---

## 服务器端 API

### 基础信息

- **协议**：HTTP/1.1
- **默认端口**：6666（可通过配置或命令行修改）
- **请求方法**：GET
- **响应格式**：JSON
- **字符编码**：UTF-8

### 通用响应格式

所有探测 API 返回统一的 JSON 格式：

```json
{
    "status": 200,
    "message": "ok",
    "server": {
        "hostname": "hostname",
        "wan_ipv4": "8.8.8.8",
        "wan_ipv6": "2001:4860:4860::8888",
        "lan_ipv4": "172.20.1.1",
        "lan_ipv6": "fe32:1::2"
    },
    "client": {
        "request": "/?type=ping&target=1.2.4.5&inet=ipv6...",
        "version": "dping-client/2026.06.22"
    },
    "version": 2,
    "timestamp": 1782061583,
    "data": {
        "type": "ping",
        "dns_server": "system",
        "resolve_ip": "8.8.8.8",
        "target_ip": "8.8.8.8",
        "ping_mode": "native",
        "content": {}
    }
}
```

**字段说明**：

| 字段 | 类型 | 说明 |
|------|------|------|
| `status` | `u16` | 状态码（200=成功，500=失败） |
| `message` | `String` | 状态描述（"ok" 或 "Error: ..."） |
| `server` | `Object` | 服务器信息 |
| `server.hostname` | `String` | 服务器主机名 |
| `server.wan_ipv4` | `String` | 服务器公网 IPv4 地址 |
| `server.wan_ipv6` | `String` | 服务器公网 IPv6 地址 |
| `server.lan_ipv4` | `String` | 服务器局域网 IPv4 地址 |
| `server.lan_ipv6` | `String` | 服务器局域网 IPv6 地址 |
| `client` | `Object` | 客户端信息 |
| `client.request` | `String` | 客户端原始请求路径 |
| `client.version` | `String` | 客户端版本标识 |
| `version` | `u32` | API 版本（当前为 2） |
| `timestamp` | `i64` | Unix 时间戳（秒） |
| `data` | `Object` | 探测结果数据 |
| `data.type` | `String` | 探测类型 |
| `data.dns_server` | `String` | DNS 服务器（`"system"` 或自定义 IP） |
| `data.resolve_ip` | `String` | 解析的 IP（多个用空格分隔） |
| `data.target_ip` | `String` | 实际连接的目标 IP |
| `data.ping_mode` | `String` | Ping 模式（仅 ping 类型） |
| `data.tcping_mode` | `String` | TCP 模式（仅 tcping 类型） |
| `data.content` | `Object` | 探测结果内容（结构因类型而异） |

### 错误处理

当探测失败时，服务器返回：

```json
{
    "status": 500,
    "message": "Error: <错误信息>",
    "server": {
        "hostname": "hostname",
        "wan_ipv4": "...",
        "wan_ipv6": "...",
        "lan_ipv4": "...",
        "lan_ipv6": "..."
    },
    "client": {
        "request": "/?type=ping&target=...",
        "version": "dping-client/2026.06.22"
    },
    "version": 2,
    "timestamp": 1782061583,
    "data": {
        "type": "ping",
        "dns_server": "",
        "resolve_ip": "",
        "target_ip": "",
        "content": null
    }
}
```

---

### API 端点

#### 健康检查

```
GET /health
```

**请求参数**：无

**响应示例**：

```json
{
    "status": "ok",
    "server": "hostname",
    "version": "2026.06.22"
}
```

---

#### 媒体解锁检测

```
GET /unlock?platforms=<platforms>&coroutine=<n>&timeout=<n>
```

**请求参数**：

| 参数 | 类型 | 必填 | 默认值 | 说明 |
|------|------|------|--------|------|
| `platforms` | `String` | 否 | 所有平台 | 逗号分隔的平台名列表 |
| `coroutine` | `u32` | 否 | `10` | 并发协程数 |
| `timeout` | `u64` | 否 | `10` | 单个平台超时（秒） |

**响应示例**：

```json
{
    "status": 200,
    "message": "ok",
    "server": { ... },
    "client": { ... },
    "data": {
        "content": [
            {"platform": "Netflix", "status": "ok", "region": "SG"},
            {"platform": "YouTube", "status": "ok", "region": "SG"},
            {"platform": "TikTok", "status": "no", "region": null}
        ]
    }
}
```

**状态值**：`ok`（解锁）、`no`（不支持）、`banned`（被封）、`restricted`（受限）、`error`（错误）

---

#### Shell 命令执行

在多个节点执行命令并按节点汇总输出。当前版本必须显式启用 Shell 并通过认证隧道访问；密钥可从客户端配置读取，截图未显示 `--enc` 不代表允许明文执行。

![Shell 多节点命令执行结果](screenshot/dping-cli_shell.png)

```
GET /shell?command=<command>
POST /shell (JSON body: {"command": "<command>"})
```

**请求参数**：

| 参数 | 类型 | 必填 | 默认值 | 说明 |
|------|------|------|--------|------|
| `command` | `String` | 是 | - | 要执行的 shell 命令 |

**响应示例**：

```json
{
    "status": 200,
    "message": "ok",
    "server": { ... },
    "client": { ... },
    "data": {
        "type": "shell",
        "content": {
            "command": "uname -a",
            "items": [
                {
                    "endpoint": "localhost",
                    "command": "uname -a",
                    "stdout": "Linux server 5.15.0-91-generic #101-Ubuntu SMP ...\n",
                    "stderr": "",
                    "exit_code": 0,
                    "duration_ms": 12
                }
            ],
            "total": 1,
            "success_count": 1,
            "fail_count": 0
        }
    }
}
```

**安全说明**：
- 默认禁用，需在 `server.yaml` 中显式启用 `shell.enable: true`
- 命令以 dping-server 进程身份执行（无 sudo 依赖）
- 支持配置 `user` 字段指定执行用户（需要 dping-server 以 root 运行）
- 每个命令在独立进程组（setsid）中运行，服务器退出时自动清理
- 支持执行超时（默认 30 秒）
- 支持加密通信（Noise transport 隧道：整个 HTTP 交换在 Noise_NN_psk0 加密流内传输）

**服务器端配置** (`server.yaml`)：
```yaml
dping-server:
  shell:
    enable: true      # 默认 false，需显式启用
    timeout: 30       # 命令超时（秒），默认 30
    user: "nobody"    # 可选：指定执行用户（需 root 权限）
```

---

#### 探测 API

```
GET /probe?type=<probe_type>&target=<target>&...
```

**通用请求参数**：

| 参数 | 类型 | 必填 | 默认值 | 说明 |
|------|------|------|--------|------|
| `type` | `String` | 否 | `"ping"` | 探测类型 |
| `target` | `String` | 是 | - | 目标（域名/IP/URL） |
| `port` | `u16` | 否 | `80` | 目标端口 |
| `count` | `u32` | 否 | `10` | 测试次数 |
| `interval` | `u64` | 否 | `500` | 测试间隔（毫秒） |
| `timeout` | `u64` | 否 | `1000` | 超时时间（毫秒） |
| `inet` | `String` | 否 | 自动 | 地址类型：`ipv4` 或 `ipv6` |
| `dns` | `String` | 否 | 系统 DNS | 自定义 DNS 服务器 IP |

---

## 客户端

### 命令行参数

```bash
# 网络探测（新形式：probe <类型> <目标> [选项]）
dping-cli probe ping www.baidu.com --endpoint 127.0.0.1:6666 --count 3
dping-cli probe dns google.com --qtype AAAA
dping-cli probe httping example.com --ssl --path /api

# 旧形式仍然兼容（--type/--target 为隐藏参数，子命令优先级更高）
dping-cli probe --endpoint 127.0.0.1:6666 --type ping --target www.baidu.com [OPTIONS]

# 测速
dping-cli speedtest --endpoint 127.0.0.1 --mode tcp [OPTIONS]
```

参数优先级：子命令 > `--type`/`--target` > 配置文件 > 程序默认。
目标为空（任何形式都未提供）时直接报错退出；httpload 例外，可从预设 URL 回退。
`--endpoint` 含空值、或 tag 过滤后无可用 endpoint 时同样直接报错退出。

**probe 子命令及专属参数**：

| 子命令 | 位置参数 | 专属参数 |
|--------|----------|----------|
| `ping` | `<目标>` | `--ping-mode`（os/native，默认 native） |
| `tcping` | `<目标>` | `--port`（默认 80）、`--tcping-mode`（syn/full，默认 full） |
| `httping` | `<目标>` | `--port`、`--method`、`--http-domain`、`--path`、`--ua`、`--ssl` |
| `httpcheck` | `<目标>` | 同 httping |
| `dns` | `<目标>` | `--qtype`（默认 A）、`--dns` |
| `mtr` | `<目标>` | `--port` |
| `sslinfo` | `<目标>` | `--port`（默认 443） |
| `httpload` | `[目标]`（可省略，回退预设 URL） | `--port`、`--load-type`、`--coroutine`、`--ua`、`--httpload-preset`（cn/cb/sg/jp/kr/us，默认 cn） |

**probe 公共参数**（`global=true`，写在子命令前后均可）：

| 参数 | 说明 | 默认值 |
|------|------|--------|
| `--endpoint` | 服务器地址（逗号分隔多个） | `127.0.0.1:6666` |
| `--inet` | 地址类型（ipv4/ipv6/auto） | 自动 |
| `--timeout` | 超时时间（毫秒） | `1000` |
| `--count` | 测试次数 | `10` |
| `--interval` | 测试间隔（毫秒） | `500` |
| `--sequence` | 执行顺序（order/parallel） | `order` |
| `--tags` | 按标签过滤 endpoint（逗号分隔，AND 逻辑） | - |
| `--enc` | 加密密钥（Noise PSK，开启后走 Noise 隧道） | - |
| `--request-method` | 请求方式（get/post；加密时强制 post） | `get` |
| `--view` | 结果视图（simple/tui/json） | `simple` |
| `--debug` | 调试输出（打印请求/响应详情） | `false` |
| `--config` | 配置文件路径 | - |

**隐藏兼容参数**（旧形式，不在 help 中显示，旧脚本可继续使用）：
`--type`、`--target` 及各类型专属 flag（`--port`、`--ping-mode`、`--tcping-mode`、`--method`、`--http-domain`、`--path`、`--ua`、`--ssl`、`--qtype`、`--dns`、`--load-type`、`--coroutine`、`--httpload-preset`）。

> 注：`--noise-port` 已删除——Noise 隧道与主端口共享，服务端按连接自动识别（4 字节 magic），无需单独指定隧道端口。

**Speedtest 参数**：

| 参数 | 说明 | 默认值 |
|------|------|--------|
| `--endpoint` | 服务器地址（可多个） | - |
| `--mode` | 测速模式 | `tcp` |
| `--bidir` | 测速方向：dl/ul/both/pair | `dl` |
| `--dl-concurrency` | 下载并发数 | `5` |
| `--ul-concurrency` | 上传并发数 | `5` |
| `--dl-timeout` | 下载超时（秒） | `10` |
| `--ul-timeout` | 上传超时（秒） | `10` |

**iperf3 内置服务器**：

dping-server 内置 iperf3 服务器功能，无需额外安装 iperf3：

| 特性 | 说明 |
|------|------|
| 平台支持 | linux-amd64, linux-arm64, macos-arm64 |
| 运行时释放 | 二进制提取到 `$TMPDIR/dping-iperf3-v3.21/iperf3` |
| 进程管理 | 进程组隔离，优雅关闭（SIGTERM → SIGKILL） |
| 端口配置 | `iperf3.port: [5201, 5202]`，端口 0 禁用 |
| IPv6 | 自动检测，不支持时降级到 IPv4 |

**服务端配置**：

```yaml
server:
  speedtest:
    port: [6667]
    iperf3:
      port: [5201, 5202]  # 空数组或 [0] 禁用
```

**使用方式**：

iperf3 服务器启动后，可使用标准 iperf3 客户端连接：

```bash
# 测试下载速度
iperf3 -c <server-ip> -p 5201

# 测试上传速度
iperf3 -c <server-ip> -p 5201 -R

# 双向测试
iperf3 -c <server-ip> -p 5201 --bidir
```

### 测速结果展示

`speedtest` 测量 CLI 与 Server 之间的 TCP/UDP 吞吐。下图为 TCP 双向顺序测试，绿色列展示接收方统计，黄色列展示发送方对照值；图中的速度来自当次环境，不作为性能保证。UDP 统计口径与报告缺失处理见 [UDP 测速说明](UDP_SPEEDTEST.md)。

![TCP 双向测速与发送接收统计](screenshot/dping-cli_speedtest.png)

### 文件传输

`remote get` 支持下载服务端文件或由服务端获取的 URL 内容，`remote put` 支持上传本地文件。下图展示通过服务端下载 URL 内容到本地的进度与完成结果。服务端必须启用 Remote，客户端必须通过认证隧道访问；密钥可从客户端配置读取。

![Remote URL 文件下载进度与完成结果](screenshot/dping-cli_remote.png)

### 配置文件

客户端配置文件为 YAML 格式，路径通过 `-c` 或 `--config` 指定。

```yaml
dping-cli:
  probe:
    endpoint:
      - 127.0.0.1:6666
      - 192.168.11.102
      - fd83:11::101
    type: ping
    sequence: order  # order 或 parallel

  speedtest:
    endpoint:
      - 127.0.0.1:6667
      - fd83:11::101
    port: 6667
    mode: tcp
    sequence: order
    data: random
    bidir: dl
    dl-concurrency: 5
    ul-concurrency: 5
    dl-timeout: 10
    ul-timeout: 10
    tweak:
      tcp_recv_buffer: 2097152
      tcp_send_buffer: 2097152
      tcp_nodelay: true
      udp_recv_buffer: 4194304
      udp_send_buffer: 4194304

```

**配置优先级**：命令行参数 > 配置文件 > 环境变量 > 默认值

### 环境变量

服务器和客户端支持通过环境变量自动加载配置文件（当 `-c` 未指定时）：

| 环境变量 | 用途 | 说明 |
|----------|------|------|
| `DPING_SERVER_CONF` | 服务器配置文件路径 | 非空且文件存在时自动作为 `-c` 参数 |
| `DPING_CLI_CONF` | 客户端配置文件路径 | 非空且文件存在时自动作为 `-c` 参数 |

```bash
# 示例
export DPING_SERVER_CONF=/etc/dping/server.yaml
dping-server  # 自动加载配置

export DPING_CLI_CONF=~/.config/dping.yaml
dping-cli probe  # 自动加载配置
```

---

## 各探测类型详细参数

### ping

多节点 ICMP 探测，展示延迟、丢包率与抖动，并可结合 IPv6 和标签筛选节点。

![ICMP Ping 多节点及 IPv6 探测结果](screenshot/dping-cli_probe_ping.png)

ICMP Ping 测试（支持系统 ping 命令或原生 ICMP）。

**请求示例**：

```
GET /?type=ping&target=8.8.8.8&count=10&interval=500&timeout=5000&inet=ipv4&ping_mode=native
```

**请求参数**：

| 参数 | 类型 | 必填 | 默认值 | 说明 |
|------|------|------|--------|------|
| `type` | `String` | 是 | - | 固定为 `ping` |
| `target` | `String` | 是 | - | 目标主机 |
| `count` | `u32` | 否 | `10` | ping 次数 |
| `interval` | `u64` | 否 | `500` | 间隔（毫秒） |
| `timeout` | `u64` | 否 | `1000` | 超时（毫秒） |
| `inet` | `String` | 否 | 自动 | `ipv4` 或 `ipv6` |
| `dns` | `String` | 否 | 系统 DNS | 自定义 DNS 服务器 IP |
| `ping_mode` | `String` | 否 | `"native"` | Ping 模式：`native`（原生 ICMP）或 `os`（系统命令） |

**响应 data**：

```json
{
    "type": "ping",
    "dns_server": "system",
    "resolve_ip": "8.8.8.8",
    "target_ip": "8.8.8.8",
    "ping_mode": "native",
    "content": {
        "avg": 10.5,
        "min": 8.2,
        "max": 15.3,
        "p50": 10.0,
        "p95": 14.5,
        "p99": 15.0,
        "stddev": 2.1,
        "jitter": 3.5,
        "loss": 0.0
    }
}
```

**data 字段**：

| 字段 | 类型 | 说明 |
|------|------|------|
| `type` | `String` | 探测类型 |
| `dns_server` | `String` | DNS 服务器（`"system"` 或自定义 IP） |
| `resolve_ip` | `String` | 解析的 IP（多个用空格分隔） |
| `target_ip` | `String` | 实际连接的目标 IP |
| `ping_mode` | `String` | 使用的 ping 模式 |

**content 字段**：

| 字段 | 类型 | 单位 | 说明 |
|------|------|------|------|
| `avg` | `f64` | ms | 平均响应时间 |
| `min` | `f64` | ms | 最小响应时间 |
| `max` | `f64` | ms | 最大响应时间 |
| `p50` | `f64` | ms | P50 百分位 |
| `p95` | `f64` | ms | P95 百分位 |
| `p99` | `f64` | ms | P99 百分位 |
| `stddev` | `f64` | ms | 标准差 |
| `jitter` | `f64` | ms | 抖动 |
| `loss` | `f64` | % | 丢包率 |

---

### tcping

多节点 TCP 探测结果，截图展示 `syn` 与 `full` 参数下的输出。模式的具体含义以本节说明为准。

![TCPing 多节点探测结果](screenshot/dping-cli_probe_tcping.png)

TCP 连接测试。

**请求示例**：

```
GET /?type=tcping&target=example.com&port=443&count=5&tcping_mode=syn
```

**请求参数**：

| 参数 | 类型 | 必填 | 默认值 | 说明 |
|------|------|------|--------|------|
| `type` | `String` | 是 | - | 固定为 `tcping` |
| `target` | `String` | 是 | - | 目标主机 |
| `port` | `u16` | 否 | `80` | 目标端口 |
| `count` | `u32` | 否 | `10` | 测试次数 |
| `interval` | `u64` | 否 | `500` | 间隔（毫秒） |
| `timeout` | `u64` | 否 | `1000` | 超时（毫秒） |
| `inet` | `String` | 否 | 自动 | `ipv4` 或 `ipv6` |
| `dns` | `String` | 否 | 系统 DNS | 自定义 DNS 服务器 IP |
| `tcping_mode` | `String` | 否 | `"full"` | TCP 模式：`syn`（半连接）或 `full`（完整握手） |

**响应 data**：与 ping 类似，但包含 `tcping_mode` 字段而非 `ping_mode`

---

### httping

比较各节点访问同一 HTTP 目标的耗时，截图分别展示 IPv4 与 IPv6 结果。

![HTTPing IPv4 与 IPv6 探测结果](screenshot/dping-cli_probe_httping.png)

HTTP TTFB（首字节时间）测量。

**请求示例**：

```
GET /?type=httping&target=example.com&port=443&ssl=yes&path=/api&method=GET
```

**请求参数**：

| 参数 | 类型 | 必填 | 默认值 | 说明 |
|------|------|------|--------|------|
| `type` | `String` | 是 | - | 固定为 `httping` |
| `target` | `String` | 是 | - | 目标主机或完整 URL |
| `port` | `u16` | 否 | `80` | 目标端口 |
| `ssl` | `String` | 否 | `"no"` | 使用 HTTPS |
| `method` | `String` | 否 | `"GET"` | HTTP 方法 |
| `http_domain` | `String` | 否 | - | 自定义 Host 头 |
| `path` | `String` | 否 | `"/"` | 请求路径 |
| `ua` | `String` | 否 | `"chrome"` | User-Agent |
| `count` | `u32` | 否 | `10` | 测试次数 |
| `interval` | `u64` | 否 | `500` | 间隔（毫秒） |
| `timeout` | `u64` | 否 | `1000` | 超时（毫秒） |
| `inet` | `String` | 否 | 自动 | `ipv4` 或 `ipv6` |
| `dns` | `String` | 否 | 系统 DNS | 自定义 DNS 服务器 IP |

**target 参数说明**：
- 如果 `target` 包含 `://`，视为完整 URL，自动解析 host、port、ssl
- 否则视为主机名，配合 `port`、`ssl`、`path` 构建 URL

**ua 可选值**：
- `chrome` - Google Chrome
- `safari` - Apple Safari
- `ie` - Internet Explorer

**响应 data**：与 ping 类似（无 ping_mode/tcping_mode 字段）

---

### httpcheck

查看 HTTP 状态码、实际目标 IP 和响应正文摘要。

![HTTPcheck 状态码与响应摘要](screenshot/dping-cli_probe_httpcheck.png)

HTTP 响应检查（获取状态码、响应头、响应体）。

**请求示例**：

```
GET /?type=httpcheck&target=https://example.com/api&ua=chrome&timeout=5000
```

**请求参数**：

| 参数 | 类型 | 必填 | 默认值 | 说明 |
|------|------|------|--------|------|
| `type` | `String` | 是 | - | 固定为 `httpcheck` |
| `target` | `String` | 是 | - | 目标 URL |
| `ua` | `String` | 否 | `"chrome"` | User-Agent |
| `timeout` | `u64` | 否 | `1000` | 超时（毫秒） |
| `inet` | `String` | 否 | 自动 | `ipv4` 或 `ipv6` |
| `dns` | `String` | 否 | 系统 DNS | 自定义 DNS 服务器 IP |

**响应 data**：

```json
{
    "type": "httpcheck",
    "dns_server": "system",
    "resolve_ip": "93.184.216.34",
    "target_ip": "93.184.216.34",
    "content": {
        "status": 200,
        "headers": "content-type: text/html; charset=UTF-8\n...",
        "body": "<!doctype html>..."
    }
}
```

**data 字段**：

| 字段 | 类型 | 说明 |
|------|------|------|
| `type` | `String` | 探测类型 |
| `dns_server` | `String` | DNS 服务器（`"system"` 或自定义 IP） |
| `resolve_ip` | `String` | 解析的 IP（多个用空格分隔） |
| `target_ip` | `String` | 实际连接的目标 IP |

**content 字段**：

| 字段 | 类型 | 说明 |
|------|------|------|
| `status` | `u16` | HTTP 状态码 |
| `headers` | `String` | 响应头（`\n` 分隔） |
| `body` | `String` | 响应体（前 128 字节） |

---

### dns

从不同节点查询 DNS，截图展示 A、AAAA 和 HTTPS 记录。

![DNS 多节点 A、AAAA 与 HTTPS 查询结果](screenshot/dping-cli_probe_dns.png)

DNS 解析查询。

**请求示例**：

```
GET /?type=dns&target=example.com&qtype=A&dns=8.8.8.8
```

**请求参数**：

| 参数 | 类型 | 必填 | 默认值 | 说明 |
|------|------|------|--------|------|
| `type` | `String` | 是 | - | 固定为 `dns` |
| `target` | `String` | 是 | - | 查询域名 |
| `qtype` | `String` | 否 | `"A"` | 查询类型 |
| `dns` | `String` | 否 | 系统 DNS | DNS 服务器地址 |
| `localdns` | `String` | 否 | `"no"` | 使用本地 DNS |
| `timeout` | `u64` | 否 | `1000` | 超时（毫秒） |

**qtype 可选值**：

| 类型 | 说明 |
|------|------|
| `A` | IPv4 地址 |
| `AAAA` | IPv6 地址 |
| `MX` | 邮件交换 |
| `NS` | 域名服务器 |
| `CNAME` | 规范名称 |
| `SOA` | 权威记录 |
| `TXT` | 文本记录 |
| `SRV` | 服务记录 |
| `PTR` | 指针记录 |
| `CAA` | 证书颁发机构授权 |
| `HTTPS` | HTTPS 记录 |
| `SVCB` | 服务绑定 |
| `ANY` | 任意记录 |

**响应 data**：

```json
{
    "type": "dns",
    "dns_server": "8.8.8.8",
    "resolve_ip": "",
    "target_ip": "example.com",
    "content": {
        "type": "A",
        "ttl": 300,
        "cname": "",
        "answer": "93.184.216.34"
    }
}
```

**data 字段**：

| 字段 | 类型 | 说明 |
|------|------|------|
| `type` | `String` | 探测类型 |
| `dns_server` | `String` | DNS 服务器（`"system"` 或自定义 IP） |
| `resolve_ip` | `String` | 解析的 IP（DNS 探测为空） |
| `target_ip` | `String` | 查询的域名 |

**content 字段**：

| 字段 | 类型 | 说明 |
|------|------|------|
| `type` | `String` | 查询类型 |
| `ttl` | `u32` | TTL 值（秒） |
| `cname` | `String` | CNAME 记录（多条用 `\n` 分隔） |
| `answer` | `String` | 最终应答（多条用 `\n` 分隔） |

---

### mtr

路由跟踪（使用系统 mtr 命令）。

**请求示例**：

```
GET /?type=mtr&target=example.com&inet=ipv4
```

**请求参数**：

| 参数 | 类型 | 必填 | 默认值 | 说明 |
|------|------|------|--------|------|
| `type` | `String` | 是 | - | 固定为 `mtr` |
| `target` | `String` | 是 | - | 目标域名或 IP |
| `inet` | `String` | 否 | 自动 | `ipv4` 或 `ipv6` |

**响应 content**：

```json
{
    "report": {
        "mtr": {
            "src": "hostname",
            "dst": "example.com",
            "tos": 0,
            "tests": 10,
            "psize": "64",
            "bitpattern": "0x00"
        },
        "hubs": [
            {
                "count": 1,
                "host": "192.168.1.1",
                "Loss%": 0.0,
                "Snt": 10,
                "Last": 1.263,
                "Avg": 0.985,
                "Best": 0.439,
                "Wrst": 1.31,
                "StDev": 0.265
            }
        ]
    }
}
```

**注意**：mtr 需要 root 权限或 `CAP_NET_RAW` 能力。

---

### sslinfo

比较各节点获取的 TLS 证书颁发者和剩余有效天数。

![TLS 证书颁发者与剩余有效天数](screenshot/dping-cli_probe_sslinfo.png)

SSL 证书信息查询。

**请求示例**：

```
GET /?type=sslinfo&target=example.com&port=443&inet=ipv4
```

**请求参数**：

| 参数 | 类型 | 必填 | 默认值 | 说明 |
|------|------|------|--------|------|
| `type` | `String` | 是 | - | 固定为 `sslinfo` |
| `target` | `String` | 是 | - | 目标域名 |
| `port` | `u16` | 否 | `443` | 目标端口 |
| `inet` | `String` | 否 | 自动 | `ipv4` 或 `ipv6` |
| `dns` | `String` | 否 | 系统 DNS | 自定义 DNS 服务器 IP |

**响应 data**：

```json
{
    "type": "sslinfo",
    "dns_server": "system",
    "resolve_ip": "93.184.216.34",
    "target_ip": "93.184.216.34",
    "content": {
        "issuer": "DigiCert Global G2 TLS RSA SHA256 2020 CA1",
        "domains": "example.com www.example.com",
        "valid_from": "2024-01-15 00:00:00",
        "valid_to": "2025-01-15 23:59:59",
        "valid_days": 206
    }
}
```

**data 字段**：

| 字段 | 类型 | 说明 |
|------|------|------|
| `type` | `String` | 探测类型 |
| `dns_server` | `String` | DNS 服务器（`"system"` 或自定义 IP） |
| `resolve_ip` | `String` | 解析的 IP（空格分隔多个） |
| `target_ip` | `String` | 实际连接的目标 IP |

**content 字段**：

| 字段 | 类型 | 说明 |
|------|------|------|
| `issuer` | `String` | 证书颁发者 |
| `domains` | `String` | 证书域名（空格分隔） |
| `valid_from` | `String` | 生效时间（YYYY-MM-DD HH:MM:SS） |
| `valid_to` | `String` | 失效时间（YYYY-MM-DD HH:MM:SS） |
| `valid_days` | `i64` | 剩余有效天数 |

---

### httpload

比较服务端节点访问 HTTP 下载源的吞吐；这里测量的是 Server 到目标 URL 的路径。

![HTTP 负载测试的多节点下载吞吐](screenshot/dping-cli_probe_httpload.png)

HTTP 下载/上传测速（多协程并发，P95 Mbps）。

**请求示例**：

```
GET /probe?type=httpload&target=http://example.com/file.bin&load_type=download&coroutine=5&timeout=15000
```

**请求参数**：

| 参数 | 类型 | 必填 | 默认值 | 说明 |
|------|------|------|--------|------|
| `type` | `String` | 是 | - | 固定为 `httpload` |
| `target` | `String` | 是 | - | 目标 URL |
| `load_type` | `String` | 否 | `"download"` | `download` 或 `upload`（upload 暂未实现） |
| `coroutine` | `u32` | 否 | `5` | 并发连接数（1-100） |
| `timeout` | `u64` | 否 | `15000` | 测试时长（毫秒，1000-60000） |
| `ua` | `String` | 否 | `"chrome"` | User-Agent 预设 |
| `inet` | `String` | 否 | 自动 | `ipv4` 或 `ipv6` |
| `dns` | `String` | 否 | 系统 DNS | 自定义 DNS 服务器 IP |

**响应 data**：

```json
{
    "type": "httpload",
    "dns_server": "system",
    "resolve_ip": "93.184.216.34",
    "target_ip": "93.184.216.34",
    "content": {
        "load_type": "download",
        "coroutine": 5,
        "duration_ms": 15000,
        "total_bytes": 125829120,
        "avg_mbps": 67.11,
        "p95_mbps": 72.34,
        "p99_mbps": 78.12
    }
}
```

**content 字段**：

| 字段 | 类型 | 说明 |
|------|------|------|
| `load_type` | `String` | 测试类型（download/upload） |
| `coroutine` | `u32` | 并发连接数 |
| `duration_ms` | `u64` | 实际测试时长（毫秒） |
| `total_bytes` | `u64` | 总传输字节数 |
| `avg_mbps` | `f64` | 平均速度（Mbps） |
| `p95_mbps` | `f64` | P95 速度（Mbps，基于每秒采样） |
| `p99_mbps` | `f64` | P99 速度（Mbps） |

**客户端 --httpload-preset 参数**：

当目标（位置参数或 `--target`）未指定时，可使用 `--httpload-preset` 从预设 URL 列表中随机选取：

| preset | 说明 |
|--------|------|
| `cn` | 国内测速 URL（内置默认） |
| `cb` | 海外测速 URL（内置） |
| `sg`/`jp`/`kr`/`us` | 各区域测速 URL（需在配置文件中定义） |

配置文件 `httpload-preset` 会覆盖合并内置预设。

---

## 状态码与错误类型

### HTTP 状态码

服务器始终返回 `200 OK`，业务状态码在响应体的 `status` 字段中。

### 业务状态码

| status | 说明 |
|--------|------|
| `200` | 成功 |
| `500` | 失败（探测错误） |

### 常见错误信息

| 错误信息 | 原因 | 解决方案 |
|----------|------|----------|
| `Unknown probe type: xxx` | 不支持的探测类型 | 检查 `type` 参数值 |
| `Invalid DNS server IP 'xxx': ...` | DNS 服务器地址格式错误 | 使用正确的 IP 地址 |
| `Target is required` | 缺少 target 参数 | 添加 target 参数 |
| `mtr not found` | 系统未安装 mtr | 安装 mtr 包 |
| `ping failed` | ping 命令执行失败 | 检查网络连接和权限 |
| `Connection refused` | 目标端口拒绝连接 | 检查目标服务是否运行 |
| `Connection timed out` | 连接超时 | 增加 timeout 或检查网络 |
| `DNS resolution failed` | DNS 解析失败 | 检查 DNS 服务器和域名 |

### 权限相关错误

| 探测类型 | 所需权限 | 说明 |
|----------|----------|------|
| `ping` (`ping_mode=os`) | 普通用户 | 使用系统 ping 命令 |
| `ping` (`ping_mode=native`) | root 或 CAP_NET_RAW | 原生 ICMP 需要特权 |
| `mtr` | root 或 CAP_NET_RAW | 路由跟踪需要特权 |
| 其他 | 普通用户 | 无特殊要求 |

---

## 附录

### A. 服务器配置完整示例

```yaml
dping-server:
  name: dping-server
  version: "2026.06.22"
  
  network:
    bind-ip:
      - 0.0.0.0
      - "::"
    bind-interface: []
  
  probe:
    port:
      - 6666
      - 16666
  
  speedtest:
    port:
      - 6667
      - 16667
    data: random
    tweak:
      tcp_recv_buffer: 2097152
      tcp_send_buffer: 2097152
      tcp_nodelay: true
      tcp_reuseport: true
      udp_recv_buffer: 4194304
      udp_send_buffer: 4194304
    # iperf3 服务器配置（可选，需配合 iperf3 二进制使用）
    iperf3:
      port:
        - 5201     # iperf3 默认端口
        - 5202     # 多实例端口
        # - 0      # 端口 0 表示禁用该实例
  
```

### B. API 测试

项目包含 Hurl 格式的 API 测试文件，位于 `apitest/` 目录：

```bash
# 运行所有测试
cd apitest
./run-tests.sh

# 运行单个测试
hurl api-ping.hurl
```

---

> 文档生成时间：2026-07-04
> 基于源码版本：2026.07.04
