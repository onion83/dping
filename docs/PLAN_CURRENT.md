# 项目名 dping - 分布式拨测 - 当前计划

> 2026-11-30 发布整理：本文保留历史基线与决策上下文，部分问题已在当前工作树调整；当前使用方式及迁移事项见 [README](../README.md) 和 [发布变更](RELEASE_NOTES.md)。历史失败记录不代表当前验证结果。

> 2026-10-29：本轮重构以 [重构问题清单与实施计划](REFACTOR_PLAN.md) 为当前工作入口。下文保留历史计划与设计，不能作为当前实现或测试通过的证明。

> 本文档为当前开发计划，记录最新想法和进展。
> 历史版本见 `PLAN_0.md`（初始版本，不再修改）。

---

## 更新日志

### 2026-10-30：本轮收尾

- 本轮提交仅包含 UDP 统计、会话处理和弱网部分结果修复，以及分析/交接文档。详情见 [UDP 测速说明](UDP_SPEEDTEST.md)、[构建与发布审查](DEPLOYMENT.md) 和 [开发记录](HISTORY.md)。
- 缺失最终 RESULT 仅警告，不再把整次测速判失败；无报告时尾部丢包未知，上传 PROG 为部分值。
- 代码审查清单不等于全部批准实施：安全改造、目录重构、CI/CD、发布架构暂缓；误操作产生的改动不纳入本轮 UDP 提交。
- Makefile/Ansible 仅作只读审查；`make dist` 会部署 Server，但不会构建 Linux CLI。任何后续发布需先确认产物与本地未提交差异。

### 2026-09-21
- **UDP 测速热路径优化（refactor/optimize-2026-08 分支）**：
  - 消除两端发送循环的每包死 memcpy（客户端全零→全零、服务端 chunk 复制移出循环），高 pps 下每秒省上 GB 无效内存带宽
  - jitter 采样口径统一为 1/64（客户端原先每包一次 `Instant::now()`，与服务端不一致）
  - 服务端发送循环两次时钟调用合并为一次
  - 修复 channel 满误杀 upload session：`Full` 只丢包（seq gap 自动计入 lost），仅 `Closed` 移除
  - 冒烟验证：dl 1206 Mbps / ul 2057 Mbps / pair 正常
- **UDP 测速遗留观察（低优先级）**：upload 转发每包 `to_vec()` 堆分配（可 buffer 池）；DOWNLOAD 无 per-peer 并发上限；`udp_download` lost/total 混合口径；握手 `wait_buf` 2048 截断风险（packet_size >2040 时）
- **版本号** 2026.8.26 → 2026.9.21

### 2026-08-26
- **代码优化重构（refactor/optimize-2026-08 分支）**：
  - ✅ 完成 2026-07-18 遗留项「client.rs 测速分支（dl/ul/both/pair × TCP/UDP）模板重复」：提取 `bytes_to_mbps`，TCP/UDP 测速 8 分支行为等价重写，净 -214 行
  - 服务端 63 处 `unwrap()` 治理：安全常量改 `expect()` 带上下文，可失败路径改 `unwrap_or`/match 容错
  - 提取 `extract_request_meta` / `make_api_response` 公共响应构建；review 自查发现并修复路径前缀回归（shell 错误响应 `client.request` 曾被错误改为 `/?` 前缀，已恢复 `/shell?`）
  - `apitest/test-report.md` 加入 .gitignore
- **发现预先存在问题（未修复，待决策）**：`api-unlock.hurl` 断言 `total == 1` vs 实际 0——`check_platforms` 静默跳过未知平台使 `detect_platform` 的 "Not implemented" fallback 成为死代码；需决定改测试期望还是删过滤。另 shell/unlock 错误路径 `client.request` 字段无测试覆盖（本次回归逃检原因），建议补断言。
- **版本号** 2026.7.19 → 2026.8.26

### 2026-07-20
- **unlock 功能更新（feature/noise-http-transport 分支）**：
  - 同步上游 MediaUnlockTest v1.9.7，新增 7 个 AI 平台检测：Poe, Mistral, Grok, Coze, DeepSeek, Kimi, Dola
  - 新增全球平台 X (formerly Twitter) 检测
  - 增强 Perplexity WAF 封锁检测（403 → Banned），新增 451 状态码处理
  - 重写 Max 检测逻辑：3 步 API 流程（token → bootstrap 区域 → playback VPN 检测）
  - 重写 SlingTV 检测逻辑：使用 geo API（https://p-geo.movetv.com/geo）+ 3 字母国家代码转换
  - 移除已下线服务：Clip TV, Optus Sports, DMM TV（合并到 DMM）
  - 更新平台注册表：新增 8 个平台条目 + 10 个别名，移除 3 个平台条目

### 2026-07-19
- **probe CLI 子命令化重构（feature/noise-http-transport 分支）**：
  - 新形式 `dping-cli probe <类型> <目标> [选项]`（如 `probe ping www.sina.com.cn --ping-mode os --count 1`），8 个强类型子命令（ping/tcping/httping/httpcheck/dns/mtr/sslinfo/httpload），`--help` 只显示该类型相关参数。
  - 兼容保留：旧形式 `--type/--target` 及各类型专属 flag 全部保留为**隐藏参数**，旧脚本零改动可跑。
  - 优先级链：子命令 > `--type`/`--target` > 配置文件 > 程序默认；类型专属参数同理（子命令 > 旧 flag > 配置）。
  - 公共参数（endpoint/count/interval/timeout/inet/sequence/tags/enc/view 等）改为 clap `global=true`，子命令前后均可写。
  - 新增校验：target 任何形式都为空时直接报错退出（httpload 例外，回退预设 URL）；`--endpoint` 含空值、tag 过滤后无 endpoint 也直接报错。
  - speedtest/unlock/shell/remote 模块不动；API 端与配置文件结构不变。
- **死参数清理（同日跟进）**：删除已失效的 `--noise-port`（隧道与主端口共享后 CLI 端纯死参数，5 处 flag + 4 个函数签名 + `tunnel_endpoint()` 整体移除，breaking）；`--request-method` 保留；清理隧道请求的无用 `Accept: */*` header 及 debug 输出中的空 `Headers: {}` 块。

### 2026-07-18
- **全项目 review + 安全加固 + X-Enc 移除（feature/noise-http-transport 分支）**：
  - 加密架构定型：加密唯一化为 **Noise transport 隧道**（单端口 4 字节 magic 自动识别明文/隧道）；legacy `X-Enc` 应用层加密**整体移除**（含 remote 文件传输的 seal_stream 大文件加密路径），携 X-Enc 头请求返回 400。
  - UDP 测速协议变更：**强制 challenge 防伪放大**（token 绑定 peer 地址），不再兼容旧客户端，两端须同步升级。
  - 高危修复：listener slowloris（惰性握手）、NoiseStream poll_write 帧重复、帧长上限、密钥日志泄露、>2MB 上传 413、shell pre_exec 非 fork-safe、iperf3 /tmp 提权、remote 路径穿越与头注入 panic、CLI 下载文件名穿越。
  - 安全门禁：未配 `encrypt.key` 且非回环绑定时强制禁用 shell/remote。
  - release 移除 `panic="abort"`；删除未使用依赖 ratatui/crossterm。
  - 详见 `HISTORY.md` 2026-07-18 两条记录；加密文档以 `docs/ENCRYPTION.md` 为准。
- **剩余待改进（承接 2026-07-12 清单）**：
  - Phase 6：端到端集成测试、Alpine Docker 镜像、NAT 真正落地、环境检查 stderr 分离
  - 旧版计划中的 C-3~C-7（chacha20 时代问题）随 X-Enc 移除自然消失
  - client.rs 测速分支（dl/ul/both/pair × TCP/UDP）模板重复，可做结构化重构
  - untagged `ProbeContent` 改显式 type tag（涉及 wire 兼容，暂缓）

### 2026-07-12
- **代码质量修复（fix/code-quality 分支，已提交）**：
  - 加密层硬化：C-1 nonce 改用 `getrandom`（OS 熵 CSPRNG）替代 `fastrand`，消除 nonce 复用风险；C-2 `decrypt_bytes` 加 64MiB 解压上限防 zip-bomb；C-8 解密失败明确报错不再吞错；新增 nonce 唯一性回归测试
  - 关键 bug 修复：probe/unlock/shell 的 HTTP 状态码原硬编码 200，真实错误只写在 JSON `status` 字段；现跟随 `response.status`，错误响应真正返回 500/403（含加密路径）
  - 探测模块：P-1 tcping 异步化；P-2 sslinfo/dns 连接加超时、`resolve_host_with_dns` 对 IP 字面量短路直返（修复 search-domain 泄漏导致的非确定性 200/500）；P-3 ping 复用 `PingClient`
  - apitest 完善：新增 `api-probe-errors.hurl`（6 个本地确定性负向用例，6/6 通过）；修复 `run-tests.sh` 的 `--probe-port`→`--port`；强化成功用例断言；修正 api-dns/api-sslinfo/api-unlock 的遗留断言 bug
- **剩余待改进（已记录，未处理）**：
  - C-3 HKDF/SHA-256 密钥派生（当前 `derive_key` 短口令重复填充熵极低）
  - C-4/C-5/C-6/C-7：无算法协商头、遗留 base64 死代码、加密「默认 Follow」半残、无 AAD 绑定上下文
  - P-4 主机名目标仍受 search-domain 影响；P-5 MTR 需 root；P-7 NAT test 仍是占位
  - S-2/S-3/S-4 测速精度与清理；U-1~U-3 解锁模块逐平台校准
  - Phase 6：端到端集成测试、Alpine Docker 镜像、NAT 真正落地、环境检查 stderr 分离
  - apitest：加密往返用例仍禁用（需加密服务端 + 预加密请求体）；unlock 功能用例依赖外网

### 2026-07-06
- **远程 Shell 命令批量执行功能**：
  - 新增 `/shell` API 端点，支持 GET 和 POST（加密）请求
  - 配置系统：`ShellServerConfig` 包含 `enable` (默认 false)、`timeout` (默认 30s) 和 `user` (可选)
  - 安全机制：未启用时返回 403 Forbidden
  - 进程管理：`ShellManager` + `setsid()` 进程组隔离，服务器退出自动清理子进程
  - 用户切换：支持配置 `user` 字段指定执行用户（需要 dping-server 以 root 运行）
  - CLI 子命令：`dping-cli shell "命令"` 支持批量执行到多个服务器
  - 结果渲染：简单视图显示每个服务器的标签、stdout/stderr/exit_code
  - 使用场景：批量服务器管理、状态检查、配置部署

### 2026-07-04
- **内置 iperf3 服务器功能**：
  - 使用 `include_bytes!` 打包平台特定 iperf3 二进制文件（linux-amd64/arm64、macos-arm64）
  - 运行时释放到临时目录（`$TMPDIR/dping-iperf3-v3.21/iperf3`），带版本号避免旧版本残留
  - 配置系统扩展：`SpeedtestServerConfig` 新增 `iperf3` 字段，支持端口列表配置
  - 子进程管理：端口占用检测、自动启动 `iperf3 -s -p <port>` 子进程
  - 平台支持检查：不支持的平台跳过 iperf3 服务器启动，日志警告
  - 配置示例：`iperf3.port: [5201, 5202]`
- **iperf3 进程管理修复**（4 个 bug）：
  1. **TOCTOU 竞态**：移除 `is_port_available()`，改为 `spawn_and_verify()` — spawn 后 300ms 检查进程存活状态
  2. **IPv6 检测 bug**：不支持 IPv6 时传 `-B 0.0.0.0` 给 iperf3，避免所有端口被跳过
  3. **进程组隔离**：`pre_exec(|| setsid())` 创建独立进程组，`kill(-pgid, SIGTERM/SIGKILL)` 杀死整个进程组
  4. **SIGTERM 处理**：`tokio::select!` 同时监听 SIGINT 和 SIGTERM，确保 `kill <pid>` 也能触发优雅关闭
- **优雅关闭**：三阶段 — SIGTERM → 等待 2s → SIGKILL + `wait()` 回收僵尸进程

### 2026-07-03
- **Speedtest 配置文件读取修复**：
  - `SpeedtestClientConfig` 添加 `#[serde(rename_all = "kebab-case")]`，修复 YAML 中 `dl-concurrency` 等字段无法映射到 Rust `dl_concurrency`
  - `SpeedtestArgs` 7 个字段从 clap `default_value` 改为 `Option<T>`，实现 CLI > config > default 优先级
  - 新增 `[config]` debug 日志，`--debug` 时显示最终合并后的参数值
- **Debug 日志门控**：
  - `SystemTuningGuard` 添加 `debug: bool` 字段，所有 `[tuning]` 和 `[warn]` 消息默认隐藏
  - 只有 `--debug` 时才显示内核调优信息
- **IPv6 自适应**：
  - 修复 `hostname:port` 被误判为 IPv6 地址的 bug（`endpoint.contains(':')` + `endpoint.contains('.')` 区分）
  - 只有 AAAA 记录的域名（如 `ipv6.node.example.com`）自动解析为 IPv6 连接
- **TUI 标题格式优化**：
  - 从 `Action: dping Type: speedtest` 改为 `Model: probe Action: speedtest | Conc: dl/ul Timeout: dl/ul`
  - 新增 `--debug` 输出最终合并的配置参数

### 2026-06-30
- **媒体解锁检测（unlock）完整实现**：
  - 全部 179 个规范平台检测实现（29 个别名通过 server.yaml 兼容）
  - 新增 5 个检测模块：extras.rs, misc.rs, na_more.rs, remaining.rs, remaining_complex.rs
  - 平台注册表 `PlatformMeta` 添加 `is_alias` 字段，`platform_alias!` 宏标记别名
  - 修复 `dping-cli unlock` 输出重复条目：`all_platform_names()`、`platforms_by_catalog()`、`platforms_by_region()` 过滤别名
  - CLI 平台名验证：Levenshtein 模糊匹配建议（距离 ≤ 3）
  - 删除 4 个死代码 case-variant 别名（`get_platform_meta` 大小写不敏感查找已覆盖）
  - server.yaml 平台列表一致性修复（168 个平台）
  - 按 catalog 分组：video/tv/music/anime/sports/gaming/ai/misc
  - 按 region 分组：global/hk/tw/jp/kr/na/sa/eu/af/sea/oceania

**unlock 命令用法**：
```bash
# 检查所有平台（默认）
dping-cli unlock --endpoint 127.0.0.1:6666

# 指定平台
dping-cli unlock --platform Netflix,TikTok,ChatGPT

# 按分组
dping-cli unlock --platform-group ai,global

# 按地区
dping-cli unlock --region hk,tw,jp

# 列出所有支持的平台
dping-cli unlock --list-platform

# 并发 + 超时
dping-cli unlock --coroutine 30 --timeout 10

# 加密通信
dping-cli unlock --enc REPLACE_WITH_A_LONG_RANDOM_SECRET

# JSON 输出
dping-cli unlock --view json
```

**API 端点**：
- `GET /unlock?platforms=Netflix,TikTok&coroutine=5&timeout=10`
- `POST /unlock`（JSON body 或加密 octet-stream）

### 2026-06-29
- **大版本更新**：
  - 项目级代码审查修复 17 项（UDP speedtest bug、jitter 统计、handler 重复代码等）
  - 加密通信重构（raw octet-stream + zstd 压缩，chacha20poly1305 0.11 适配）
  - 新增 httpload 探测类型（多协程下载测速，P95 Mbps，--httpload-preset 预设 URL）
  - UI/UX 全面优化（字段顺序、jq 配色、表格视图、json view）
  - Makefile 新增 make dist（编译 + Ansible 部署）

### 2026-06-27 (续5)
- **项目级代码审查修复（11 项）**：
  - 🔴 UDP speedtest 服务端修复（Arc 重构 + 端口匹配 + 移除 break）
  - 🔴 jitter 统计修复（基于原始时间序列）
  - 🔴 加密文档全面更新（/api→/probe，api:→probe:，enc_key→encrypt.key）
  - 🔴 Hurl 测试路由修复（/?→/probe?）
  - 🟡 UDP 客户端移除 100 包上限（改 DONE 标记）
  - 🟡 TCP speedtest 支持 bind_ip 配置
  - 🟡 localdns 参数实现（localdns=yes 用系统 DNS）
  - 🟡 config serde default 与 Default impl 一致
  - 🟡 api.md 错误响应示例更新（content: null）
  - 🟡 TODO.md 描述更新

### 2026-06-27 (续4)
- **代码审查修复（7 项 Issue）**：
  - 🔴 消除 main.rs handler 重复代码 ~200 行（提取 `build_probe_params`、`build_probe_response`、`parse_encrypted_body`）
  - 🔴 错误响应 `content` 从硬编码 `PingContent` 改为 `Option<ProbeContent>`（None 时 JSON 为 null）
  - 🟡 `build_probe_query` 使用 `url::form_urlencoded` 正确编码 URL
  - 🟡 CLI `--ping-mode` 帮助文本修正
  - 🟡 `do_ping_system` 使用 `params.timeout_ms`（平台区分 Linux/macOS）
  - 🟡 `tui.rs` 新增 `truncate_chars()` 修复多字节 UTF-8 字符切片 panic
  - 🟡 speedtest latency 实际测量 TCP 连接耗时

### 2026-06-27 (续3)
- **icmp 探测类型合并**：删除 `icmp.rs`，将 `icmp` 作为 `ping` 的别名（强制 `ping_mode=native`），消除重复代码
- **API 文档清理**：
  - 删除"向后兼容"章节（旧参数别名已全部清除）
  - 删除"旧 API（已废弃）"示例代码
  - 删除 `nattest` 探测类型和配置示例
  - 更新探测 API 路径：移除已删除的 `/` 路由，只保留 `/probe`
  - 更新 `icmp` 说明为 `ping` 的别名
- **README.md 更新**：
  - 修复架构图：移除 `nattest(占位)`
  - 更新探测类型表：添加 `icmp` 类型，更新 `ping` 描述
  - 修复服务器启动命令：`--probe-server-port` → `--probe-port`
  - 修复探测命令：`api` 子命令 → `probe`，`--host` → `--target`
  - 修复配置文件示例：`probe-server` → `probe`，`speedtest-server` → `speedtest`

### 2026-06-27 (续2)
- **Linux 原生 ICMP 修复**：`SOCK_DGRAM` → `SOCK_RAW`，修复 Linux 内核覆盖 ICMP identifier 导致 100% 丢包
- **IPv6 双栈绑定修复**：新增 `is_ipv6_supported()` 探测，避免 `0.0.0.0` + `[::]` 端口冲突
- **安全加固**：探测端点 `/api` → `/probe`，未注册路径返回 403 Forbidden
- **配置字段重命名**：`probe-server` → `probe`，`speedtest-server` → `speedtest`
- **环境变量自动加载**：`DPING_SERVER_CONF`/`DPING_CLI_CONF` 非空且文件存在时自动读取
- **子进程超时保护**：ping 4 秒、mtr 10 秒硬超时，防止外部命令挂起
- **Speedtest 端口 0 禁用**：端口配置为 0 时跳过，全部为 0 则禁用 speedtest 服务
- **Simple 视图修复**：TUI `render_simple_ping` 读取 `data.ping_mode` 而非 `data.content.ping_mode`
- **加密响应加密修复**：服务器收到加密请求时，响应也必须加密返回（之前返回明文，严重安全漏洞）
  - 服务器端：`handle_probe_encrypted` 在响应构建后用 `crypto::encrypt_to_base64` 加密，返回 `{"data": "..."}` + `X-Enc: chacha20`
  - 客户端：`probe_single_post` 检测 `X-Enc` 响应头并自动解密，debug 输出显示明文
  - 测试脚本：清除 `DPING_SERVER_CONF` 环境变量，修复 `--probe-server-port` → `--probe-port`

### 2026-06-27 (续)
- 修复 dping-cli 配置文件读取：配置文件中的 `type`、`sequence`、`target` 等参数现在能正确覆盖默认值
- `ProbeClientConfig` 添加 16 个可配置字段（target, count, interval, timeout, port, view 等）
- CLI `ProbeArgs` 改为 `Option<T>`，实现 CLI > config > default 优先级
- `Config` enum Box 化，修复 clippy `large_enum_variant` 警告
- endpoint 端口自动补全：缺少端口时自动添加 `:6666`
- **endpoint 别名支持**：格式 `地址|[别名]`，TUI 结果视图显示别名
- **视图模式**：`--view` 参数支持 `simple`（默认）和 `tui` 两种模式
  - simple: 简洁单行显示 `LABEL => P95 / 丢包率 / 抖动`
  - tui: 原有横向表格视图

### 2026-06-27
- 修复加密测试：移除 JSON body 中的行内注释（Hurl 中 `#` 被当作注释）
- 添加 X-Enc 头验证：不支持的加密算法返回 400 错误
- 简化 MTR 测试：适配非 root 环境（MTR 需要 root 权限）
- 修复 health 端点断言：`$.server` 返回主机名
- 所有 API 测试通过（9 个测试文件）

### 2026-06-26
- 实现 ChaCha20-Poly1305 加密通信功能
- 新增 `src/crypto.rs` 模块：加密/解密核心实现
- 新增 `EncryptConfig` 配置：支持服务器端加密配置
- 简化加密配置：移除 `enabled` 字段，改为 `EncryptMode` 枚举（`yes`/`no`/`follow`）
- 服务器端 `/api` 端点支持 POST + 加密请求
- 客户端新增 `--enc` 参数支持加密发送
- 客户端新增 `--debug` 参数：打印请求/响应详细信息（支持多 endpoint）
- 修复服务器配置文件解析：支持 `dping-server:` 包装格式
- 完全向后兼容：现有 GET 请求不受影响
- 新增加密通信测试用例和文档
- 将 `api-server` 重命名为 `probe-server` 以保持语义一致
- 更新所有相关配置、文档和命令行参数

### 2026-06-25 (续2)
- dping-cli 重构：`api` 命令重命名为 `probe`
- `build_api_query()` → `build_probe_query()`，CLI 端也应用软容错
- `render_api_results()` → `render_probe_results()`
- 统一 `parse_target` 提取到 `src/target.rs` 项目级别，dping-server/dping-cli 复用
- 统一参数校验 `clamp_enum` 提取到 `src/params.rs` 项目级别
- 修复 IPv6 SocketAddr 解析：tcping/sslinfo 中需要 `[brackets]`
- 服务端参数软容错：16+ 参数全部支持无效值回退默认值
- 文档更新：HISTORY.md/PLAN_CURRENT.md 最新日期在前

### 2026-06-25 (续)
- 修复 httping HTTPS SNI 问题：使用 reqwest resolve() 确保 TLS 握手使用域名而非 IP
- 修复 Makefile VERSION 提取：当 version.workspace = true 存在时，grep 匹配错误
- API 响应结构重构：元数据字段（dns_server, resolve_ip, target_ip, ping_mode, tcping_mode）移至 data 级别
- API 版本从 1 升级到 2
- 更新所有 Hurl 测试文件以匹配新的 data 结构

### 2026-06-25
- 添加根目录 Makefile，支持多平台交叉编译
- 编译输出命名格式：`dping-server-{os}-{arch}-{version}`
- ping 探测支持原生 ICMP（`ping_mode=native`），延迟更低
- 修复 macOS 上 ping 命令不支持 `-4`/`-6` 标志的问题
- 统计指标保留 3 位小数
- client.version 改为读取请求 User-Agent
- tcping mode 参数重命名为 `tcping_mode=syn|full` 避免歧义
- ping 探测支持 `ping_mode=os|native` 切换系统命令和原生 ICMP
- 所有探测类型（ping/tcping/httping/httpcheck/sslinfo）支持 `dns` 参数指定自定义 DNS 服务器
- 所有响应 content 新增 `dns_server`/`resolve_ip`/`target_ip` 字段

### 2026-06-23
- API 响应结构重构：平铺 → 嵌套（server/client 对象）
- 新建此文档，从 PLAN_0.md 分离

---

# 项目概述

* 创世时间：2026-06-22
* 项目名称：dping (分布式拨测)

# 项目概述
计划开发一个分布式的网络拨测服务，核心功能为提供某个运行环境下的网络调试服务，

- icmp ping (type: ping)
- tcp ping  (type: tcping)
- http ping (type: httping)
- http check  (type: httpcheck)
- dns 结果解析 (type: dns)
- mtr 路由查询 (type: mtr)
- ssl ssl证书查询功能 (type: sslinfo)
- speedtest 服务器/客户端之间基于 tcp/udp 测速功能 (type: speedtest)
- nattest 客户端 nat 类型测试 (type: nattest)

# 开发准备：
- 开发环境为：macOS （arm64） + orbstack
- 容器环境为：apline（最新版）
- 开发语言：rust（最新稳定版）
- 准备好相关环境并在容器内安装相关所需软件如：rust 编译器
- `暂时在 macbook 上开发，先不考虑容器或者跨平台环境`

# 核心架构：
- `c/s 架构`，客户端发送请求，服务端返回结果、测速负载数据,客户端汇总展示结果
- `probe-server` 采用标准 http 协议进行通讯，可选简单加密
- `speedtest-server` 采用普通的 tcp/udp 连接,支持多线程连接
- `nattest-server` 客户端 nat 类型测试（`暂不实现`），可以先文件/类名占位
- 服务端程序名：`dping-server`，客户端程序名: `dping-cli`，客户端和服务器端源代码都在同一个项目`dping`内

## 服务器端：

### 设计要点：
* 需要同时支持 ipv4/v6, 支持绑定多个 IP、多个网络接口（--network-bind-ip 192.168.11.100 --network-bind-interface eth0,eth1），要求源进源出
* 新建一个 http server (probe-server)、默认端口为 `6666`  (--probe-server-port 6666,16666)
* 新建一个 tcp/udp server (speedtest-server) 监听 `6667` 管理端口 (--speedtest-server-port 6667,16667)
* 其它关键实现需要参考 yaml 格式的 `服务器参数配置` 定义，配置文件为非必选，可以通过 (-c server.yaml) 的路径传入，
* 服务器端、客户端均需要设计为`工厂模式`，核心参数可由配置文件、命令行参数所覆盖，优先级为: `命令行参数 > 配置文件 > 默认值`
* 客户端请求为 GET，probe-server 返回 json 格式，通用部分参考 json 格式的 `服务端 API 通用响应部分` 定义：

```yaml
### 服务器参数配置 ###
dping-server:
  name: dping-server  # 默认，服务器名称, 可在 probe-server 的 Response Header `Server` 字段输出，例如 `Server: dping-server/2026.06.22`
  version: 2026.06.22 # 默认，服务器版本，同上
  network:            # 网络配置
    bind-ip:          # 可选，绑定 ip  (可多个，源进源出，默认不设置）
      - 192.168.11.100
      - 192.168.11.101
      - 2400:3200::1
      - 0.0.0.0
      - ::
    bind-interface:   # 可选，绑定网络接口 (可多个，源进源出、默认不设置）
      - eth1
      - eth2
  probe:              # probe-server（原 probe-server）
     port:            # 可选，绑定端口 (可多个，默认 6666）
      - 6666
      - 16666
        key: "REPLACE_WITH_A_LONG_RANDOM_SECRET"  # 加密密钥，和客户端必须一致
  speedtest:          # speedtest-server（原 speedtest-server）
      port:          # 测速服务器端口, 可选，绑定端口 (可多个，默认 6667），0 表示禁用
       - 6667           
       - 16667
      data: zero                 # 下行数据类型, 支持 "zero" 和 "random", 默认 "random"
      tweak:                     # 可选，网络性能调整
        tcp_recv_buffer: 2097152 # tcp 读缓冲，单位字节，默认不设置
        tcp_send_buffer: 2097152 # tcp 写缓冲，单位字节，默认不设置
        tcp_nodelay: yes         # TCP_NODELAY，默认不设置
        tcp_reuseport: yes       # tcp_reuseport 默认不设置
        udp_recv_buffer: 4194304 # udp 读缓冲，单位字节，默认不设置
        tcp_send_buffer: 4194304 # udp 写缓冲，单位字节，默认不设置
  nattest-server:         # nattest-server (暂时不实现）
      port: 
        - 7000
        - 7001
```

```json
### 服务端 API 通用响应部分 ###
{
    "status": 200, #状态码 
    "message": "ok", #状态描述
    "server": {
        "hostname": "server-1",#服务器名称(主机名)
        "wan_ipv4": "8.8.8.8",# 服务器 v4 IP
        "wan_ipv6": "2001:4860:4860::8888",# 服务器 v6 IP
        "lan_ipv4": "172.20.1.1",# 服务器 v4 局域网 IP
        "lan_ipv6": "fe32:1::2" # 服务器 v6 局域网 IP
    },
    "client": {
        "request": "/?type=ping&target=1.2.4.5&inet=ipv6....", #原始查询参数
        "version": "dping-client/2026.06.22" #客户端版本
    },
    "version": 1, # server 版本暂定为 1
    "timestamp": 1782061583, #响应时间戳
    "data": {
         "type": "ping|tcping|httping|httpcheck|dns|mtr|speedtest"
         "content":{}
    }
}
```

### ping | tcping | httping - 检测项的 content 响应,类型、单位见备注()
```json
{
    "content": {
       "avg": 10 # (int) (ms), 平均响应时间
       "min": 1 # (int) (ms), 最小响应时间
       "max": 12 # (int) (ms), 最大响应时间
       "p50": 1 # (int) (ms) 50% percentile
       "p95": 1 # (int) (ms) 95% percentile
       "p99": 1  # (int) (ms) 99% percentile
       "stddev": 1 # (int) (ms), 标准方差
       "jitter": 1 # (int) (ms), 抖动
       "loss": 10 # (int) (%) ,丢包率百分比
       "dns_server": "system" # (string), DNS 服务器 ("system" 或自定义 IP)
       "resolve_ip": "1.1.1.1" # (string), 解析的 IP (多个用空格分隔)
       "target_ip": "1.1.1.1" # (string), 实际连接的目标 IP
       "ping_mode": "native" # (string), ping 模式 (仅 ping 类型)
       "tcping_mode": "full" # (string), tcping 模式 (仅 tcping 类型)
    } 
}
```
设计要点：
  * ping|tcping|httping 三种检测方式要求原生 rust 实现，尽量考虑使用成熟库不要重新造轮子
  * tcping 如果使用了 tcp_syn 的方式，不使用完整 tcp 握手，拿到 act 的时候马上计算结果, 否则需要等待 tcp 握手完成
  * httping 需要完整建连，计算获得首字节速度。ssl 为 1 时候要求使用 ssl 连接。http_domain 有值时，需要拼装 hostname，可以和 host 不一样

### httpcheck - http 请求测试
```json
{
    "content": {
       "status": 200 # (int), 状态码
       "headers": "" # (string), 服务器响应头，将用 " \n 将头串起来"
       "body": "" # (string), 服务器响应体, 取前 128 个字节（读取长度在程序中将常量抽离出来，不要写死）
       "dns_server": "system" # (string), DNS 服务器 ("system" 或自定义 IP)
       "resolve_ip": "8.8.8.8" # (string), 解析的 IP (多个用空格分隔)
       "target_ip": "8.8.8.8" # (string), 实际连接的目标 IP
    } 
}
```
设计要点：
  * 和 httping 一样采用原生 http 类库 `seanmonstar/reqwest`，不要自己造轮子，ua 部分复用 httping 的 ua 定义

### dns - 域名解析查询
```json
{
    "content": {
       "type": "A" # (sting), 响应要求支持 A、AAAA、MX、TXT等常见记录，见客户端定义
       "server-ip" : "8.8.8.8" # (sting),dns 服务器地址, 如果客户端不传 server 默认取系统 dns 服务器
       "ttl": 120 # (int), 解析结果的 ttl 值
       "cname": "" # (string), 解析结果的 cname 记录（如果有，将用 " \n 将记录串起来"，注意最终递归结果)
       "answer": "" # (string), 最终应答记录，如果有，多条记录，用 \n 将结果串起来
    } 
}
```
设计要点：
  * 不要重复造轮子，直接使用 `hickory-dns` 库

### mtr - 路由跟踪
```json
{
  "content": {     # (string), json mtr 路由跟踪结果
          "report": {
              "mtr": {
                  "src": "Onion-MBP-2185.local",
                  "dst": "www.sina.com.cn",
                  "tos": 0,
                  "tests": 10,
                  "psize": "64",
                  "bitpattern": "0x00"
              },
              "hubs": [
                  {
                      "count": 1,
                      "host": "192.168.11.1",
                      "Loss%": 0.0,
                      "Snt": 10,
                      "Last": 1.263,
                      "Avg": 0.985,
                      "Best": 0.439,
                      "Wrst": 1.31,
                      "StDev": 0.265
                  },
                  ....
              ]
     }
}
```
设计要点：
  * 暂时考虑直接使用捕获外部命令的方式来实现 mtr [hostname] -j 捕获输出
  * 需要考虑接受客户端的 inet 参数靠传递 v4/v6 来指定协议版本

### sslinfo - SSL证书信息
```json
{
  "content": {
      "resolve_ip": "", # (string), 解析出的 ip 地址,多个用 "空格" 分开
      "issuer": "", # (string), 证书颁发者
      "domains": "", # (string), 证书支持的域名, 多个用 "空格" 分开
      "valid_from": "", # (string), （YYYY-mm-dd HH:ii:ss）证书生效时间 
      "valid_to": "" # (string), （YYYY-mm-dd HH:ii:ss）证书失效时间 
      "valid_days": "" # int, 剩余天数， valid_to - valid_from 四舍五入
      "dns_server": "system" # (string), DNS 服务器 ("system" 或自定义 IP)
      "target_ip": "" # (string), 实际连接的目标 IP
  }
}
```
设计要点：
  * 尽量使用原生库来获取

### speedtest - 服务器测速
设计要点：
  * 提供基于 tcp/udp 的测速服务,使用 `tokio-rs/tokio` 库来实现，socket 部分参数参考 `服务器参数配置`进行定义
  * 客户端连接后，服务器往下吐随机/空白数据，客户端自行计算上传下载值
  * 需要支持多个客户端，多个并发连接

## 客户端：

### 配置文件(可选)

```yaml
### 客户端参数配置 ###
dping-cli:
  probe:     # 测试项 (默认值，原 api）
    endpoint:  # 默认端点列表
      - 127.0.0.1:6666
      - 192.168.11.102
      - fd83:11::101 
      - ipv4.google.com
      - ipv6.google.com
    type: ping  #默认测试项
    sequence: order    # order： 按列表中服务器顺序执行，parallel: 并发执行，默认：order  
  speedtest:
    endpoint:
      - 127.0.0.1:6667
      - fd83:11::101
    port: 6667         # 默认端口
    mode: tcp          # tcp、udp 默认：tcp
    sequence: order    # order： 按列表中服务器顺序执行，parallel: 并发执行，默认：order  
    data: zero         # 上行数据类型, 支持 "zero" 和 "random", 默认 "random"
    bidir: dl          # dl: 下载, ul: 上传, both: 先下载再上传, pair: 上传+下载同时
    dl-concurrency: 5  # 每服务器，下载并发数
    ul-concurrency: 5  # 每服务器，上传并发数
    dl-timeout: 10     # 每服务器，下载最大时长(秒)
    ul-timeout: 10     # 每服务器，上传最大时长(秒)
    
    tweak:                     # 可选，网络性能调整
      tcp_recv_buffer: 2097152 # tcp 读缓冲，单位字节，默认不设置
      tcp_send_buffer: 2097152 # tcp 写缓冲，单位字节，默认不设置
      tcp_nodelay: yes         # TCP_NODELAY，yes,no 默认不设置
      udp_recv_buffer: 4194304 # udp 读缓冲，单位字节，默认不设置
      tcp_send_buffer: 4194304 # udp 写缓冲，单位字节，默认不设置        
  nattest:
    endpoint:
     - 127.0.0.1:6668
````

### 客户端命令行设计
使用示例：
```bash
  dping-cli api --endpoint 127.0.0.1:6666 --type ping --host www.baidu.com --localdns 1 --inet ipv4 --timeout 100  --tcp_syn no ...
  
  dping-cli speedtest --endpoint 127.0.0.1 --mode tcp --sequence order --data random --bidir both --dl-concurrency 5 --ul-concurrency 5 --dl-timeout 10 --ul-timeout 10 --tweak-tcp_nodelay yes ...
```
### 客户端结果视图
```txt
-------------------------------------
Action : dping   Type: ping
--------------------------------------
endpoint 1 | endpoint 2 | endpoint 3 
--------------------------------------
Result 1    |  Result 2   | Result 3
根据服务器   |  根据服务器   | 根据服务器       
返回的人类   |  返回的人类   | 返回的人类 
可读数据 1   | 可读数据 2   | 可读数据 3
-------------------------------------
OK         | FAIL       | OK
-------------------------------------
Total Time: 10s
-------------------------------------
```
设置要点：
* 使用 TUI 画表格来显示，注意人类结果可读
* 注意不同结果的渲染，避免撑坏表格

### ping|tcping|httping
请求参数：/?type=[ping|tcping|httping]&host=[host]&port=[80]&localdns=[no｜yes]&inet=[ipv4|ipv6]&timeout=[100]&count=[10]&interval=[1]&tcp_syn=[no｜yes]&url=[http://www.baidu.com]&http_method=[GET|POST]&http_domain=[host]&http_path=[path]&http_ua=[chrome]&ssl=[no|yes]

参数含义：
  - type 必须，测试类型
  - host 必须，主机（可为主机名或者 IPv4/IPv6）地址
  - port 可选，端口号，默认：80
  - localdns 可选，是否采用本地地址 dns，yes 使用，no 不使用，否者采用远程 dns 服务器解析
  - inet 可选，测试地址类型，v4 或 v6，默认：根据 host 自动判断。
  - timeout 可选，整体超时时间，单位毫秒，默认：1000
  - count 可选，测试次数，默认：10
  - interval 可选，测试间隔，单位毫秒，默认：500
  - tcp_syn 可选,仅 tcping 时候生效，是否采用 tcp syn 方式，yes 使用，no 不使用，默认：no
  - url 可选，具有**参数解析的最优先级别**，当配置后自动覆盖: host、port、http_domain、http_path、ssl
  - http_method 可选，仅 httping 时候生效，http 请求方法，GET 或 POST，默认：GET
  - http_domain 可选，仅 httping 时候生效，http 请求域名，默认：host
  - http_path 可选，仅 httping 时候生效，http 请求路径，默认：/
  - http_ua 可选，仅 httping 时候生效，http 请求用户代理，默认：chrome 可选（safari、ie）-- 需要收集常见 ua (作为全局 常量可以和 httpeck 复用)
  - ssl 可选，仅 httping 时候生效，是否采用 https 协议，yes 使用，no 不使用，默认：no

### httpcheck
请求参数：/?type=httpcheck&url=[http://www.baidu.com]&inet=[ipv4|ipv6]&ua=[chrome]&timeout=[1000]

参数含义：
  - type: 必须，httpcheck
  - url: 必须，http 请求地址
  - inet: 可选，http 请求地址类型，ipv4 或 ipv6
  - ua: 可选，http 请求用户代理，默认：chrome 可选（safari、ie)
  - timeout: 可选，http 请求超时时间，单位：毫秒，默认：1000

### dns
请求参数：/?type=dns&domain=[www.baidu.com]&qtype=[A|AAAA|MX|NS|CNAME|SOA|TXT|SRV|PTR|HTTPS...]&server=[8.8.8.8]

参数含义：
  - type: 必须，dns
  - domain: 必须，域名
  - qtype: 可选，dns 查询类型，默认：A，参数在 `hickory-dns` 所支持的 qtype 中定义
  - server: 可选，默认使用服务器的 dns 服务器

### MTR
请求参数：/?type=mtr&domain=[www.baidu.com]&inet=[ipv4|ipv6]

参数含义：
  - type: 必须，mtr
  - domain: 必须，域名
  - inet: 可选，dns 查询地址类型，ipv4 或 ipv6

### ssl
请求参数：/?type=ssl&domain=[www.baidu.com]&inet=[ipv4|ipv6]

参数含义：
  - type: 必须，ssl
  - domain: 必须，域名
  - inet: 可选，dns 查询地址类型，ipv4 或 ipv6
  - 
### speedtest
程序可独立运行如：`dping-cli speedtest --endpoit 192.168.11.101,192.168.11.101 -`

参数含义：
  - type: 必须，ssl
  - domain: 必须，域名
  - inet: 可选，dns 查询地址类型，ipv4 或 ipv6
  - 
# 程序目录：
- 程序一开始打印操作系统（linux），内核版本，cpu 个数、内存大小、虚拟化环境（lxc、docker、bearmetal）
- 程序一开始必须进行环境自检，例如系统是否安装了 mtr 等，软报错，给出错误提示，但是不中断程序

# 开发约束
