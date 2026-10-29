# dping 代码 vs PLAN.md 复盘报告

> **历史审查，结论需按当前实现重新验证。** 后续开发修改了多项实现，但不能据此保证所有问题均已解决。
> 保留此文档作为历史记录。当前问题与验收要求见 [重构计划](REFACTOR_PLAN.md)，历次修改见 `HISTORY.md`。
>
> 生成时间：2026-06-22
> 对照基准：`docs/PLAN.md`

---

## 一、严重问题（功能缺失或错误）

### P0-1. SSL 证书有效期是假数据

- **文件**：`crates/dping-server/src/probes/sslinfo.rs:172-187`
- **问题**：`extract_validity()` 返回 `now - 30天` / `now + 335天` 的伪造数据，不是从证书中解析
- **影响**：`valid_from` / `valid_to` / `valid_days` 三个字段全部错误
- **修复**：引入 `x509-parser` crate 正确解析 X.509 证书的 issuer / SAN / validity

### P0-2. DNS CNAME 未提取

- **文件**：`crates/dping-server/src/probes/dns.rs`
- **问题**：所有查询分支硬编码 `cname: String::new()`
- **影响**：PLAN 要求返回 CNAME 记录链（递归结果），实际永远为空
- **修复**：用 hickory-resolver 的 `lookup()` 遍历 records，提取 CNAME 类型记录

### P0-3. SSL issuer/SAN 解析脆弱

- **文件**：`crates/dping-server/src/probes/sslinfo.rs:125-170`
- **问题**：手写字节搜索 DER 编码，极易误匹配或漏匹配
- **修复**：同 P0-1，用 `x509-parser`

---

## 二、中等问题（配置/参数已定义但未使用）

### P1-1. 多 IP/接口绑定 + 源进源出未实现

- **文件**：`crates/dping-server/src/main.rs:118-119`
- **问题**：config 有 `bind_ip` / `bind_interface`，main.rs 只绑定 `0.0.0.0`
- **影响**：多 IP 绑定、源进源出完全缺失

### P1-2. TUI 横向表格未实现

- **文件**：`crates/dping-cli/src/tui.rs`
- **问题**：PLAN 要求多端点横向对比表格，实际是竖向 println
- **影响**：ratatui/crossterm 依赖已加但未使用

### P1-3. localdns 参数缺失

- **文件**：`crates/dping-server/src/probes/mod.rs`
- **问题**：PLAN 第280行 `localdns=[no|yes]`，`ProbeParams` 无此字段

### P1-4. 客户端配置文件不支持

- **文件**：`crates/dping-cli/src/main.rs`
- **问题**：`Cli` 无 `-c` 参数，`ClientConfig` 定义了但从未加载

### P1-5. httping 首字节时间不准确

- **文件**：`crates/dping-server/src/probes/httping.rs:53-55`
- **问题**：`send().await` 返回时响应头已完整收到，不是首字节时间
- **修复**：用 reqwest stream 模式测第一个字节

### P1-6. sslinfo 的 inet 参数被忽略

- **文件**：`crates/dping-server/src/probes/sslinfo.rs:46`
- **问题**：`_inet` 带下划线丢弃，没按 IPv4/v6 过滤

### P1-7. Probe server 只绑定 IPv4

- **文件**：`crates/dping-server/src/main.rs:119`
- **问题**：`0.0.0.0` 只监听 IPv4，PLAN 要求双栈

---

## 三、小问题

### P2-1. speedtest 客户端并发/超时参数全被忽略

- **文件**：`crates/dping-cli/src/client.rs:152-267`
- **问题**：`dl_concurrency` / `ul_concurrency` / `dl_timeout` / `ul_timeout` 未使用，单连接

### P2-2. DNS 默认 qtype 分支硬编码 RecordType::A

- **文件**：`crates/dping-server/src/probes/dns.rs:87`
- **问题**：传 CNAME/SOA/NS/SRV 会强制查 A 记录

### P2-3. httping URL 拼装不一致

- **文件**：`crates/dping-server/src/probes/httping.rs:9-20`
- **问题**：`host_header` 用 `host_str()`，URL 用 `authority()`，含端口时不一致

### P2-4. UDP speedtest UPLOAD 逻辑缺陷

- **文件**：`crates/dping-server/src/speedtest/udp_server.rs:79-92`
- **问题**：`receive_udp_data` 绑定随机端口等待，客户端 UPLOAD 数据发到原端口

### P2-5. Config enum YAML 结构不匹配

- **文件**：`src/config.rs:248-253`
- **问题**：PLAN 顶层 key 是 `dping-server:` / `dping-cli:`，代码用 `server` / `client`

### P2-6. tcp_reuseport 未实现

- **文件**：`crates/dping-server/src/speedtest/tcp_server.rs`

### P2-7. httpcheck 的 inet 参数未传递

### P2-8. sslinfo 端口默认值应为 443

---

## 四、符合 PLAN 的部分（确认 OK）

| 模块 | 状态 |
|------|------|
| 8种探测类型全部存在 | OK |
| C/S 架构（dping-server + dping-cli） | OK |
| 工厂模式配置（CLI > YAML > 默认值）server 端 | OK |
| API 通用响应格式（13个字段全齐） | OK |
| ping/tcping/httping 统计指标（9项全齐） | OK |
| httpcheck body 常量抽离（128字节） | OK |
| mtr 调用系统命令 + JSON 捕获 | OK |
| speedtest TCP/UDP + 多连接 + socket 调优（server） | OK |
| 环境自检（OS/内核/CPU/内存/虚拟化/mtr 软报错） | OK |
| nattest 占位 | OK |
| hickory-dns / reqwest / tokio / rustls 技术选型 | OK |

---

## 五、优先修复建议

| 优先级 | 问题 | 工作量 |
|--------|------|--------|
| P0 | SSL 证书解析假数据 → x509-parser | 2h |
| P0 | DNS CNAME 未提取 | 1h |
| P1 | TUI 横向表格（ratatui） | 3h |
| P1 | 多 IP 绑定 + 源进源出 | 4h |
| P1 | localdns 参数 | 1h |
| P1 | 客户端配置文件加载 | 1h |
| P1 | httping 真正首字节时间 | 1h |
| P1 | Probe server IPv6 双栈绑定 | 0.5h |
| P2 | speedtest 客户端并发连接 | 2h |
| P2 | DNS qtype 通用解析 | 0.5h |
| P2 | UDP speedtest UPLOAD 修复 | 1h |
| P2 | Config YAML 结构修复 | 0.5h |
