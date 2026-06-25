# 开发记录

> 记录每次代码提交的变更内容

---

## 2026-06-25 (续)

### dping-cli 重构：api → probe

**变更内容**：
- CLI 子命令 `dping-cli api` 重命名为 `dping-cli probe`
- `Commands::Api(ApiArgs)` → `Commands::Probe(ProbeArgs)`
- `build_api_query()` → `build_probe_query()`，内嵌软容错参数校验
- `render_api_results()` → `render_probe_results()`
- 引入 `dping::params::*` 共享参数校验模块

**软容错规则**：
- `type`：枚举校验 PROBE_TYPES，无效值回退 `ping`
- `count`：clamp(1, 1000)
- `interval`：clamp(10, 60000)
- `timeout`：clamp(100, 300000)
- `tcping_mode`：枚举校验 TCPING_MODES，无效值回退 `full`
- `method`：大小写不敏感 + 枚举校验，无效值回退 `GET`
- `ua`：枚举校验 UA_PRESETS，无效值回退 `chrome`
- `qtype`：枚举校验 DNS_QTYPES，无效值回退 `A`
- `inet`：仅接受 ipv4/v4/ipv6/v6，无效值不传（走自动检测）
- `dns`：必须为合法 IP，无效值不传（回退系统 DNS）
- `path`：不以 `/` 开头自动补全

**修改文件**：
- `crates/dping-cli/src/main.rs`：Api → Probe 重命名，引入 dping::params
- `crates/dping-cli/src/client.rs`：build_api_query → build_probe_query，软容错
- `crates/dping-cli/src/tui.rs`：render_api_results → render_probe_results

### 统一 parse_target 提取到项目级别

**变更内容**：
- `ParsedTarget` 和 `parse_target()` 从 dping-server probes 模块提取到 `src/target.rs`
- dping-server 和 dping-cli 均可复用
- 简化函数签名：`parse_target(target, default_path)` 两个参数

### 统一参数校验提取到项目级别

**变更内容**：
- `clamp_enum()` 和辅助函数提取到 `src/params.rs`
- dping-server 和 dping-cli 均可复用
- 导出：PROBE_TYPES, TCPING_MODES, PING_MODES, HTTP_METHODS, UA_PRESETS, DNS_QTYPES
- 导出：parse_inet, parse_dns, parse_path, parse_method

### 修复 IPv6 SocketAddr 解析

**变更内容**：
- tcping 和 sslinfo 中 IPv6 地址拼接端口时需要方括号
- `format!("{}:{}", ipv6, port)` → `if ip.contains(':') { format!("[{}]:{}", ...) }`

**修改文件**：
- `crates/dping-server/src/probes/tcping.rs`
- `crates/dping-server/src/probes/sslinfo.rs`

### 服务端参数软容错

**变更内容**：
- 所有 16+ 查询参数均支持软容错，无效值回退默认值
- 空配置文件不再崩溃（`-c /dev/null`）

**修改文件**：
- `crates/dping-server/src/main.rs`

---

## 2026-06-25

### 添加根目录 Makefile

**变更内容**：
- 参考 `docs/Makefile` 风格，创建根目录 `Makefile`
- 支持多平台交叉编译：Linux/macOS/Windows × amd64/arm64
- 编译输出命名格式：`dping-server-{os}-{arch}-{version}`

**支持的编译目标**：
- `make linux-x64` - Linux x64 (musl 静态链接)
- `make linux-arm64` - Linux ARM64 (musl 静态链接)
- `make macos-x64` - macOS x64
- `make macos-arm64` - macOS ARM64
- `make windows-x64` - Windows x64
- `make build-linux` - 编译所有 Linux 版本
- `make build-macos` - 编译所有 macOS 版本
- `make build-windows` - 编译所有 Windows 版本
- `make build-all` - 编译所有平台版本
- `make set-version` - 更新版本号为当前日期（同时更新 package 和 workspace.package）

**修改文件**：
- `Makefile`：新建

### 更新 .gitignore

**变更内容**：
- 添加常见忽略规则：`.DS_Store`, `.idea`, `*.swp`, `*.log`, `.codebuddy`

**修改文件**：
- `.gitignore`：更新

### 统一 Cargo.toml 版本管理

**变更内容**：
- 根 package 改为使用 `version.workspace = true`
- 所有 crate（根 package + 子 crate）统一使用 `[workspace.package].version`
- 消除版本不一致问题

**修改文件**：
- `Cargo.toml`：根 package 改为继承 workspace 配置

### httpcheck 添加自定义 DNS 支持

**变更内容**：
- httpcheck 探测现在支持 `dns` 参数指定自定义 DNS 服务器
- 使用 hickory-resolver 解析域名，支持 IPv4/IPv6 查询
- 解析后设置正确的 Host 头发起请求

**使用示例**：
```
GET /?type=httpcheck&target=example.com&dns=8.8.8.8
GET /?type=httpcheck&target=example.com&dns=8.8.8.8&inet=ipv6
```

**修改文件**：
- `crates/dping-server/src/probes/httpcheck.rs`：添加 DNS 解析逻辑

### 统计指标保留 3 位小数

**变更内容**：
- 统计指标（avg/min/max/p50/p95/p99/stddev/jitter/loss）四舍五入保留 3 位小数
- 添加 `round3` 辅助函数：`(value * 1000.0).round() / 1000.0`

**修改文件**：
- `src/stats.rs`：添加 round3 函数，应用到所有统计指标

### client.version 改为读取 User-Agent

**变更内容**：
- API 响应中 `client.version` 从写死的 `"dping-client/2026.06.22"` 改为读取请求头的 User-Agent
- 如果请求没有 User-Agent，则返回 `"dping-client/unknown"`

**修改文件**：
- `crates/dping-server/src/main.rs`：添加 headers 参数，获取 User-Agent

### ping 探测支持原生 ICMP

**变更内容**：
- ping 探测现在支持两种模式：系统 ping 命令（os）和原生 ICMP（native）
- 通过 `ping_mode=os|native` 参数切换，默认使用 native
- 原生 ICMP 使用 libc raw sockets，延迟更低（无需 fork/exec 进程）
- 修复 macOS 上 ping 命令不支持 `-4`/`-6` 标志的问题
- IPv6 使用 `ping6` 命令（不支持 `-W` 参数）
- 系统 ping 模式现在解析输出获取准确 RTT（而非测量命令执行时间）

**使用示例**：
```
GET /?type=ping&target=8.8.8.8&ping_mode=native  # 使用原生 ICMP（默认）
GET /?type=ping&target=8.8.8.8&ping_mode=os      # 使用系统 ping
GET /?type=ping&target=8.8.8.8                   # 默认使用 native
```

**修改文件**：
- `crates/dping-server/src/probes/ping.rs`：添加原生 ICMP 实现，解析系统 ping 输出
- `crates/dping-server/src/probes/mod.rs`：添加 ping_mode 字段
- `crates/dping-server/src/main.rs`：解析 ping_mode 参数

### tcping mode 参数重命名为 tcping_mode

**变更内容**：
- 将 tcping 的 `mode` 参数重命名为 `tcping_mode` 避免歧义
- 移除未使用的 `TcpMode` 枚举（ProbeParams 现在使用 `tcping_mode: String`）
- 添加 tcping_mode 的调试日志

**使用示例**：
```
GET /?type=tcping&target=example.com&port=443&tcping_mode=syn  # SYN 模式
GET /?type=tcping&target=example.com&port=443&tcping_mode=full # Full 模式（默认）
GET /?type=tcping&target=example.com&port=443                  # 默认使用 full
```

**修改文件**：
- `crates/dping-server/src/probes/mod.rs`：移除 TcpMode 枚举
- `crates/dping-server/src/probes/tcping.rs`：添加模式日志
- `crates/dping-server/src/main.rs`：解析 tcping_mode 参数（已完成）
- `crates/dping-cli/src/main.rs`：CLI 参数从 `--mode` 改为 `--tcping-mode`
- `crates/dping-cli/src/client.rs`：查询参数构建使用 `tcping_mode`
- `apitest/api-tcping.hurl`：测试使用 `tcping_mode` 参数
- `docs/api.md`：更新参数文档

### 所有探测类型添加自定义 DNS 支持

**变更内容**：
- 所有探测类型（ping, tcping, httping, httpcheck, sslinfo）支持 `dns` 参数指定自定义 DNS 服务器
- 新增共享 `resolve_host_with_dns()` 函数，统一 DNS 解析逻辑
- 所有响应 content 新增 3 个字段：
  - `dns_server`：使用的 DNS 服务器（"system" 或自定义 IP）
  - `resolve_ip`：解析的 IP 列表（多个用空格分隔）
  - `target_ip`：实际连接的目标 IP
- ping/tcping/httping 响应中 `ping_mode`/`tcping_mode` 默认值也输出

**使用示例**：
```
GET /?type=ping&target=www.baidu.com&dns=8.8.8.8
GET /?type=tcping&target=example.com&port=443&dns=1.1.1.1
GET /?type=httping&target=example.com&dns=8.8.8.8
GET /?type=httpcheck&target=https://example.com&dns=8.8.8.8
GET /?type=sslinfo&target=example.com&dns=8.8.8.8
```

**修改文件**：
- `src/proto.rs`：PingContent/HttpcheckContent/SslinfoContent 添加新字段
- `crates/dping-server/src/probes/mod.rs`：新增 DnsResolveResult 和 resolve_host_with_dns() 函数
- `crates/dping-server/src/probes/ping.rs`：使用共享 DNS 解析函数
- `crates/dping-server/src/probes/tcping.rs`：使用共享 DNS 解析函数
- `crates/dping-server/src/probes/httping.rs`：添加 DNS 解析支持
- `crates/dping-server/src/probes/httpcheck.rs`：重构为使用共享 DNS 解析函数
- `crates/dping-server/src/probes/sslinfo.rs`：重构为使用共享 DNS 解析函数
- `apitest/api-ping.hurl`：添加 DNS 字段断言和自定义 DNS 测试
- `apitest/api-tcping.hurl`：添加 DNS 字段断言和自定义 DNS 测试
- `apitest/api-httping.hurl`：添加 DNS 字段断言和自定义 DNS 测试
- `apitest/api-httpcheck.hurl`：添加 DNS 字段断言和自定义 DNS 测试
- `apitest/api-sslinfo.hurl`：添加 DNS 字段断言和自定义 DNS 测试
- `docs/api.md`：更新所有探测类型文档

### 修复 httping HTTPS SNI 问题

**变更内容**：
- 修复 httping 探测 HTTPS 连接失败（loss 100%）的问题
- 当使用域名+端口或完整 URL 进行 HTTPS 测试时，TLS 握手因 SNI 错误而失败
- 根本原因：reqwest 使用 IP 地址直接连接，导致 TLS SNI 为 IP 而非域名

**修复方案**：
1. URL 构建使用原始域名（而非 IP）确保正确的 TLS SNI
2. 使用 `reqwest::ClientBuilder::resolve()` 方法将域名映射到解析的 IP
3. 当 target 是完整 URL 时，从 URL 中提取端口
4. 映射所有解析的 IP（IPv4/IPv6）而不仅是第一个

**使用示例**：
```
GET /?type=httping&target=www.baidu.com&port=443&ssl=yes  # 之前失败，现在正常
GET /?type=httping&target=https://www.qq.com              # 之前失败，现在正常
```

**修改文件**：
- `crates/dping-server/src/probes/httping.rs`：重构 URL 构建和 DNS 解析逻辑

### 修复 Makefile VERSION 提取

**变更内容**：
- 修复 `make` 命令失败的问题
- 当 Cargo.toml 使用 `version.workspace = true` 时，VERSION 变量被错误设置为 "true"
- 根本原因：`grep '^version'` 匹配到 `version.workspace = true` 而非 `version = "2026.6.25"`

**修复方案**：
- 改为 `grep '^version = "'` 只匹配带引号的版本字符串

**修改文件**：
- `Makefile`：修改 VERSION 变量提取命令

### API 响应结构重构（元数据字段移至 data 级别）

**变更内容**：
- 将元数据字段（dns_server, resolve_ip, target_ip, ping_mode, tcping_mode）从 `data.content` 移至 `data` 级别
- API 版本从 1 升级到 2
- 移除 content 中的重复元数据字段

**修改文件**：
- `src/proto.rs`：重构 ApiData 结构体，添加 API_VERSION = 2
- `crates/dping-server/src/probes/mod.rs`：ProbeResult 包含元数据字段
- 所有探针文件（ping.rs, tcping.rs, httping.rs, httpcheck.rs, sslinfo.rs）：更新响应构建逻辑
- 所有 apitest/*.hurl：更新断言以匹配新的 data 结构
- `docs/api.md`：更新文档

---

## 2026-06-23

### API 响应结构重构

**变更内容**：
- 将 ApiResponse 从平铺结构改为嵌套结构
- 新增 `ServerInfo` 和 `ClientInfo` 子结构体
- 顶层字段：`status`, `message`, `server`, `client`, `version`, `timestamp`, `data`

**修改文件**：
- `src/proto.rs`：结构体定义
- `crates/dping-server/src/main.rs`：响应构建逻辑
- `apitest/api-ping.hurl`：测试断言更新
- `docs/api.md`：文档更新

**原因**：
- 提高可读性，将相关字段分组
- 更好的扩展性，每个对象可独立扩展
- 符合 REST API 设计惯例

### 文档管理规范建立

**变更内容**：
- 建立文档管理规范：PLAN_0.md（初始版本）、PLAN_CURRENT.md（当前计划）、HISTORY.md（开发记录）
- 删除 `docs/api-review.md`（所有审查问题已解决）

**修改文件**：
- `docs/PLAN.md` → `docs/PLAN_0.md`：重命名，不再修改
- `docs/PLAN_CURRENT.md`：新建，当前计划文档
- `docs/HISTORY.md`：新建，开发记录
- `docs/api-review.md`：删除

**提交记录**：
- `ae3e3a8` refactor: API 响应结构重构（平铺→嵌套）+ 文档管理规范
- `d69a4b0` chore: 删除 docs/PLAN.md（已重命名为 PLAN_0.md）

---
