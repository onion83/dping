# 开发记录

> 记录每次代码提交的变更内容

---

## 2026-11-30

### chore: 公开预览发布整理

本轮为公开发布做最后整理；执行合并时未推送任何远端。

- 版本号 2026.9.21 → 2026.10.30；`repository` 元数据修正为 `https://github.com/onion83/dping`。
- README 重写为公开预览说明，新增 `docs/RELEASE_NOTES.md` 与运行截图，明确端口分工、加密边界、迁移事项与测量限制。
- 文档中的私有域名与密钥示例脱敏；`examples/dping-cli.yaml` 从版本库移除并加入 `.gitignore`。
- 服务端请求鉴权集中到 `security::authorize_request`：外来 `x-noise-tunnel` 头一律清除，拒绝 `X-Enc`，shell/remote 强制真实认证隧道；`/remote/put` 请求体限制 64 MiB；空加密密钥直接拒绝启动。
- 验证：`cargo test --workspace --locked` 84 项通过（共享库 64、CLI 11、Server 9）；`cargo fmt --all -- --check` 与 `cargo clippy --workspace --all-targets --locked -- -D warnings` 均通过（Clippy 有 3 项既有 unused-dependency 警告）。

**修改文件**：`Cargo.toml`、`Cargo.lock`、`README.md`、`TODO.md`、`.gitignore`、`src/config.rs`、`src/system_tuning.rs`、`crates/dping-cli/src/client.rs`、`crates/dping-server/` 下 main/security/remote/probes/speedtest/unlock 模块、`docs/` 下多份文档、`docs/RELEASE_NOTES.md`、`docs/screenshot/`、`examples/dping-cli.yaml`（删除）。

**遗留项**：`examples/` 仍含开发用密钥示例和注释中的凭据样式字符串，部分已存在于历史提交，需另行确认处理方式；独立 MIT LICENSE 已于本日稍后补齐（见下条记录）。

### docs: 补齐 MIT LICENSE 并同步许可证说明

GitHub 端提交 `87834a9`（README 调整介绍文案并增加第二张截图）与 `26b16d8`（新增 MIT LICENSE、统一三包 Cargo 许可证元数据、补充发布说明与解锁模块上游授权记录）已推送至 origin/main。

- 新增根目录 `LICENSE`（MIT，Copyright 2026 onion83）；共享库、Server 与 CLI 的 Cargo 元数据统一声明 MIT。
- `docs/RELEASE_NOTES.md` 与 `docs/unlock-check-platforms.md` 新增许可证与上游授权章节：MediaUnlockTest 上游版本尚待核实授权，语言移植不免除上游授权要求。
- 本轮同步修正 README、`docs/DEPLOYMENT.md`、`docs/REFACTOR_PLAN.md` 及上一条目中“LICENSE 缺失”的过期表述。

**修改文件**：`LICENSE`、`README.md`、`crates/dping-cli/Cargo.toml`、`crates/dping-server/Cargo.toml`、`docs/RELEASE_NOTES.md`、`docs/unlock-check-platforms.md`（GitHub 端提交）；本次同步 `README.md`、`docs/DEPLOYMENT.md`、`docs/HISTORY.md`、`docs/REFACTOR_PLAN.md`。

---

## 2026-10-30

### fix: UDP 统计修正与弱网下的部分结果保留

本轮交付范围为 CLI、Server 的 UDP 实现及共享统计模块；未执行生产部署、Ansible 或 GitHub 推送。

- 双端共享序号统计：乱序补包回补丢包，窗口内识别重复包，使用扩展计数处理 u32 回绕。窗口为最近 65,536 个序号，超出窗口的迟到包不再精确分类。
- 修正采样到达间隔变化的 EWMA 公式和启动偏差；指标不是包含发送时间戳的 RFC 3550 transit jitter。
- 下载握手接收缓冲扩至完整 UDP 报文容量；Server 报告发送总包数，收到最终报告时计入尾部丢包。
- Server 下载同一 peer 的重试不重复创建发送任务；限制下载会话数量；上传 READY 重试不计作数据；接收任务分批检查截止时间，并增加 250ms 收尾宽限。
- CLI 修复旧 UDP 测试签名；校验控制报告格式与 payload 长度；双向最终丢包数与总包数按两方向求和。
- 最终 RESULT 缺失改为警告，下载保留本地接收统计，上传保留发送统计和最近 PROG。缺失报告不能把未报告数据直接判为丢失。只有报告缺失不再导致测试失败。

**已执行验证**：本会话完整 workspace 测试曾通过 81 项（当时的 UDP 修复版本）；最终宽松处理版本执行 `cargo test -p dping-cli --locked`，11 项通过，CLI 严格 Clippy 与文件格式检查通过。回环人工验证四种方向、每方向双连接、4096 字节数据包；不将这些结果视为公网精度或高负载性能证明。最终暂存快照已单独验证：`cargo test --workspace --locked` 共 82 项通过（共享库 64、CLI 11、Server 7）；CLI 严格 Clippy 通过。该快照保留旧版构建方式，使用本地 iperf3 资产，不能等同干净克隆验证。

**公开测试观察**：用户提供的 Linux/PVE→LXC 测量中，iperf3 单流 UDP 约 3.31 Gbps、TCP 约 51.3 Gbps；dping 类似路径存在接近的 UDP 数量级，但目标地址、包长、二进制版本未完全统一，不能据此证明内核或应用单方根因。家庭宽带→公网服务器的不限速 UDP 会主动超额发送，高交付损失不等同空载线路质量差。

**后续待办**：最终报告确认/重取；握手阶段保留提前收到的 RESULT（当前可能吞报告）；区分超时、socket 错误与格式错误；数据测量与报告等待分开计时；缺失值显示未知；上下行分别显示丢包率；目标速率与多连接总速率预算。暂不投入极限 PPS 优化，不改开发计划体系或 CI/CD。

**暂不纳入本轮提交**：未经确认的 HTTP 鉴权、默认监听、上传限制、外部 iperf3 依赖、内核调优策略以及额外进度聚合改动。保留工作区供后续明确取舍，不作为可直接部署的整套版本。

---

## 2026-09-21

### perf/fix: UDP 测速热路径优化（refactor/optimize-2026-08 分支）

**变更原因**：审查 UDP 测速客户端/服务端实现后发现：两端发送循环每包执行一次无意义的 payload memcpy；jitter 采样口径两端不一致；服务端发送循环每包两次时钟调用；channel 满时误杀整个 upload session。

**变更内容**：

1. **消除每包死 memcpy（两端）**：
   - 客户端 `udp_upload` 发送循环内的 `packet[4..].copy_from_slice(&payload)` 是把全零复制到全零的死代码（packet 初始即全零、payload 恒为全零），删除后 `packet[4..]` 静态保持零填充；上传方向服务端只消费 seq 与长度
   - 服务端 `send_udp_data`：随机/零 payload 改为循环外填充一次（随机数据直接写入 `packet[4..]`，去掉中间 `chunk` 变量），循环内只更新前 4 字节 seq
   - 效果：~90 万 pps 下（10 Gbps/1400B）每秒省上 GB 的无效内存带宽

2. **jitter 采样口径统一为 1/64**：客户端 `UdpSeqTracker::on_packet` 从每包采样（每包一次 `Instant::now()` syscall）改为与服务端 `SeqStats` 相同的每 64 包采样；签名去掉 `now` 参数，时钟调用移入采样分支内部。下载方向（客户端算）与上传方向（服务端算）的 jitter 数值口径自此一致

3. **服务端发送循环时钟合并**：`send_udp_data` 每包原本调两次 `Instant::now()`（deadline 检查 + progress 间隔计算），合并为一次，同值复用

4. **修复 channel 满误杀 session（健壮性）**：服务端主循环转发数据包时，`try_send` 返回 `Full`（接收任务暂时 drain 不过来）原先也会移除 session——导致客户端后续包走命令解析路径被回 "OK"，session 半死。现区分：`Full` 只丢弃该包（seq gap 由 `SeqStats` 自动计入 lost，统计自洽），仅 `Closed` 才移除 session

**修改文件**：`crates/dping-cli/src/client.rs`、`crates/dping-server/src/speedtest/udp_server.rs`

**验证**：`cargo build --workspace` + `cargo test` 60/60 通过；本机 6667 端口冒烟：dl 1206 Mbps / jitter 0.68ms / lost 0%，ul 2057 Mbps，pair 双向并发正常（丢包为 macOS 内核 UDP 缓冲上限的预期现象）。

**遗留观察（未改，记录备查）**：服务端 upload 转发路径每包 `to_vec()` 堆分配（高 pps 下约 5% 单核，可考虑 buffer 池）；服务端 DOWNLOAD 方向无 per-peer 并发任务上限（已通过 token 验证的客户端可无限触发发送任务，仅耗服务端自身资源，不构成反射放大）；客户端 `udp_download` 的 lost/total 在客户端与服务端统计间混合取值，口径未严格定义；challenge 握手 `wait_buf` 为 2048 字节，服务端 `packet_size` 配置 >2040 时首包截断。

**版本号**：2026.8.26 → 2026.9.21

---

## 2026-08-26

### refactor: 全项目代码优化重构（refactor/optimize-2026-08 分支）

**变更原因**：全项目 review 后发现的技术债：client.rs 测速函数 dl/ul/both/pair 四分支模板重复（PLAN_CURRENT 2026-07-18 遗留项）；服务端 63 处 `unwrap()` 缺少错误上下文；响应构建函数存在结构重复。

**变更内容**：

1. **client.rs 测速重构（净 -214 行）**：
   - 新增 `bytes_to_mbps(bytes, elapsed)` 辅助函数，消除 TCP/UDP 测速 8 个分支中重复的 Mbps 计算（含除零保护）
   - `run_tcp_speedtest_single` / `run_udp_speedtest_single` 的 dl/ul/both/pair 匹配分支逐行对照重写，行为等价（jitter 聚合 `max()` 等价于原 if 链、`Instant` 计时位置不变、pair 分支类型别名维持推断）
   - 净效果：231 insertions / 445 deletions

2. **服务端 unwrap() 治理（63 处）**：
   - 已知安全常量改 `expect()` 带上下文：IP 解析（`"0.0.0.0".parse().expect("valid IPv4")`）、MIME、状态码、mutex lock（`.expect("shell handles lock")`）
   - 可失败路径改容错：`remote.rs` Response 构建改 `unwrap_or_else`、`StatusCode::from_u16` 改 `unwrap_or`、`unlock/mod.rs` semaphore 获取改 match 显式返回 error 项、`remaining.rs` SystemTime 改 `unwrap_or_default`

3. **服务端响应构建去重**：
   - 提取 `extract_request_meta(headers, params)`（query 串 + User-Agent）
   - 提取 `make_api_response(state, path, ...)` 公共响应构建，`build_shell_response` 错误路径 51 行 → 7 行

4. **review 自查修复（commit 070972e）**：
   - **回归修复**：`make_api_response` 初版硬编码 `/?` 前缀，导致 shell 错误响应 `client.request` 从 `/shell?command=...` 变为 `/?command=...`（成功路径不受影响，故编译/测试均未发现）；修复为 `path` 参数传入
   - 文档注释错位修正、`build_shell_response`/`build_unlock_response` 内部冗余 `use ProbeContent` 移除
   - `apitest/test-report.md` 测试产物加入 .gitignore 并 untrack

**修改文件**：`crates/dping-cli/src/client.rs`、`crates/dping-server/src/main.rs`、`probes/{httpcheck,httping,httpload,ping}.rs`、`remote.rs`、`shell/windows.rs`、`unlock/{mod,remaining}.rs`、`.gitignore`

**验证**：`cargo test` 60/60 通过；shell 探针实测 `client.request` 恢复 `/shell?command=ls` 格式。

### 预先存在问题（本次发现，未修复，与重构无关）

`api-unlock.hurl` 失败（`total == 1` 断言 vs 实际 0）。经 git worktree 在重构前 commit（2b7ad72）复测确认是**预先存在**：

- 根因：`check_platforms` 用 `get_platform_meta(name).is_some()` 过滤未知平台，被静默跳过（不产生 item），而 `detect_platform` 的 fallback 分支（返回 "Not implemented"）因外层过滤**永远不可达（死代码）**
- 待决策：改测试期望（静默跳过）或删外层过滤（返回 Not implemented item），二选一
- 另：shell/unlock 错误路径的 `client.request` 字段无测试覆盖，正是路径前缀回归逃过检测的原因

**版本号**：2026.7.19 → 2026.8.26

---

## 2026-07-20

### feat: 更新 unlock 功能，同步上游 MediaUnlockTest v1.9.7

**变更原因**：上游 MediaUnlockTest 项目从 v1.9.2 更新到 v1.9.7，新增多个 AI 平台和全球平台，改进区域检测逻辑，移除部分已下线服务。

**变更内容**：

1. **新增 7 个 AI 平台检测**：
   - Poe (Quora) — https://poe.com，检测是否被封锁（403 = Blocked）
   - Mistral AI — https://chat.mistral.ai，检测可访问性
   - Grok (x.AI) — https://grok.com/rest/app-chat/get-server-features，检测可用性端点 + WAF 封锁
   - Coze (ByteDance) — https://www.coze.com，检测可访问性
   - DeepSeek — https://chat.deepseek.com，检测 CN IP 直连
   - Kimi (Moonshot AI) — https://kimi.moonshot.cn，检测可访问性
   - Dola AI — https://dola-ai.com，检测可访问性

2. **新增全球平台检测**：
   - X (formerly Twitter) — https://api.x.com/2/guest/activate，通过 API 端点检测 + region 提取

3. **更新现有平台**：
   - Perplexity — 增强 WAF 封锁检测（403 → Banned），新增 451 状态码处理
   - Max (formerly HBO Max) — 重写为 3 步 API 流程：token 获取 → bootstrap 区域检测 → playback VPN 检测
   - SlingTV — 从简单 HTTP 检查改为 geo API 检测（https://p-geo.movetv.com/geo），新增 3 字母国家代码转换

4. **移除已下线服务**：
   - Clip TV — 从上游 lists.go 中移除
   - Optus Sports — 从上游 lists.go 中移除
   - DMM TV — 合并到 DMM（publicOnly: true）

5. **平台注册表更新**（unlock_platforms.rs）：
   - 新增 8 个平台条目：Poe, Mistral, Grok, Coze, DeepSeek, Kimi, Dola, X
   - 新增 10 个别名：OpenAI Perplexity, x.AI Grok, ByteDance Coze, Quora Poe, Mistral AI, Moonshot Kimi, Dola AI, DeepSeek AI, Twitter
   - 移除 3 个平台条目：Clip TV, DMM TV, Optus Sports

**上游变更摘要**（vendor/MediaUnlockTest 2d5e910..2ddb3e5）：
- 30 个提交，2995 行插入，279 行删除
- 新增文件：Grok.go, Kimi.go, Perplexity.go, Poe.go, Mistral.go, X.go, Coze.go, DeepSeek.go, Dola.go
- 重要重构：Max.go（3 步 API 流程），SlingTV.go（geo API），WFJP.go 等清理

### fix: 修复 AI 平台区域码提取，对齐上游 MediaUnlockTest

**变更原因**：6 个 AI 平台（DeepSeek、Kimi、Grok、Coze、Poe、Mistral）的区域码（region）字段返回空字符串，未对齐上游 Go 实现的区域检测逻辑。

**变更内容**：

1. **新增 helper 函数**（`helpers.rs`）：
   - `extract_meta_content(body, name)` — 从 HTML `<meta name="..." content="...">` 提取值
   - `extract_json_string(body, key)` — 从简单 JSON `"key":"value"` 提取值

2. **修复 6 个 AI 平台区域码**：
   - **DeepSeek**：可用性检查 URL 从 `ai.deepseek.com/api/models` 修正为 `chat.deepseek.com`；区域从 `116.205.40.114/sign_in` + Host 头提取 `<meta name="region">`
   - **Kimi**：新增 POST `kimi.com/apiv2/.../ListGoods`，提取 `"useRegion":"REGION_XXX"`
   - **Grok**：改为 Cloudflare trace `grok.com/cdn-cgi/trace`，CN/RU/IR/KP/CU/SY → No
   - **Coze**：改为 API `coze.com/api/developer/get_login_info`，提取 `CountryCode` + `IsForbiddenRegion`
   - **Poe**：改为 Cloudflare trace `poe.com/cdn-cgi/trace`，白名单匹配 → Ok
   - **Mistral**：改为 Cloudflare trace `chat.mistral.ai/cdn-cgi/trace`，RU/BY/KP/IR/SY/CU/CN/TM → No

3. **文档更新**：
   - `docs/unlock-check-platforms.md` 顶部新增上游版本追踪表（版本 v1.9.7, commit 2ddb3e5, 同步日期 2026-07-20）

---

## 2026-07-19（4）

### cleanup: 删除失效的 `--noise-port` 参数及无用 header

**变更原因**：单端口 magic 自动识别（commit 294e07b）后 Noise 隧道与主端口共享，`--noise-port` 在 CLI 端被 `tunnel_endpoint()` 直接忽略，属纯死参数；`--request-method` 保留。

**变更内容**：

1. **删除 `--noise-port`（breaking）**：从 `ProbeArgs`（global）、`UnlockArgs`、`ShellArgs`、`RemoteAction::Get/Put` 共 5 处 flag 定义移除；`probe_sequential`/`probe_parallel`/`remote::download`/`remote::upload` 签名同步删除 `noise_port` 参数；`tunnel_endpoint()` 包装函数整体删除，调用点直接使用 endpoint。携带该参数的旧脚本将以 `unexpected argument '--noise-port'` 报错。服务端 `network.noise-port` 配置字段保留（启动时打 deprecated 警告，作兼容提示）。
2. **无用 header 清理**：
   - `noise_http.rs` 两个函数删除 `Accept: */*`（服务端从不做内容协商，恒返回 JSON）；保留 `Host`（HTTP/1.1 必需）、`User-Agent`（服务端日志识别）、`Connection: close`（一次性隧道语义）。
   - `print_debug_response`：headers 为空时（隧道响应对 CLI 暴露的是空 HeaderMap）跳过 `Headers:` 块，不再打印无意义的 `{}`。
   - `remote.rs` debug 输出删除误导性的 `(noise-tunnel, port N)` 端口显示。

**验证**：`cargo clippy --workspace --all-targets -- -D warnings` 零警告；fmt 通过；60 测试全过；本地加密 server 冒烟——隧道 probe（200 / Encrypted:YES / 无 Headers 空块）、隧道上传+下载 MD5 一致、明文 probe/remote 正常；`--noise-port` 已不在任何 help 中且传入即报错；`--request-method` 保留可用。

---

## 2026-07-19（3）

### refactor: probe CLI 子命令化 —— `probe <类型> <目标> [选项]`

**变更原因**：旧形式 `dping-cli probe --type ping --target x --count 1` 参数与子命令混杂、输入冗长；改为主流的 `<模块> <子命令> <目标> --参数` 形式。

**变更内容**：

1. **`crates/dping-cli/src/main.rs`**（核心改动，净增约 200 行）：
   - 新增 `ProbeType` 枚举子命令：`ping/tcping/httping/httpcheck/dns/mtr/sslinfo/httpload`，每个变体带 `target` 位置参数 + 类型专属参数（httping/httpcheck 共享 `HttpProbeArgs`）。
   - `ProbeArgs` 顶层：旧 `--type/--target/port/ping-mode/...` 全部保留为 `hide=true` 兼容参数；公共参数（endpoint/inet/timeout/count/interval/sequence/tags/enc/request-method/view/debug）改为 `global=true`，子命令前后均可用。
   - 新增 `ProbeSubParams` 扁平中间结构，main() 将子命令形式归一化后与旧 flag、配置文件按优先级合并，`build_probe_query` 签名不变、零改动。
   - 优先级链：**子命令 > `--type`/`--target` > 配置文件 > 程序默认**；类型专属参数同理（子命令 > 旧 flag > 配置）。
2. **新增校验（直接报错退出）**：
   - target 任何形式（位置参数/`--target`/配置文件）都为空时报错，提示用法；httpload 例外，回退 `--httpload-preset` 预设 URL。
   - `--endpoint` 含空值（空串/尾随逗号）报错；tag 过滤后 endpoint 为空报错。
3. **文档**：`README.md` 探测示例改新形式并注明兼容规则；`docs/api.md` 客户端参数节重写（新旧形式对照 + 优先级说明）；`docs/ENCRYPTION.md` 加密 probe 示例更新。

**不改**：speedtest/unlock/shell/remote 模块；HTTP API（apitest 无需动）；配置文件结构（`probe.type`/`probe.target` 字段保留并参与优先级链）。

**验证**：`cargo clippy -p dping-cli` 零警告；60 测试全过；本地 server 冒烟——新旧形式生成完全一致的 query string（tcping/dns/httping/ping 逐条对比）；优先级链（子命令压 `--type`、配置回退、位置参数压配置 target、httpload preset 回退）逐项通过；5 个错误路径（缺 target×2、空 endpoint、tag 过滤空、子命令误用 flag）均按预期报错。

---

## 2026-07-19（2）

### fix: GLM 重构评估修补 + clippy 存量警告清零

**变更内容**：

1. **GLM 重构缺陷修补**（评估发现 4 处）：
   - `.github/workflows/ci.yml` 为 0 字节空文件（HISTORY 声称有完整 CI 但未写入），补全 fmt/clippy/test + Linux musl/macOS x64/arm64 构建矩阵。
   - `remote.rs` 流式下载回归：文件在请求前创建，下载失败（404/网络中断）会残留空文件或半截文件；改为失败时清理。
   - `docs/unlock-check-platforms.md` 别名数 "32个" 改为实测的 30 个。
   - `security.rs` 门禁函数复用自身导出的 `is_loopback`。

2. **clippy 存量警告 28 → 0**（CI 升级为 `-D warnings` 强制）：
   - `config.rs`：4 个手写 Default 实现改为 `#[derive(Default)]`。
   - `noise_http.rs`：9/10 参数的 `tunnel_request`/`tunnel_download` 收敛为 `TunnelRequest` 参数结构体（4 个调用点同步更新）。
   - `tui.rs`：8 参数的 `render_speedtest_results` 改为接收 `&SpeedtestArgs`（展示参数已在其中）。
   - `client.rs`：两处 `loop { match timeout ... }` 改 `while let`。
   - server `remote.rs`：`Result<(), Response>` 大 Err 变体改 `Option<Response>`（`remote_enc_violation`）。
   - 杂项：`io::Error::other`、char 数组匹配、needless deref、doc 注释格式、可折叠 if。
   - 全仓库执行 `cargo fmt`（此前未统一格式，CI fmt 检查将强制）。

**验证**：`cargo clippy --workspace --all-targets -- -D warnings` 零警告；74 测试全过；冒烟：8MB 流式下载 MD5 一致、404 不残留文件、隧道 probe 正常。

---

## 2026-07-19

### review-fix: 全项目 review 后修复所有 P0-P2 问题

**P0 Bug 修复**：

1. **`regeions` 拼写修复** (`src/config.rs`)：为 `UnlockServerConfig` 和 `UnlockClientConfig` 的 `regeions` 字段添加 `alias = "regions"`，YAML 配置现在同时接受 `regeions`（旧）和 `regions`（新）两种写法，实现平滑迁移。
2. **tui.rs 字节切片 panic 修复** (`crates/dping-cli/src/tui.rs:1028`)：`&r[..2]` 改为 `r.chars().take(2).collect()`，避免多字节 UTF-8 字符导致 panic。
3. **UDP speedtest out_of_order/duplicate 指标修复** (`crates/dping-cli/src/client.rs`)：`udp_download` 返回类型从 5 元组扩展为 7 元组，增加 `out_of_order` 和 `duplicate`；`run_udp_speedtest_single` 所有分支（dl/ul/both/pair）适配新返回类型，`SpeedtestResult` 使用实际收集值替代硬编码 0。
4. **tui.rs 字节长度 vs 字符数不一致修复** (`crates/dping-cli/src/tui.rs:933`)：`issuer.len() > 20`（字节）改为 `issuer_chars.len() > 20`（字符数），与 `chars().take(20)` 一致。
5. **并行 speedtest 失败静默丢弃修复** (`crates/dping-cli/src/client.rs`)：`run_speedtest` 的 endpoint 循环从 `?` 传播错误改为容错模式——单个 endpoint 失败输出 `[warn]` 并继续测试其他 endpoint；同时修复 `rsplit_once(':').unwrap()` 改为 `ok_or_else()` 安全处理。

**P2 代码质量修复**：

6. 移除 `run_speedtest` 未使用的 `_data: &str` 参数及其调用处。
7. `--ssl` 参数改为 `num_args = 0..=1, default_missing_value = "true"`，支持 `--ssl`（无值）和 `--ssl false` 两种形式。
8. `examples/dping-cli.yaml` 中私有 IP/域名替换为 RFC 5737 TEST-NET 地址和 example.com；unlock 注释从"124 个平台"更新为"170+ 平台"。
9. server fallback 从 403 改为 404，避免暴露端点存在性。
10. Makefile Ansible 路径从硬编码改为 `?=` 可配置。
11. `shell/windows.rs` 添加模块文档标注 Windows 支持限制（用户切换未实现）。

**P2 资源管理修复**：

12. **Noise 隧道流式下载** (`crates/dping-cli/src/noise_http.rs`)：新增 `tunnel_download` 函数，流式写入 writer 避免大文件 OOM；`remote.rs` 下载路径改用 `tunnel_download` 直接写入文件。
13. **并行上传 join_all** (`crates/dping-cli/src/main.rs`)：从 `handle.await??`（首个失败中断）改为收集所有错误后统一输出，避免已启动的上传任务继续运行产生不必要负载。

**P2 文档清理**：

14. 删除 `docs/CHANGELOG_2026-06-26.md`（严重过时，展示已废弃配置格式）。
15. 删除 `docs/Makefile`（旧项目 rust-speedtest 遗留）。
16. `docs/CODE_REVIEW.md` 顶部标注"已过时 — 所有问题已修复"。
17. `docs/unlock-check-platforms.md` 中 `unlockcheck` 命令名更新为 `unlock`；平台数从 170 更新为 180。
18. `README.md` 平台数从 179 更新为 210（180 主 + 30 别名）。
19. `TODO.md` 平台数从 124 更新为 180。
20. `.gitignore` 添加 `/apitest/test-report.md`（生成产物）。

**P1 单元测试补充**：

21. `src/config.rs`：新增 8 个测试（ServerConfig 默认值/YAML 解析、regeions/regions alias、ClientConfig、Config 枚举、EncryptConfig、legacy algorithm 忽略）。
22. `src/params.rs`：新增 8 个测试（clamp_enum、parse_inet、parse_dns、parse_path、parse_method、UDP/TCP 控制常量）。
23. `crates/dping-cli/src/client.rs`：新增 8 个测试（parse_udp_ctrl PROG/RESULT/无前缀/超长/格式错误、UdpSeqTracker 基本/丢包/重复）。
24. `crates/dping-server/src/security.rs`：新增 6 个测试（安全门禁各种场景、is_loopback）。

**P1 CI/CD**：

25. 新增 `.github/workflows/ci.yml`：fmt 检查 + clippy + test + 多平台构建（Linux musl、macOS x64/arm64）。

**P1 文件拆分（部分）**：

26. 提取 `crates/dping-server/src/security.rs` 模块：`enforce_dangerous_feature_gate` 和 `is_loopback` 函数从 main.rs 提取，含 6 个单元测试。完整的大文件拆分（client.rs/tui.rs/main.rs）建议后续分步进行。

**Cargo.toml**：

27. 添加 `[dev-dependencies] serde_yaml.workspace = true` 支持 lib 测试。

**测试结果**：74 个测试全部通过（lib 60 + cli 8 + server 6）。

---

## 2026-07-18（2）

### refactor(encryption)!: 移除 legacy X-Enc 应用层加密，只保留 Noise transport 隧道

**变更内容**：

1. **服务端** (`crates/dping-server/src/main.rs`)：
   - `handle_encrypted_post` 删除 X-Enc 分支（open_request/seal_response 应用层握手），POST 正文统一为明文 JSON（保密性由 transport 隧道提供）；携带 `X-Enc` 头的请求明确返回 400 引导使用隧道。
   - `enc_policy_violation` 去掉 `is_app` 参数；`enforce_encryption` 不再检查 X-Enc 头。

2. **服务端 remote** (`crates/dping-server/src/remote.rs`)：
   - 删除 `resolve_remote_enc` 与 GET/PUT 的应用层加密分支（握手报文、`msg2||seal_stream` 文件流、`[u32 msg1_len][msg1][enc_file]` 上传帧），隧道客户端的加密由 transport 层透明提供。
   - 删除只服务加密路径的 `read_local_file_bytes` / `fetch_remote_url_bytes`（附带消除整文件进内存问题）。

3. **客户端** (`crates/dping-cli/src/client.rs`)：
   - `probe_single_post` 删除 X-Enc 加密分支（此前已是死代码：配置了 key 就走隧道），签名简化为 `(client, endpoint, query, debug)`。

4. **核心库** (`src/noise.rs`)：
   - 移除应用层专用 API：`NoiseInitiator::read_response`、`NoiseInitiator::bulk_key`、`NoiseResponder::bulk_key`、`seal_stream`/`open_stream`/`STREAM_CHUNK`；保留 transport 所需的 `begin_request`/`open_request`/`seal_response`/`read_response_session` 与私有 chunk helpers。
   - 相关单元测试改用 `read_response_session`，删除 bulk_key/stream 测试。

5. **配置** (`src/config.rs`)：
   - `EncryptConfig.algorithm` 字段移除（加密机制唯一化为 Noise 隧道；旧配置中的 `algorithm: noise` 被 serde 忽略，不影响加载）。

6. **文档与测试**：
   - `docs/ENCRYPTION.md` 按隧道模式重写；删除过时文档 `docs/ENCRYPTION_IMPLEMENTATION.md`、`docs/IMPLEMENTATION_SUMMARY.md` 与脚本 `examples/encrypt-helper.py`。
   - `examples/curl-examples.md` 移除 chacha20 X-Enc 示例，改为隧道用法与 400 拒绝示例。
   - `apitest/api-encrypted.hurl` 移除 X-Enc 加解密用例，新增"携带 X-Enc 头被 400 拒绝"回归用例。

**BREAKING**：携带 `X-Enc` 头的应用层加密请求不再被支持（400）；旧版客户端必须升级使用 `--enc`（Noise 隧道）。

**验证**：`cargo check/clippy --workspace` 无错误；43 个测试全过；冒烟：X-Enc 头 400 拒绝、明文 POST JSON、隧道 tcping、remote 隧道上传/下载均正常。

---

## 2026-07-18

### fix(security+robustness): 全项目 review 后的一批高危/中危修复

**变更内容**（按严重度排序）：

1. **Noise listener slowloris 修复** (`crates/dping-server/src/noise_listener.rs`)：
   - 原 accept 循环内串行执行 `classify()`（含无超时的 `read_exact`），一个只连接不发数据的客户端即可冻结所有新连接。
   - 重构为 `Conn::Handshaking(ClassifyFut)` 惰性握手：accept 立即返回，握手在首次 I/O poll 内驱动，并加 10s `CLASSIFY_TIMEOUT`；`ConnInfo` 改为共享 `Arc<AtomicBool>` tunnel 标志（`is_tunnel()` 方法），accept 错误改为 log+continue。

2. **NoiseStream 帧重复 bug 修复** (`src/noise.rs`)：
   - `poll_write` 首次返回 Pending 后 tokio 会以同一 buf 重新 poll，flush 完成后会再次 `seal_frame(buf)` 造成帧重复、对端 nonce 错位解密失败（慢网络/大文件下必现）。
   - 修复：Pending 时不得消费 buf（不 seal）；flush 完成后才 seal，seal 后立即返回 `Ok(n)`。写入按 `NOISE_FRAME_PLAIN`(64KiB) 分块。
   - 读取端新增帧长上限校验（16 ≤ len ≤ 64KiB+16），防御对端声明超大帧造成内存 DoS。
   - 文档明确标注本实现与标准 Noise_NN_psk0 **不**线兼容（mix_key 用 HKDF out2 当 AEAD key），并修正前向保密措辞。
   - 新增 `test_transport_large_payload_chunked` 回归测试（300KB 负载经 8KB duplex 缓冲，覆盖分块与背压路径）。

3. **服务端安全门禁与日志** (`crates/dping-server/src/main.rs`)：
   - 启动日志不再打印加密密钥前 8 字符（降低暴破空间、避免密钥落盘）。
   - 新增 `enforce_dangerous_feature_gate`：未配置 encrypt.key 且绑定非 loopback 时，强制禁用 shell/remote 端点（防公网无鉴权 RCE/任意文件读写），仅回环绑定豁免。
   - `/remote/put` 加 `DefaultBodyLimit::disable()`（此前 axum 默认 2MB 上限导致大文件上传必 413）。
   - 加密响应序列化失败由"发空响应"改为返回 500 错误。
   - 监听 socket 改为先 bind 成功再 spawn serve 任务（此前 bind 失败在 detached task 内静默丢失）；全部绑定失败则启动失败。
   - `detect_wan_ip_v4/v6` 退化单元素 for 循环改为直接调用。

4. **remote 文件传输加固** (`crates/dping-server/src/remote.rs`)：
   - 过滤器从每次请求重新编译 glob 改为启动时预编译 `CompiledFilter`（`AppState` 持有 `remote_get_filter`/`remote_put_filter`）。
   - GET/PUT 路径先 canonicalize 再过过滤器（防 `..`/symlink 绕过黑名单）；PUT 拒绝写穿既有 symlink（防覆盖链接目标）。
   - `Content-Disposition` 文件名经 `sanitize_header_filename` 处理，修复含引号/控制字符文件名导致 `.unwrap()` panic 的问题；响应构建统一走 `respond()` 兜底。

5. **shell 执行安全** (`crates/dping-server/src/shell/unix.rs`)：
   - `pre_exec` 内的 `CString` 分配与 `libc::setenv`（多线程 fork 后非 async-signal-safe，可死锁）改为 `cmd.uid()/gid()/env()/current_dir()`（std 在 fork-exec 路径安全应用）；`pre_exec` 仅保留 `setsid`+`dup2`，CString 预创建。
   - `getpwnam`（静态缓冲区、线程不安全）改为 `getpwnam_r`。
   - stdout/stderr 各加 4MiB 输出上限（防 `yes` 类命令撑爆内存），超时后 SIGTERM→SIGKILL 路径的 `std::thread::sleep` 改为 tokio sleep。
   - Mutex 全部 `lock().unwrap_or_else(into_inner)` 防 poison 级联 panic。

6. **iperf3 内嵌二进制本地提权修复** (`crates/dping-server/src/speedtest/iperf3_server.rs`)：
   - 释放目录 0700（他人预置目录会导致启动失败而非执行其二进制）；已有文件必须是普通文件且字节与内嵌完全一致才复用，否则临时文件+原子 rename 重写。
   - stderr 由管道改为 per-port 日志文件（防 64KB 管道缓冲写满导致 iperf3 挂死）；`pre_exec` 移除 `eprintln!`；锁毒化处理。

7. **UDP 测速防伪放大** (`src/params.rs`, `src/config.rs`, `crates/dping-server/src/speedtest/udp_server.rs`, `crates/dping-cli/src/client.rs`)：
   - 新增 challenge 握手：服务器对未验证地址只回 `CHALLENGE <token>`（token = SHA256(secret‖addr) 前 16 hex，绑定 peer 地址），客户端须携带 token 重发命令才会启动测速；伪造源 IP 的攻击者收不到 challenge，服务器不再成为放大反射器。challenge 回复按 peer 限流（1s/个）。
   - 新配置项 `speedtest.udp-challenge`（默认 true）。**后续更新（同日）**：明确不兼容旧版本，已移除该开关与客户端旧服务器回退，challenge 握手改为强制。
   - 客户端 `udp_challenge_handshake` 处理 CHALLENGE/READY/首包直通。
   - upload session 上限 256 + 30s 空闲淘汰；`recv_from` 错误改为 log+continue（此前单个 ICMP 错误会杀死整个 UDP server）；UPLOAD 验证通过立即回 `READY`。
   - seq 状态机 + jitter 统计抽为 `SeqStats`，消除 batch/select 两条路径约 100 行重复及 jitter 采样不一致。

8. **TCP 测速加固** (`crates/dping-server/src/speedtest/tcp_server.rs`)：
   - 初始命令读取加 5s `COMMAND_TIMEOUT`（此前静默连接可耗尽 100 个 semaphore 名额）；accept 错误 log+continue。

9. **探测修复** (`crates/dping-server/src/probes/`)：
   - `ping.rs`：系统 ping 从 `spawn_blocking(std::Command)` 改为 `tokio::process::Command` + `kill_on_drop`（超时真正杀子进程），硬编码 4s 上限改为跟随 `timeout_ms`+1.5s。
   - `httpload.rs`：测速 deadline 传入 worker（此前测速结束后 worker 仍会打目标直至 reqwest 超时，最长 300s）；percentile 去重复用 `dping::stats::percentile`（改 pub）。
   - `mod.rs`：`get_ua` 硬编码版本号改为 `env!("CARGO_PKG_VERSION")`；自定义 DNS 路径 inet 判断支持 `v6`/`aaaa` 别名。

10. **解析修复** (`src/endpoint.rs`, `src/target.rs`)：
    - `normalize_addr("localhost:6667")` 等无点 hostname:port 不再误判为裸 IPv6（改按 rsplit_once+端口解析判断，保留带点 host 的旧行为）。
    - `parse_target` 支持裸 `host:port` 与 `[v6]:port`（此前整串当主机名导致解析失败）。各补回归测试。

11. **CLI 修复** (`crates/dping-cli/`)：
    - `remote.rs`：下载文件名经 `sanitize_download_name` 只取最终路径组件（防恶意服务端/MITM 用 `../../` Content-Disposition 写穿客户端任意路径）；tunnel 下载检查 HTTP 状态码（此前 404 JSON 会被存成文件，冒烟测试中发现）；新增该状态检查。
    - `client.rs`：`ProgressState` 由 `Mutex` 改为全原子计数（高速路径每包加锁有竞争开销且 poison 会 panic）；UDP IPv6 绑定检测改为 `lookup_host` 解析（原 rsplitn 取端口判断冒号的绕弯逻辑）。
    - `noise_http.rs`：TCP 连接+Noise 握手整体加 10s 超时（此前对端不应答会永久挂起）。
    - `tui.rs`：`truncate_chars` 双倍分配改为惰性迭代截断。

12. **构建配置** (`Cargo.toml`)：
    - release `panic = "abort"` 移除（服务端处理不可信输入，abort 会把单个 handler panic 变成整进程崩溃的远程 DoS；unwind 将 panic 限制在 task 内）。
    - 移除未使用依赖 `ratatui`、`crossterm`（tui.rs 实为 colored 表格输出）。

**协议变更注意**：UDP 测速新增 challenge 握手且为**强制**（不考虑旧版本兼容）；旧版客户端连新服务器会失败，必须两端同步升级。

**验证**：`cargo check/clippy --workspace` 无错误（剩余警告均为既有项）；`cargo test --workspace` 46 个测试全过（含新增 3 个回归测试）；端到端冒烟：明文+Noise 隧道 tcping、UDP/TCP 测速（challenge 握手）、shell 执行、remote 上传/下载（含 5MB >2MB 验证）、404 状态检查、危险功能门禁均通过。

---

## 2026-07-17

### refactor: 移除 `icmp` 探测类型别名，统一由 `ping` + `--ping-mode` 控制

**变更内容**：
- 移除 `icmp` 作为独立探测类型的字符串别名，原语义（强制原生 ICMP）等价于 `ping --ping-mode native`（默认即 native）：
  - `src/params.rs`：`PROBE_TYPES` 移除 `"icmp"`
  - `crates/dping-server/src/probes/mod.rs`：`execute_probe` 删除 `icmp` 别名分支
  - `crates/dping-cli/src/main.rs`：两处帮助文本（Probe 子命令、`--type`）移除 `icmp`
  - `crates/dping-cli/src/tui.rs`：表格/simple 渲染分支移除 `| "icmp"`
  - `crates/dping-cli/src/client.rs`：参数构建 `"ping" | "icmp"` → `"ping"`
- 行为兼容：`--type icmp` 经 `clamp_enum(..., PROBE_TYPES, "ping")` 自动回退为 `ping`（默认 `ping_mode=native`），与旧行为一致。

**文档同步**：
- `README.md`：探测类型表删除 `icmp` 行，`ping` 说明注明 `--ping-mode native|os` 切换
- `docs/api.md`：类型表与权限表删除 `icmp` 行，改为区分 `ping` 的 `ping_mode=native`（需 root）/`os`（普通用户）

**验证**：`cargo build -p dping-cli -p dping-server` 通过；`--help` 与 `probe --help` 已确认 `icmp` 消失、`--ping-mode` 说明完整。

---

## 2026-07-14

### docs: 新增 YAML 配置解析兼容性背景文档

**变更内容**：
- 新增 `docs/yaml-config-compatibility.md`，梳理 `apply_merge_keys()` 补丁的来龙去脉：
  - YAML 1.1 与 1.2 Core 对 merge key `<<` 的定义分裂（根因）
  - `apply_merge_keys` 的递归折叠原理、调用链（`from_str::<Value>` → `apply_merge_keys` → `from_value::<Config>`）与性能开销（O(N)、仅克隆键、启动时一次、可忽略）
  - 各语言/库对 merge key 的支持对比（Go/Python/JS/Java/Ruby 支持，Rust `serde_yaml`/`serde_yaml_ng` 不支持）
  - 为什么 Rust 的 `serde_yaml` 依赖 `unsafe-libyaml`（c2rust 翻译 libyaml，非 FFI），且 merge key 缺失是 dtolnay 主动按 1.2 Core 砍掉
  - YAML 官方治理（The YAML Project + yaml-test-suite + 1.3）为何没有官方解释器
  - 结论：补丁去不掉的根因，及迁移 `saphyr` 的出路与跨语言 re-marshal 展平 `<<` 的注意点

**验证**：纯文档新增，无代码改动；`cargo check --workspace` 不受影响。

---

## 2026-07-12

### refactor(code-quality): 强化加密 nonce、探测超时与错误透传一致性

**变更内容**：

1. **加密层硬化** (`src/crypto.rs`):
   - C-1: nonce 生成从 `fastrand` 改为 `getrandom`（OS 熵 CSPRNG），消除 nonce 复用风险（ChaCha20-Poly1305 下 nonce 复用会破坏保密性与防伪造）
   - C-2: `decrypt_bytes` 增加 64MiB 解压上限，防 zip-bomb 解压炸弹
   - C-8: 解密失败不再吞错（`String::new()`），改为明确上报错误
   - 新增 `test_nonce_is_unique_per_encryption` 回归测试（同明文两次加密结果不同且均可解密）

2. **服务端错误处理去重 + bug 修复** (`crates/dping-server/src/main.rs`):
   - C-10: 抽出泛型 `handle_encrypted_post`，三个加密 handler 去重
   - **关键 bug 修复**: HTTP 状态码原硬编码 `200`，真实错误只写在 JSON `status` 字段（curl 拿到 200 但 body 里是 500）。现跟随 `response.status`，错误响应真正返回 `500`/`403`（含加密响应路径同步修正）

3. **探测模块** (`crates/dping-server/src/probes/`):
   - P-1: `tcping` 异步化（`std::net::TcpStream` → `tokio::net::TcpStream`）
   - P-2: `sslinfo` 的 `TcpStream::connect` 加 `timeout_ms` 超时包裹，消除永久挂起；`dns` 自定义服务器 `lookup` 加超时；`resolve_host_with_dns` 对 **IP 字面量短路直返**，规避系统解析器 search-domain 泄漏（此前导致针对 `127.0.0.1` 的测试非确定性地时而 200 时而 500）
   - P-3: `ping` native 模式复用单个 `PingClient`，不再每包 `new`

4. **依赖** (`Cargo.toml`): 新增 `getrandom = "0.2"`

**apitest 完善**：
- 新增 `apitest/api-probe-errors.hurl`：6 个本地、确定性负向/边界用例（sslinfo 连关闭端口→500、tcping 连关闭端口→loss 100、ping 不可达→loss 100、DNS 解析失败→500、httpcheck 连关闭端口→500、超时生效），6/6 通过
- 修复 `apitest/run-tests.sh`：`--probe-port` → `--port`（原参数错误，测试套件此前根本跑不起来）
- 强化 `api-ping/tcping/httping` 断言：`loss ∈ [0,100]` + `target_ip` 非空
- 修正若干遗留测试 bug（套件此前从未真正运行，故一直没暴露）：
  - `api-dns.hurl` Test 9：`HTTP 200` → `HTTP 500`（反映真实错误码）
  - `api-sslinfo.hurl` Test 7：`HTTP *` 容忍 IPv6 不可用
  - `api-unlock.hurl`：`isArray` → `exists`（hurl 不支持该谓词）；`client.request` 断言由 `type=unlock` 改为 `/unlock`（端点路径本就不同）
  - `api-encrypted.hurl`：强化断言并写明加密往返测试需加密服务端的前提

**验证**：`cargo check --workspace` 全绿；`cargo test -p dping crypto` 5/5 通过；apitest ping/tcping/httping/httpcheck/dns/encrypted/health/mtr/sslinfo/probe-errors 均 PASS。

---

## 2026-07-07

### feat(remote): 重构远程文件传输模块

**变更内容**：

1. **模块独立化** (`crates/dping-cli/src/remote.rs`, `crates/dping-server/src/remote.rs`):
   - 新增客户端 remote 模块：`download()` 和 `upload()` 函数，支持进度条显示
   - 新增服务端 remote 模块：`handle_remote_get()` 和 `handle_remote_put()` 处理函数
   - 支持 URL 代理下载（服务端 fetch URL 后 stream 给客户端）

2. **配置系统扩展** (`src/config.rs`):
   - 服务端：`RemoteServerConfig` 支持 `enable`、`get`/`put` 独立开关
   - 客户端：`RemoteClientConfig` 支持 `get`/`put` 独立配置（endpoint、tags、selector、src-path、dst-path）
   - 所有模块统一 `enable: true/false` 字段（serde_yaml 0.9 仅支持 YAML 1.2 布尔值）

3. **dest 双模式支持** (服务端):
   - 目录模式：`dest=/tmp` + `X-File-Name=file.bin` → `/tmp/file.bin`
   - 文件路径模式：`dest=/tmp/file.bin` → `/tmp/file.bin`（父目录必须存在）
   - 两种模式均受 `filter` 和 `overwrite` 约束

4. **CLI 参数可选化** (`crates/dping-cli/src/main.rs`):
   - `source`/`dest` 从必填改为可选，支持配置文件回退
   - 优先级：CLI 参数 > 配置文件 src-path/dst-path > 报错
   - 端点解析逻辑提取为 `resolve_endpoints()` 公共函数，消除 6 处重复

5. **依赖更新** (`Cargo.toml`):
   - 新增 `globset`（服务端 filter 匹配）
   - 新增 `tokio-util`、`indicatif`（客户端进度条）
   - `reqwest` 启用 `stream` feature

**修复**：
- `safe_filename` 变量作用域问题（if/else 表达式返回元组）
- `RemotePutClientConfig` 默认 sequence 使用 `default_sequence()` (order) 改为 `default_put_sequence()` (parallel)

---

### docs: 迁移 support-list 到独立文档

**变更内容**：

1. **文档迁移** (`docs/unlock-check-platforms.md`):
   - 从 `examples/server.yaml` 中删除 `support-list` 部分
   - 创建独立文档说明平台、平台组、区域组关系
   - 包含程序用法（CLI 和 API）
   - 从代码生成完整的平台列表

2. **清理配置** (`examples/server.yaml`):
   - 删除冗余的 `support-list` 配置，避免维护两份数据
   - 文档与代码保持同步，以 `unlock_platforms.rs` 为准

---

## 2026-07-06

### feat(shell): 添加跨平台支持架构

**变更内容**：

1. **模块重构** (`crates/dping-server/src/shell/`):
   - 将 shell 模块拆分为平台特定的实现
   - `mod.rs`: 条件编译入口，根据平台选择实现
   - `unix.rs`: Unix 特定实现（libc 进程组管理、用户切换）
   - `windows.rs`: Windows 特定实现（cmd.exe、进程管理）

2. **跨平台架构**:
   - Unix: 使用 `libc` 进行进程组管理（`setsid`、`kill(-pgid)`）和用户切换（`setuid`/`setgid`）
   - Windows: 使用 `cmd.exe /c` 执行命令，进程管理使用 Tokio
   - 统一的 `ShellManager` 接口，平台特定实现透明

3. **依赖管理** (`crates/dping-server/Cargo.toml`):
   - Unix: `libc` 依赖
   - Windows: 预留 `windows` crate 支持

### fix(shell): 修复结果视图显示 "localhost" 而不是正确标签的 bug

**变更内容**：

1. **客户端修复** (`crates/dping-cli/src/tui.rs`):
   - 在多服务器渲染分支中，使用客户端的 `label` 参数（包含正确的服务器名称如 "梧州-移动"）代替服务器返回的 `endpoint`

2. **服务器端修复** (`crates/dping-server/src/shell/mod.rs`):
   - `execute_command` 函数添加 `hostname` 参数
   - 使用传入的 `hostname` 设置 `ShellItem.endpoint`，而不是硬编码的 "localhost"

### fix(shell): 修复 Linux 下 shell 命令挂起问题

**问题**：在 Linux 服务器上执行 shell 命令（如 `id`）时，进程挂起不返回。

**根因**：`std::env::set_var` 在 `fork()` 后的多线程程序（tokio runtime）中会导致死锁。
- tokio 是多线程运行时，`pre_exec` 内部使用 `fork()`
- `fork()` 只复制调用线程，其他线程持有的 Rust 环境锁不会被释放
- `std::env::set_var` 尝试获取该锁 → 永久死锁
- macOS 不受影响是因为底层进程创建机制不同

**修复** (`crates/dping-server/src/shell/unix.rs`):
1. 使用 `libc::setenv` 替代 `std::env::set_var`（glibc 的锁在 fork 后会正确重置）
2. stdin 重定向到 `/dev/null`（防止子进程继承输入管道导致等待）
3. `setsid()` 移到用户切换之前（仍以 root 身份创建新会话）

### feat(shell): 改进 shell 输出格式

**变更内容** (`crates/dping-cli/src/tui.rs`):

1. **黄色 `^` 对齐标记**：每个服务器 label 前加黄色 `^` 符号，便于视觉对齐
2. **执行时间灰色显示**：`[23ms]` 使用灰色，减少视觉干扰
3. **成功/错误区分**：成功时不显示图标，错误时显示红色 label 和 ❌
4. **输出格式优化**：stdout 前后加空行，缩进显示，提升可读性
5. **代码重构**：抽取 `render_shell_item()` 函数，消除单/多服务器的重复代码

### feat(shell): 添加用户切换功能，支持以指定用户身份运行命令

**变更内容**：

1. **配置系统** (`src/config.rs`):
   - `ShellServerConfig` 添加 `user: Option<String>` 字段
   - 支持配置 shell 命令的执行用户（默认继承 dping-server 进程身份）

2. **用户切换** (`crates/dping-server/src/shell/mod.rs`):
   - 在 `pre_exec` 中使用 `libc::getpwnam` 获取用户信息
   - 使用 `libc::setgid` 和 `libc::setuid` 切换用户身份
   - 需要 dping-server 以 root 身份运行才能切换用户

3. **示例配置** (`examples/server.yaml`):
   - 添加 `user` 配置示例

### refactor(shell): 移除 sudo 依赖，添加进程组隔离和子进程清理

**变更内容**：

1. **移除 sudo 依赖**：
   - 删除 `build_command()` 和 `get_current_user()` 函数
   - 命令直接以 `sh -c` 执行，继承 dping-server 进程身份
   - 移除 `ShellServerConfig.user` 字段，不再需要用户切换

2. **进程组隔离**（参照 iperf3 模式）：
   - 每个 shell 命令通过 `pre_exec(|| { setsid(); Ok(()) })` 创建独立进程组
   - 子进程的 PID 即其 PGID，可通过 `kill(-pgid, SIGTERM)` 杀死整个进程树

3. **执行超时**：
   - `ShellServerConfig` 新增 `timeout` 字段（默认 30 秒）
   - 超时后自动 SIGTERM → SIGKILL 杀死进程组

4. **子进程清理（Drop 机制）**：
   - 新增 `ShellManager` 结构体，全局追踪活跃的 shell 进程组
   - `Drop` 实现：发送 SIGTERM → 等待 500ms → SIGKILL 回收残留进程
   - 通过 `tokio::spawn(async { let _ = manager; pending().await })` 保活到 runtime 关闭
   - 服务器收到 SIGINT/SIGTERM 正常退出时，ShellManager 自动清理所有子进程

**修改文件**：
- `crates/dping-server/src/shell/mod.rs`：重写为 ShellManager 架构
- `crates/dping-server/src/main.rs`：集成 ShellManager 到 AppState
- `src/config.rs`：ShellServerConfig 移除 user，添加 timeout
- `examples/server.yaml`：更新示例配置

---

### feat(shell): 远程 Shell 命令批量执行功能

**变更内容**：

1. **配置系统扩展**：
   - 新增 `ShellServerConfig` 结构体：`enable` (bool, 默认 false)、`user` (String, 默认 "root")
   - `ServerConfig` 添加 `shell` 字段
   - 服务器端可通过配置文件控制是否启用 shell 功能

2. **协议定义扩展**：
   - 新增 `ShellItem` 结构体：`endpoint`、`command`、`stdout`、`stderr`、`exit_code`、`duration_ms`
   - 新增 `ShellContent` 结构体：`command`、`items`、`total`、`success_count`、`fail_count`
   - `ProbeContent` enum 添加 `Shell(ShellContent)` 变体

3. **服务器端实现**：
   - 新建 `crates/dping-server/src/shell/mod.rs` 模块
   - `execute_command()` 函数执行 shell 命令，支持 `sudo -u <user>` 切换用户
   - 注册 `/shell` 路由，支持 GET 和 POST（加密）请求
   - 安全检查：未启用时返回 403 Forbidden

4. **CLI 子命令**：
   - 新增 `Shell(ShellArgs)` 子命令
   - 参数：`command` (位置参数)、`--endpoint`、`--tags`、`--enc`、`--view`、`--debug`
   - 支持向多个服务器批量发送命令并收集结果

5. **结果渲染**：
   - `render_simple_shell_results()`：简单视图，显示每个服务器的执行结果
   - `render_shell_results()`：TUI 视图（当前委托给简单视图）

**使用示例**：
```bash
# 执行单个命令
dping-cli shell "uname -a"

# 指定服务器端点
dping-cli shell "df -h" --endpoint 192.168.1.1:6666,192.168.1.2:6666

# 使用加密
dping-cli shell "uptime" --enc REPLACE_WITH_A_LONG_RANDOM_SECRET

# JSON 输出
dping-cli shell "free -m" --view json
```

**服务器端配置** (`server.yaml`)：
```yaml
dping-server:
  shell:
    enable: true      # 默认 false，需显式启用
    user: root        # 执行命令的用户，默认 root
```

**修改文件**：
- `src/config.rs`：新增 `ShellServerConfig`
- `src/proto.rs`：新增 `ShellItem`、`ShellContent`，`ProbeContent` 添加 `Shell` 变体
- `crates/dping-server/src/shell/mod.rs`：新建，shell 命令执行逻辑
- `crates/dping-server/src/main.rs`：注册 `/shell` 路由，添加处理函数
- `crates/dping-cli/src/main.rs`：新增 `Shell` 子命令
- `crates/dping-cli/src/tui.rs`：添加 shell 结果渲染函数
- `examples/server.yaml`：已有 shell 配置示例

**验证结果**：
- 编译成功，无警告
- 服务器端和 CLI 端均通过编译检查

---

## 2026-07-04

### feat(iperf3): 内置 iperf3 服务器功能

**变更内容**：

1. **iperf3 二进制打包**：
   - 使用 `include_bytes!` + `cfg(target_os/arch)` 在编译时嵌入对应平台 iperf3 二进制
   - 支持平台：linux(amd64/arm64)、macos(arm64)
   - 二进制文件位于 `vendor/iperf3/` 目录

2. **运行时释放机制**：
   - 提取到 `$TMPDIR/dping-iperf3-v3.21/iperf3`（带版本号避免旧版本残留）
   - 已存在则跳过提取（避免重复写入）
   - 设置可执行权限（Unix）

3. **配置系统扩展**：
   - 新增 `Iperf3Config` 结构体，包含 `port: Vec<u16>` 字段
   - `SpeedtestServerConfig` 添加 `iperf3` 字段
   - 端口列表为空或端口 0 → 不启动 iperf3 服务器

4. **子进程管理**：
   - `Iperf3Manager` 管理多个 iperf3 子进程
   - 端口占用检测（`TcpListener::bind` 测试）
   - 端口可用且非 0 → `Command::new` 启动 `iperf3 -s -p <port>`
   - 进程生命周期管理（drop 时自动 kill）

5. **平台支持检查**：
   - `is_iperf3_supported()` 函数检查当前平台是否打包了 iperf3 二进制
   - 不支持的平台跳过 iperf3 服务器启动，日志警告

**修改文件**：
- `src/config.rs`：新增 `Iperf3Config`，`SpeedtestServerConfig` 添加 `iperf3` 字段
- `crates/dping-server/src/speedtest/iperf3_server.rs`：新建，实现核心逻辑
- `crates/dping-server/src/speedtest/mod.rs`：集成 iperf3 服务器启动
- `crates/dping-server/src/main.rs`：添加 iperf3 状态日志
- `examples/server.yaml`：添加 iperf3 配置示例
- `Cargo.toml`：添加 `futures` 依赖

**验证结果**：
- 编译成功，无警告
- 运行时成功提取 iperf3 二进制到临时目录
- iperf3 服务器成功启动在配置的端口（5201、5202）
- 端口检查正常工作

### fix(endpoint): 修复 IPv6 地址格式化重复添加方括号

**问题**：`format_socket_addr` 函数在输入已经是 `[::]` 格式时会重复添加方括号，生成 `[[::]]:6667` 错误格式。

**修复**：检查输入是否已包含方括号，如果是则不再添加。

**修改文件**：`src/endpoint.rs`

**验证**：speedtest 服务器现在正确绑定到 `[::]:6667`，iperf3 服务器正常启动。

### fix(iperf3): 端口检查 TOCTOU 竞态 + IPv6 检测 bug + 优雅关闭

**问题 1 — TOCTOU 竞态条件**：`is_port_available()` 先检查端口再启动 iperf3，检查与启动之间其他进程可能抢占端口，且 iperf3 启动失败后无感知（stdout/stderr 重定向到 null）。

**问题 2 — IPv6 检测 bug**：原 `is_port_available()` 先检查 IPv4 再检查 IPv6，如果系统不支持 IPv6，第二个检查必然失败，导致所有端口都被判定为不可用，iperf3 永远无法启动。

**问题 3 — 无优雅关闭**：`child.kill()` 直接发送 SIGKILL，iperf3 无法清理资源。

**修复方案**：
1. **移除 `is_port_available()`**：改为 `spawn_and_verify()` —— 先启动 iperf3，等 300ms 后 `try_wait()` 检查进程是否存活，如果已退出则读取 stderr 报错
2. **IPv6 降级处理**：`start_servers()` 接收 `ipv6_supported` 参数，不支持 IPv6 时传 `-B 0.0.0.0` 给 iperf3 强制 IPv4 绑定
3. **优雅关闭**：`stop_all()` 三阶段 —— SIGTERM → 等待 2s → SIGKILL + `wait()` 回收僵尸进程

**修改文件**：
- `crates/dping-server/src/speedtest/iperf3_server.rs`：重写核心逻辑
- `crates/dping-server/src/speedtest/mod.rs`：传入 `ipv6_supported` 参数，移除冗余日志

### fix(iperf3): 进程组隔离，防止 SIGKILL 导致孤儿进程

**问题**：dping-server 收到 SIGKILL (`kill -9`) 时，Drop 不会执行，iperf3 子进程成为孤儿进程无法清理。

**修复**：每个 iperf3 进程通过 `pre_exec(|| { setsid(); Ok(()) })` 创建独立进程组（session + process group）。关闭时使用 `kill(-pgid, SIGTERM/SIGKILL)` 杀死整个进程组。

**效果**：
- SIGINT/SIGTERM：tokio runtime 关闭 → Drop → `stop_all()` → kill 进程组 ✅
- SIGKILL：进程被强杀，但 iperf3 的 PGID 标识使其可被外部工具清理（如 `pkill -g <pgid>`）
- 进程组内的所有子进程（包括 iperf3 fork 的）都会被一起清理

### fix(server): 添加 SIGTERM 信号处理，防止 kill 命令导致孤儿进程

**问题**：原代码只处理 SIGINT (Ctrl+C)，`kill <pid>` 发送的 SIGTERM 会直接终止进程，不触发 Drop，导致 iperf3 子进程残留。

**修复**：
- `main.rs` 使用 `tokio::signal::unix::signal(SignalKind::terminate())` 监听 SIGTERM
- 使用 `tokio::select!` 同时等待 SIGINT 和 SIGTERM
- 收到任一信号后正常关闭，触发 Drop → `stop_all()` 清理 iperf3 进程

**验证**：
- Ctrl+C (SIGINT) → 触发关闭日志 → Drop → stop_all() ✅
- `kill <pid>` (SIGTERM) → 触发关闭日志 → Drop → stop_all() ✅
- `kill -9 <pid>` (SIGKILL) → 进程组 PGID 标识可被外部工具清理

---

## 2026-07-03

### fix(speedtest): 修复配置文件读取 + debug 日志门控 + IPv6 自适应

**变更文件**：
- `src/config.rs`：`SpeedtestClientConfig` 添加 `#[serde(rename_all = "kebab-case")]`
- `src/system_tuning.rs`：`SystemTuningGuard` 添加 `debug` 字段，所有调优日志门控
- `crates/dping-cli/src/main.rs`：speedtest 配置合并逻辑（CLI > config > default）
- `crates/dping-cli/src/client.rs`：`SpeedtestArgs` 字段改为 `Option<T>`，IPv6 hostname:port 修复
- `crates/dping-cli/src/tui.rs`：TUI 标题新增 Conc/Timeout 字段
- `crates/dping-server/src/main.rs`：`SystemTuningGuard::try_new(desired_buf, false)`

**修复内容**：

1. **配置文件读取 bug**：
   - `SpeedtestClientConfig` 缺少 `serde(rename_all = "kebab-case")`，YAML 中 `dl-concurrency` 无法映射到 `dl_concurrency`，静默使用默认值 5
   - `SpeedtestArgs` 的 `mode`/`bidir`/`dl_concurrency`/`ul_concurrency`/`dl_timeout`/`ul_timeout`/`sequence` 因 clap `default_value` 导致配置文件值被忽略
   - 修复：改为 `Option<T>`，main.rs 实现 CLI > config > default 优先级

2. **Debug 日志门控**：
   - `SystemTuningGuard` 新增 `debug: bool`，所有 `[tuning]`/`[warn]` 消息默认隐藏
   - `--debug` 时显示内核调优信息和最终配置参数

3. **IPv6 自适应**：
   - `ipv6.node.example.com:6667`（hostname:port）被 `endpoint.contains(':')` 误判为 bare IPv6
   - 修复：添加 `endpoint.contains('.')` 检查区分 hostname:port vs bare IPv6

4. **TUI 标题格式**：
   - `Action: dping Type: speedtest` → `Model: probe Action: speedtest | Conc: 4/5 Timeout: 10/10s`

---

## 2026-07-01

### feat(speedtest): 实现测速协议框架和CLI界面

**变更内容**：

1. **TCP 控制帧协议**：
   - 新增 `TCP_CTRL_MAGIC`（8 字节 magic "DPINGCTR"）用于在数据流尾部识别控制帧
   - 控制帧格式：magic(8) + type(1) + payload(8) = 17 字节
   - 支持两种帧类型：`CTRL_PROG`（进度）和 `CTRL_RESULT`（最终结果）

2. **UDP 控制包协议**：
   - 文本协议：`PROG`（进度）、`RESULT`（结果）、`DONE`（结束）
   - 控制包最大长度阈值 `UDP_CTRL_MAX_LEN = 64`（短于此值视为控制包）

3. **Speedtest Server 重构**：
   - `tcp_server.rs`：使用控制帧协议发送进度和结果
   - `udp_server.rs`：使用控制包协议，支持 DONE 标记结束

4. **CLI Speedtest 实现**：
   - `client.rs`：实现 download/upload 测速流程，解析控制帧/包
   - `tui.rs`：TUI 界面显示测速进度条和最终结果（Mbps、延迟、抖动）

5. **配置系统扩展**：
   - `SocketTweak`：socket 调优参数（packet_size、buffer_size、tcp_nodelay）
   - `SpeedtestParams`：从 SocketTweak 构建，提供默认值
   - `params.rs`：新增测速协议常量定义

6. **依赖更新**：
   - 新增 `bytesize`：人类可读的字节大小（如 "4KB"、"1MB"）
   - 新增 `socket2`：高级 socket 操作

7. **原型项目**：
   - `poc/speedtest-dashboard`：概念性设计，不与项目代码相关

8. **项目维护**：
   - `.gitignore`：改用 `**/target` 匹配所有嵌套 target 目录
   - `.gitmodules`：清理已删除的子模块条目

**修改文件**（19 个文件，+4565/-651 行）：
- `Cargo.toml`、`Cargo.lock`：新增 bytesize、socket2 依赖
- `src/params.rs`：测速协议常量
- `src/config.rs`：SocketTweak、SpeedtestParams
- `src/lib.rs`：导出新类型
- `crates/dping-server/src/speedtest/tcp_server.rs`：控制帧协议
- `crates/dping-server/src/speedtest/udp_server.rs`：控制包协议
- `crates/dping-cli/src/client.rs`：测速流程实现
- `crates/dping-cli/src/tui.rs`：测速 UI
- `crates/dping-cli/Cargo.toml`：新增依赖
- `examples/server.yaml`、`examples/dping-cli.yaml`：配置示例更新
- `poc/speedtest-dashboard/*`：原型项目（5 个文件）
- `.gitignore`、`.gitmodules`：项目维护

**提交记录**：`81bd6ed` feat(speedtest): 实现测速协议框架和CLI界面

---

## 2026-06-30

### 修复 unlock 平台列表重复问题

**问题**：`dping-cli unlock` 输出重复条目。PLATFORMS 数组中同一平台的规范名和别名（如 `ChatGPT` 和 `OpenAI ChatGPT`）都被标记为 "global" 区域，当使用 `platforms-groups: [global]` 时两者都被解析，导致重复检测。

**修复**：
- `PlatformMeta` 添加 `is_alias: bool` 字段
- 新增 `platform_alias!` 宏标记别名条目（29 个）
- `all_platform_names()`、`platforms_by_catalog()`、`platforms_by_region()` 过滤别名
- 规范平台：179 个（`platform!`），别名：29 个（`platform_alias!`），总计 208 个条目
- 别名仍可通过 `--platform "OpenAI ChatGPT"` 显式指定使用

**修改文件**：`src/unlock_platforms.rs`

### 代码清理：合并重复逻辑，删除死代码

**unlock_platforms.rs**：
- `resolve_platform_groups` 的 "all" 分支改用 `all_platform_names()` 过滤别名
- 修复 clippy `needless_range_loop` 警告（levenshtein_distance 函数）
- 删除关于已移除别名的过时注释

**unlock/mod.rs**：
- 删除 4 个死代码 case-variant 别名（`encoreTVB`、`Niconico`、`Youtube CDN`、`Youtube Premium`）
  - `get_platform_meta` 已做大小写不敏感查找，这些 match arm 永远不会被命中
- 合并别名区域注释

### 重构 unlock 模块：拆分为 12 个分类文件，实现全部 124 个平台检测

**拆分结构**（原 420 行 mod.rs → 14 个文件）：

| 文件 | 平台数 | 内容 |
|------|--------|------|
| `video.rs` | 18 | Netflix, YouTube, TikTok, Disney+, Prime Video, Hulu, HBO Max, Paramount+, Peacock, Apple TV+, Discovery+, Crunchyroll, Funimation, Dazn, Tubi, Pluto TV, Roku Channel, Plex |
| `ai.rs` | 5 | ChatGPT, Claude, Copilot, Gemini, Perplexity |
| `music.rs` | 8 | Spotify, Apple Music, YouTube Music, Tidal, Deezer, Pandora, SoundCloud, Amazon Music |
| `hk_tw.rs` | 17 | MyTVSuper, ViuTV, Hoy TV, TVBAnywhere, EncoreTVB, KKTV, LiTV, MyVideo, HamiVideo, FridayVideo, Catchplay, LineTV, Bahamut Anime, BiliBili, iQiYi, WeTV, Viu |
| `japan.rs` | 19 | U-NEXT, Hulu Japan, Lemino, TVer, FOD, Telasa, D Anime Store, Abema, NHK+, Rakuten TV, Radiko, Karaoke@DAM, Music.jp, NicoNico, MGStage, AnimeFesta, Kancolle, Pretty Derby, PJSK |
| `korea.rs` | 8 | Wavve, Tving, Coupang Play, Watcha, Naver TV, SOOP, Spotv Now, KOCOWA+ |
| `europe.rs` | 13 | BBC iPlayer, ITVX, Channel 4, Sky Go, Sky Showtime, Canal+, Molotov, France TV, Rai Play, ZDF, Joyn, Viaplay, Setanta Sports |
| `oceania.rs` | 8 | Stan, 10 Play, 7Plus, 9Now, ABC iView, Neon, ThreeNow, DocPlay |
| `sports.rs` | 5 | ESPN+, NFL+, NBA TV, Optus Sports, Kayo Sports |
| `gaming.rs` | 9 | Steam, Epic Games, EA Play, Xbox, PlayStation, Nintendo eShop, GOG, Roblox, NowGG |
| `sea_sa.rs` | 9 | MeWatch, TrueID, AIS Play, Hotstar, MX Player, SonyLiv, JioCinema, Zee5, DSTV |
| `tv.rs` | 5 | Sling TV, Fubo TV, Philo, DirecTV Stream, YouTube TV |
| `helpers.rs` | — | `item()`, `extract_quoted()`, `extract_cf_loc()` 共享工具 |
| `mod.rs` | — | `UnlockChecker` + `detect_platform()` 分发器 |

**关键改动**：
- `detect_platform()` match 全部 124 个平台（原仅 9 个）
- 未实现平台返回 `no` + "Not implemented"（不再 `bail!`）
- timeout 使用 `config.timeout` 替代硬编码
- 修复 Crunchyroll 编译错误：`resp.text()` 消费 `resp` 后再调 `status()`

**14 files changed, +1654 / -295 lines**

---

## 2026-06-30 (续)

### 修复编译错误

1. `remaining.rs` NLZIET: `extract_cf_loc` 是同步函数（接受 `&str`），修正为先 `client.get().send().await?.text().await?` 获取 body，再 `extract_cf_loc(&body)`
2. `remaining_complex.rs` A&E TV: `resp2.text()` 消费 `resp2` 后再调 `resp2.status()` — 先 `let status2 = resp2.status()` 保存
3. `na_more.rs`: 移除未使用的 `extract_quoted` 和 `extract_cf_loc` 导入

---

### CLI 平台名称输入验证

**改进内容**：
- `resolve_unlock_platforms()` 返回类型改为 `(Vec<String>, Vec<String>)`，包含无效平台名称列表
- CLI 输入 `--platform` 时验证平台名称，输入无效名称会显示警告和相似平台建议
- 使用 Levenshtein 距离算法实现模糊匹配（最大距离 3）
- 示例：输入 `--platform Netflixx` 会提示 `Warning: unknown platform 'Netflixx'. Did you mean: Netflix?`
- 服务器端使用 `resolve_unlock_platforms_compat()` 兼容 API，不验证输入

**修改文件**：
- `src/unlock_platforms.rs`：添加 `levenshtein_distance()` 和 `find_similar_platforms()` 函数
- `src/lib.rs`：添加 `resolve_unlock_platforms_compat()` 兼容函数
- `crates/dping-cli/src/main.rs`：添加无效平台名称警告和模糊匹配建议
- `crates/dping-server/src/main.rs`：使用兼容 API

---

### 实现全部 Go MediaUnlockTest 平台，总计 207 个注册条目

**新增实现文件**：
- `na_more.rs` (30 个平台)：Acorn TV, BritBox, CBC Gem, Channel 9, CW TV, FXNOW, Shudder, FOX, TLC GO, AMC+, Bing, Clip TV, Crave, DMM, DMM TV, Google Play Store, J:COM On Demand, K+, KBS, Maori TV, Movistar Plus+, NBC TV, Panda TV, Reddit, SBS on Demand, Sky CH, Sky DE, Sooka, TataPlay, Wikipedia
- `remaining.rs` (13 个平台)：Amediateka, DirecTV GO, Ofiii, Rakuten Magazine, Galaxy Play, ErogameScape, 4GTV, Channel 5, NLZIET, TNTSports, VideoLand, Wowow, VideoMarket
- `remaining_complex.rs` (7 个平台)：Starz, MGM+, Eurosport RO, Mora, NPO Start Plus, Discovery+ UK, A&E TV
- `extras.rs` (5 个平台)：Netflix CDN, YouTube CDN, YouTube Premium, Sky Go NZ, Princess Connect Re:Dive Japan
- `misc.rs` (1 个平台)：V2EX

**新增别名支持**（server.yaml 兼容）：
- Spotify Registration → Spotify
- Youtube CDN/Premium → YouTube CDN/Premium
- Viu.TV/Viu.com → ViuTV/Viu
- TVBAnywhere+ → TVBAnywhere
- Tata Play → TataPlay
- Pretty Derby Japan → Pretty Derby
- Project Sekai: Colorful Stage → PJSK
- Neon TV → Neon
- Three Now → ThreeNow
- Doc Play → DocPlay
- Hami Video → HamiVideo
- CatchPlay+ → Catchplay
- ParamountPlus/Peacock TV/Tubi TV → Paramount+/Peacock/Tubi
- encoreTVB → EncoreTVB
- Bilibili Anime → BiliBili
- Wikipedia Editability → Wikipedia
- OpenAI ChatGPT/Anthropic Claude/Microsoft Copilot/Google Gemini → ChatGPT/Claude/Copilot/Gemini
- Max → HBO Max
- Apple → Apple TV+
- Niconico → NicoNico

**统计**：
- 注册条目：207 个（含别名）
- 实际检测函数：~120 个独立平台
- server.yaml 列表：160 个平台

**参考 Go 源码**：`vendor/MediaUnlockTest/pkg/providers/`

---

### 复盘优化：修复 7 个问题

1. **🔴 平台注册表丢失 YouTube 和 TikTok** — 原 9 个平台在新注册表中遗漏，已补回
2. **🔴 服务端 timeout 硬编码 15s** — 改为使用 config.timeout，与客户端配置一致
3. **🟡 服务端 build_unlock_response 不解析 platforms_groups** — 配置文件中的 `platforms-groups` 现在会被正确展开
4. **🟡 120+ 平台但只有 9 个检测函数** — 未实现的平台返回 `no` + "Not implemented" 而非报错
5. **🟡 UnlockChecker 中 platforms HashMap 冗余** — 移除 HashMap，直接用注册表查找
6. **🟡 配置示例 `Prime Video` 应为 `Amazon Prime Video`** — 已修正
7. **🟡 配置示例注释过时** — 更新为 "120+ 平台" 并注明分类/分区

### 媒体解锁检测 + 平台注册表 + 代码清理

**一、媒体解锁检测 (unlock 子命令)**

1. 新增 `unlock` 子命令（原 `unlockcheck` 重命名），注册表 124 个平台
2. 实际检测实现 9 个：Netflix, YouTube, TikTok, Disney+, Amazon Prime Video, ChatGPT, Claude, Copilot, Gemini
3. 其余 115 个平台走 "Not implemented" 分支，返回 `no` 状态（不报错，表格显示 ❌）
2. 服务端并发检测：修复 semaphore 获取位置（从循环外移入 spawn 内），实现真正的并发
3. CLI 多 endpoint 并发：`probe_sequential` → `probe_parallel`
4. 平台注册表 `unlock_platforms.rs`：每个平台标注 catalog（video/tv/music/anime/sports/gaming/ai）和 regions（global/hk/tw/jp/kr/na/sa/eu/af/sea/oceania）
5. `--list-platform` 参数：列出所有支持平台，按目录和分区分组显示
6. `--platform-group` 支持分类名（video, music, gaming, ai）和分区名（hk, na, sea）以及 "all"
7. 平台名大小写不敏感，空格是名字的一部分
8. CLI 参数优先级链：CLI > 配置文件 > 默认值

**二、TUI 表格优化**

1. `display_width` 修复：变体选择符 (U+FE00-FE0F) 和 ZWJ (U+200D) 计为 0 宽度
2. `format_unlock_cell` 统一 5 列宽：有区域显示 "✅ SG"，无区域显示 "✅   "（补空格对齐）
3. `truncate_to_width` CJK 感知截断（CJK=2列，ASCII=1列）
4. 图例显示在表格底部

**三、Clippy 清理（17 项）**

1. `never_loop`：`for` 循环立即 `break` → `if let Some(first)`
2. `useless_format`：`format!("type=unlock")` → `"type=unlock".to_string()`
3. `unused_enumerate_index`：移除未使用的 `.enumerate()`
4. `manual_clamp`：手动 clamp → `.clamp()`
5. `single_match`：单分支 match → `if let`
6. `while_let_loop`：`loop { match }` → `while let`
7. `large_enum_variant`：`Probe(ProbeArgs)` → `Probe(Box<ProbeArgs>)`
8. `redundant_field_names`：`target_ip: target_ip` → `target_ip`
9. `dead_code`：未使用字段添加 `#[allow(dead_code)]`
10. `wildcard_in_or_patterns`：`"native" | _` → `_`
11. 其他：speedtest iterator 优化、unused imports 等

**四、配置修复**

1. YAML 锚点语法：`<<: *endpoint` → `endpoint: *endpoint`（`<<` 仅支持 mapping，不支持 sequence）
2. 配置文件 `unlockcheck` → `unlock`（serde rename 同步更新）
3. 测试文件注释修复（Hurl JSON body 中的 `#` 被当作注释）

**五、新增文件**

1. `src/unlock_platforms.rs` — 共享平台注册表（CLI 和 server 共用）
2. `src/endpoint.rs` — endpoint 解析和过滤
3. `crates/dping-server/src/unlock/mod.rs` — 服务端解锁检测模块
4. `crates/dping-server/src/unlock/platforms.rs` — re-export lib 注册表
5. `apitest/api-unlock.hurl` — unlock API 测试用例
6. `vendor/MediaUnlockTest` — Go 项目参考（submodule）

---

## 2026-06-29

### 大版本更新：代码审查修复 + httpload 探测 + 加密压缩 + UI 优化

**一、项目级代码审查修复（17 项）**

1. 🔴 icmp 探测类型合并（删除 icmp.rs，重定向到 ping + ping_mode=native）
2. 🔴 API 文档清理（删除 nattest、向后兼容、旧路由、过时配置示例）
3. 🔴 消除 main.rs handler 重复代码 ~200 行（提取 build_probe_params/build_probe_response/parse_encrypted_body）
4. 🔴 错误响应 content 改为 Option（None 时 JSON 为 null，不再硬编码 PingContent）
5. 🔴 UDP speedtest 服务端修复（Arc 重构 + 端口匹配 + 移除 break）
6. 🔴 jitter 统计修复（基于原始时间序列计算，而非排序后数据）
7. 🔴 加密文档全面更新（/api→/probe，api:→probe:，enc_key→encrypt.key，响应加密说明）
8. 🔴 Hurl 测试路由修复（/?→/probe?，9 个文件）
9. 🟡 build_probe_query 使用 URL 编码（form_urlencoded）
10. 🟡 CLI 帮助文本修正（--ping-mode）
11. 🟡 系统 ping 超时修复（使用 params.timeout_ms，平台区分 Linux/macOS）
12. 🟡 tui.rs UTF-8 字符切片 panic 修复（truncate_chars 按字符级截断）
13. 🟡 UDP speedtest 客户端移除 100 包上限（改 DONE 标记退出）
14. 🟡 TCP speedtest 支持 bind_ip 配置
15. 🟡 localdns 参数实现（localdns=yes 用系统 DNS）
16. 🟡 config serde default 与 Default impl 一致
17. 🟡 speedtest latency 实际测量

**二、加密通信重构**

1. chacha20poly1305 0.10→0.11 适配（nonce 生成改用 fastrand）
2. 加密 body 改为 raw octet-stream（不再 base64 + JSON 包装）
3. 加密时增加 zstd 压缩（JSON → zstd → encrypt → raw bytes）
4. Content-Type: application/octet-stream（加密时）

**三、新增 httpload 探测类型**

- 多协程并发下载测试，计算 Mbps P95
- 参数：--load-type（download/upload）、--coroutine（并发数，默认5）、--timeout（默认15s）、--ua（默认chrome）
- --httpload-preset 参数：支持 cn/cb/sg/jp/kr/us 等预设 URL
- 配置文件 httpload-preset 覆盖合并内置预设（cn/cb）
- 优先级：--target > 配置文件 target > --httpload-preset
- preset 不存在或空时显式报错
- simple view 表格视图（Download/Upload 列，性能着色）

**四、UI/UX 优化**

1. API 响应字段顺序固定（status→message→version→timestamp→server→client→data）
2. server 对象新增 version 字段
3. 版本号跟随 Cargo.toml（env!("CARGO_PKG_VERSION")）
4. serde_json 启用 preserve_order（debug 输出保持字段顺序）
5. --debug JSON 配色改为 jq 兼容方案（key 蓝色，string 绿色，number 默认，bool/null 黄色）
6. simple view 表格化：
   - 表头/分隔线天蓝色
   - ERROR 行合并输出，灰色
   - label 列取最大宽度，左对齐
   - RTT/丢包率/抖动 居中对齐，按阈值着色（绿/黄/红）
   - CJK 字符按 2 列宽计算
7. --view json 三段式结构（endpoint/error/response）

**五、Makefile 改进**

1. 新增 make dist（编译 Linux x64/arm64 + macOS arm64 + 稳定链接 + Ansible 部署）
2. dist-dping.yaml 支持传参（dping_version/dping_arch）

**修改文件**：40+ 文件
**新增文件**：crates/dping-server/src/probes/httpload.rs, examples/dping-cli.yaml

---

## 2026-06-27 (续5)

### DNS 显示优化 + JSON 视图

**变更内容**：

1. **Q1: DNS 多条记录分隔符**：
   - 保持 `\n` 分隔不变（TXT/HTTPS/SOA 等记录内部含空格，改空格会导致多条记录混淆）
   - decision: 不改为空格

2. **Q2: simple view dns 合并为一行**（`tui.rs`）：
   - 多条 answer 记录用空格连接为一行
   - CNAME 链也合并为一行
   - 格式：`label => CNAME: cname1 cname2 | answer1 answer2`

3. **Q3: JSON 视图重构为三段式结构**（`tui.rs`）：
   - 每个元素结构：`{endpoint: {label, host}, error: {code, msg}, response: {}}`
   - `error` 为 `{}` 表示无客户端异常
   - `response` 为服务器原始 JSON（客户端异常时为 null）
   - error code 规划：100=超时, 101=连接/DNS, 102=其他网络, 103=JSON 解析

**修改文件**：
- `crates/dping-cli/src/tui.rs`：`render_simple_dns` 显示全部行 + 新增 `render_json_results`
- `crates/dping-cli/src/main.rs`：view 分发添加 json 分支 + 帮助文本
- `docs/api.md`：CLI 参数表添加 `--view` 行

**变更内容**：

1. **🔴 Q1+Q2: UDP speedtest 服务端修复**：
   - 重构 `udp_server.rs` 为 `Arc<UdpSocket>` 共享模式
   - DOWNLOAD 从原始 socket 发送（修复端口不匹配导致客户端收不到数据）
   - 移除 UPLOAD 分支的 `break`（修复服务在第一个请求后终止）

2. **🔴 Q3: jitter 统计修复**（`stats.rs`）：
   - jitter 现在基于原始时间序列计算，而非排序后数据
   - 排序移到 jitter 计算之后

3. **🟡 Q9: UDP speedtest 客户端修复**（`client.rs`）：
   - 移除硬编码 100 包上限，改为 DONE 标记退出
   - 服务端发 1000 包，之前只收 100 包

4. **🟡 Q10: TCP speedtest 支持 bind_ip**：
   - `start_speedtest_servers` 接收 `bind_ips` 参数
   - `run_tcp_speedtest` / `run_udp_speedtest` 改为接收 `addr: &str`
   - `main.rs` 传入 `config.network.bind_ip`

5. **🟡 Q11: localdns 参数实现**（`dns.rs`）：
   - `localdns=yes` 时强制使用系统 DNS（忽略自定义 dns 参数）

6. **🟡 Q12: config default 一致性修复**（`config.rs`）：
   - `ProbeClientConfig.endpoint` 使用 `default_probe_endpoint()` 函数
   - serde default 与 Default impl 现在一致

7. **🔴 Q5: 加密文档更新**（`ENCRYPTION.md` + `ENCRYPTION_IMPLEMENTATION.md`）：
   - `/api` → `/probe`
   - `api: enc_key:` → `probe: encrypt: key:`
   - "响应不加密" → "响应自动加密"

8. **🔴 Q6: Hurl 测试路由修复**：
   - 所有 `api-*.hurl` 中 `/?type=` → `/probe?type=`

9. **🟡 Q7: api.md 错误响应示例更新**：
   - `content` 从硬编码 PingContent 改为 `null`

10. **🟡 Q17: TODO.md 描述更新**：
    - Phase 3 描述更新为当前实现（surge-ping、x509-parser 等）
    - Phase 2 路由格式更新

**修改文件**：
- `crates/dping-server/src/speedtest/udp_server.rs`：Arc 重构 + 端口修复
- `crates/dping-server/src/speedtest/tcp_server.rs`：接收 addr 参数
- `crates/dping-server/src/speedtest/mod.rs`：传入 bind_ips
- `crates/dping-server/src/main.rs`：传入 bind_ip
- `crates/dping-server/src/probes/dns.rs`：localdns 实现
- `crates/dping-cli/src/client.rs`：UDP 100 包限制移除
- `src/stats.rs`：jitter 统计修复
- `src/config.rs`：default_probe_endpoint 函数
- `docs/ENCRYPTION.md`：端点/配置键更新
- `docs/ENCRYPTION_IMPLEMENTATION.md`：端点/配置键更新
- `docs/api.md`：错误响应示例
- `TODO.md`：描述更新
- `apitest/api-*.hurl`（9 个文件）：路由修复

---

## 2026-06-27 (续4)

### 代码审查修复（7 项 Issue）

**变更内容**：

1. **🔴 Issue 1: 消除 main.rs handler 重复代码**（~200 行）：
   - 提取 `build_probe_params()` 共享函数：从 `HashMap<String, String>` 构建 `ProbeParams`
   - 提取 `build_probe_response()` 共享函数：执行探测并构建 `ApiResponse`
   - 提取 `parse_encrypted_body()` 函数：解析加密 POST 请求体
   - `handle_probe`（GET）和 `handle_probe_encrypted`（POST）现在只保留各自的请求解析逻辑
   - 任何参数变更只需修改一处

2. **🔴 Issue 2: 错误响应 content 类型修正**：
   - `ProbeResult.content` 从 `ProbeContent` 改为 `Option<ProbeContent>`
   - `ApiData.content` 从 `ProbeContent` 改为 `Option<ProbeContent>`（`skip_serializing_if = "Option::is_none"`）
   - 新增 `probes::empty_error_result()` 返回 `content: None` 的错误结果
   - 探测失败时 JSON 中 `content` 字段为 `null`，客户端通过 `status != 200` 判断错误
   - 所有 7 个 probe 模块的成功路径包 `Some(...)`

3. **🟡 Issue 3: URL 编码修复**：
   - `build_probe_query` 从 `format!` 手拼改为 `url::form_urlencoded::Serializer`
   - 解决 target/path/http_domain 包含 `&`、`=`、`#` 等字符时查询字符串错位的问题

4. **🟡 Issue 4: CLI 帮助文本修正**：
   - `--ping-mode` 帮助文本从错误的 `icmp or os (default: icmp)` 改为 `os or native (default: native)`

5. **🟡 Issue 5: 系统 ping 超时修复**：
   - `do_ping_system` 从硬编码 `-W 1000` 改为使用 `params.timeout_ms`
   - 平台区分：Linux `-W` 单位为秒，macOS 为毫秒

6. **🟡 Issue 6: UTF-8 字符切片 panic 修复**：
   - `tui.rs` 新增 `truncate_chars()` 辅助函数，按字符级截断
   - 替换全部 7 处 `&str[..n]` 字节切片，避免多字节字符（如中文标签）在边界处 panic

7. **🟡 Issue 7: Speedtest latency 实际测量**：
   - 从 `Ok(Ok(_)) => 0.0`（始终返回 0）改为用 `Instant` 测量 TCP 连接耗时

**修改文件**：
- `src/proto.rs`：`ApiData.content` 改为 `Option`
- `crates/dping-server/src/probes/mod.rs`：`ProbeResult.content` 改为 `Option`，新增 `empty_error_result()`
- `crates/dping-server/src/probes/ping.rs`：`Some(...)` 包裹 + timeout 修复
- `crates/dping-server/src/probes/tcping.rs`：`Some(...)` 包裹
- `crates/dping-server/src/probes/httping.rs`：`Some(...)` 包裹
- `crates/dping-server/src/probes/httpcheck.rs`：`Some(...)` 包裹
- `crates/dping-server/src/probes/dns.rs`：`Some(...)` 包裹
- `crates/dping-server/src/probes/mtr.rs`：`Some(...)` 包裹
- `crates/dping-server/src/probes/sslinfo.rs`：`Some(...)` 包裹
- `crates/dping-server/src/main.rs`：重构 handler，提取 3 个共享函数
- `crates/dping-cli/src/client.rs`：URL 编码 + speedtest latency 修复
- `crates/dping-cli/src/main.rs`：CLI 帮助文本修正
- `crates/dping-cli/src/tui.rs`：`truncate_chars()` + 7 处字节切片替换

**原因**：代码审查发现的 7 项问题修复，消除重复代码、修复语义错误、增强健壮性。

---

## 2026-06-27 (续3)

### icmp 探测类型合并 + 文档清理

**变更内容**：
1. **icmp 探测类型合并**：
   - 删除 `crates/dping-server/src/probes/icmp.rs` 文件
   - 修改 `crates/dping-server/src/probes/mod.rs`：
     - 移除 `pub mod icmp;` 声明
     - 将 `icmp` 探测类型重定向到 `ping` 类型，强制设置 `ping_mode=native`
   - 消除重复代码，保持 API 兼容性

2. **API 文档清理** (`docs/api.md`)：
   - 删除"向后兼容"章节（旧参数别名已全部清除）
   - 删除"旧 API（已废弃）"示例代码
   - 删除 `nattest` 探测类型和配置示例
   - 更新探测 API 路径：移除已删除的 `/` 路由，只保留 `/probe`
   - 更新 `icmp` 说明为 `ping` 的别名

3. **README.md 更新**：
   - 修复架构图：移除 `nattest(占位)`
   - 更新探测类型表：添加 `icmp` 类型，更新 `ping` 描述
   - 修复服务器启动命令：`--probe-server-port` → `--probe-port`
   - 修复探测命令：`api` 子命令 → `probe`，`--host` → `--target`
   - 修复配置文件示例：`probe-server` → `probe`，`speedtest-server` → `speedtest`

**修改文件**：
- `crates/dping-server/src/probes/mod.rs`：更新分发逻辑
- `crates/dping-server/src/probes/icmp.rs`：删除
- `docs/api.md`：全面清理过时内容
- `README.md`：修复旧命令格式和参数名
- `docs/PLAN_CURRENT.md`：添加更新日志
- `docs/HISTORY.md`：添加开发记录

**原因**：统一代码结构，消除重复实现，确保文档与最新代码一致。

---

## 2026-06-27 (续2)

### 加密通信响应加密修复

**问题**：客户端发送加密请求（`X-Enc: chacha20` + 加密 body），服务器正确解密请求但返回**明文**响应，严重安全漏洞。

**修复**：
1. **服务器端** (`crates/dping-server/src/main.rs` - `handle_probe_encrypted`)：
   - 在构建响应后，检查 `is_encrypted` 标志
   - 如果请求是加密的，使用 `crypto::encrypt_to_base64()` 加密响应 JSON
   - 返回格式 `{"data": "<base64-encrypted-json>"}`，附带 `X-Enc: chacha20` 响应头
   
2. **客户端** (`crates/dping-cli/src/client.rs` - `probe_single_post`)：
   - 接收响应后检查 `X-Enc` 响应头
   - 如果响应是加密的，从 `{"data": "..."}` 提取 base64 数据并解密
   - debug 输出显示解密后的明文内容

3. **测试脚本修复** (`apitest/run-tests.sh`)：
   - 清除 `DPING_SERVER_CONF` 环境变量避免加载加密配置导致测试失败
   - 修复 CLI 参数名：`--probe-server-port` → `--probe-port`

**验证**：端到端测试通过（CLI 加密发送 → 服务器解密 → 执行探测 → 加密响应 → CLI 解密显示）

---

## 2026-06-27 (续)

### Linux ICMP 修复 + 安全加固 + IPv6 绑定修复 + 子进程超时

**变更内容**：
1. **Linux 原生 ICMP 100% 丢包修复**：
   - `SOCK_DGRAM` → `SOCK_RAW`：Linux 内核会覆盖 `SOCK_DGRAM` 的 ICMP identifier，导致 reply ID 不匹配
   - 影响文件：`icmp.rs`（IPv4/IPv6）、`ping.rs`（`do_ping_native`）
2. **Simple 视图 ping_mode 读取修复**：
   - API v2 重构后 `ping_mode` 从 `data.content` 移到 `data` 级别，TUI 未同步更新
   - `tui.rs` 的 `render_simple_ping()` 改为从 `data.ping_mode` 读取
3. **IPv6 双栈绑定修复**：
   - 新增 `is_ipv6_supported()` 函数：尝试绑定 `[::]:0` 探测系统 IPv6 支持
   - 仅在支持 IPv6 时绑定 `[::]`（`IPV6_V6ONLY=false`），否则回退 `0.0.0.0`
   - 避免同时绑定 `0.0.0.0` 和 `[::]` 导致端口冲突
4. **Speedtest 端口 0 禁用**：
   - `port` 配置为 0 时跳过该端口，全部为 0 则完全禁用 speedtest 服务
5. **安全加固**：
   - 探测端点 `/api` → `/probe`，防止路径刺探和扫描
   - 未注册路径统一返回 403 Forbidden
   - 客户端同步更新所有 `/api` 引用为 `/probe`
6. **配置字段重命名**：
   - `probe-server` → `probe`，`speedtest-server` → `speedtest`（serde rename）
   - CLI 参数：`--probe-server-port` → `--probe-port`，`--speedtest-server-port` → `--speedtest-port`
7. **环境变量自动加载**：
   - 服务器：`DPING_SERVER_CONF` 非空且文件存在时自动作为 `-c` 参数
   - 客户端：`DPING_CLI_CONF` 同理
   - 优先级：CLI `-c` > 环境变量 > 默认
8. **子进程超时保护**：
   - `ping`：4 秒超时（`PING_SUBPROCESS_TIMEOUT_MS`），`cmd.output()` 包裹 `spawn_blocking + timeout`
   - `mtr`：10 秒超时（`MTR_SUBPROCESS_TIMEOUT_MS`），同模式

**修改文件**：
- `crates/dping-server/src/probes/icmp.rs`：`SOCK_DGRAM` → `SOCK_RAW`（IPv4+IPv6）
- `crates/dping-server/src/probes/ping.rs`：`SOCK_RAW` + 子进程超时 4s + seq 校验
- `crates/dping-server/src/probes/mtr.rs`：子进程超时 10s
- `crates/dping-server/src/main.rs`：路由 /probe + 403 fallback + IPv6 探测 + 环境变量 + CLI 参数重命名
- `crates/dping-server/src/speedtest/mod.rs`：端口 0 过滤
- `crates/dping-cli/src/client.rs`：`/api` → `/probe`
- `crates/dping-cli/src/main.rs`：环境变量自动加载
- `crates/dping-cli/src/tui.rs`：`render_simple_ping` 读取位置修复
- `src/config.rs`：serde rename `probe`/`speedtest`
- `apitest/api-encrypted.hurl`：URL 更新
- `apitest/api-ping.hurl`：URL 更新
- `docs/api.md`：配置示例和端点文档更新
- `examples/curl-examples.md`：curl 命令 URL 更新

---

### 加密测试修复 + X-Enc 头验证 + Debug 加密状态修复

**变更内容**：
1. **X-Enc 头验证**：服务器端添加加密算法验证，不支持的算法返回 400 "Unsupported encryption algorithm"
2. **加密测试修复**：
   - 移除 JSON body 中的行内注释（Hurl 中 `#` 被当作注释处理）
   - 修复 JSON 字段名：`$.data.probe_type` → `$.data.type`
   - 简化断言：使用 `>= 400` 检查错误状态码（兼容加密未配置的情况）
   - 修复 health 端点断言：`$.server` 返回主机名而非 "dping-server"
3. **MTR 测试修复**：简化测试，接受 MTR 在非 root 环境下失败的情况
4. **Debug 加密状态修复**：客户端 `--debug` 输出中 "Encrypted" 字段现在正确显示请求是否加密
   - 原问题：检查响应头中的 `X-Enc`，但服务器不返回此头
   - 修复：使用请求构建时的 `is_encrypted` 标志

**修改文件**：
- `crates/dping-server/src/main.rs`：添加 X-Enc 头验证逻辑
- `crates/dping-cli/src/client.rs`：修复 debug 输出的加密状态显示
- `apitest/api-encrypted.hurl`：修复测试断言和语法
- `apitest/api-mtr.hurl`：简化测试适配非 root 环境
- `src/config.rs`：修复 clippy 警告（derive Default）

---

### dping-cli 配置文件完整读取修复 + endpoint 端口自动补全 + 别名支持 + 视图模式

**问题**：
1. `dping-cli` 无法从配置文件读取 `type`、`sequence`、`target` 等参数，CLI 参数始终使用硬编码默认值覆盖配置文件
2. 配置文件中的 endpoint 缺少端口时（如 `192.168.11.41`），请求会发送到默认 HTTP 80 端口而非 6666
3. 无法为 endpoint 设置别名，结果视图只显示地址
4. TUI 视图信息过载，需要简洁的 simple 视图

**原因分析**：
1. `ProbeClientConfig` 缺少 `target`、`count`、`interval`、`timeout`、`port` 等字段
2. CLI `ProbeArgs` 使用 `default_value`（如 `default_value = "ping"`），clap 始终填充值，无法区分"用户显式设置"与"使用默认值"
3. `main.rs` 直接使用 `args.r#type`、`args.sequence`，从未回退到配置文件

**修复方案**：
1. `ProbeClientConfig` 添加所有可配置字段（`target`、`count`、`interval`、`timeout`、`port`、`inet`、`tcping_mode`、`method`、`http_domain`、`path`、`ua`、`ssl`、`qtype`、`dns`、`request_method`、`view`）
2. `ProbeArgs` 所有可配置字段改为 `Option<T>`（移除 `default_value`）
3. `main.rs` 添加配置解析逻辑：CLI > config > default
4. `build_probe_query` 使用 `unwrap_or(default)` 处理 `Option` 字段
5. `Config` enum 的 `Server`/`Client` 变体改用 `Box<T>` 修复 clippy `large_enum_variant` 警告
6. endpoint 端口自动补全：缺少端口时自动添加 `:6666`
7. **endpoint 别名支持**：格式 `地址|[别名]`，解析后地址用于请求，别名用于 TUI 显示
8. **视图模式**：`--view` 参数支持 `simple`（默认）和 `tui` 两种模式

**配置文件格式**：
```yaml
endpoint:
  - "192.168.11.41|梧州-移动"
  - "node.example.com|新加坡5-clawcloud"
  - "10.0.0.1:8080|自定义端口"
view: simple  # simple 或 tui
```

**simple 视图格式**：
- ping/tcping/httping: `LABEL => P95 / 丢包率 / 抖动`
- dns: `LABEL => answer`
- sslinfo: `LABEL => 颁发者 剩余天数`
- 其他类型自动回退到 tui 视图

**验证**：
- `dping-cli -c dist/dping-cli.yaml probe --debug`：type=tcping, target=https://www.baidu.com, sequence=parallel, 加密启用 ✅
- CLI 参数覆盖：`--type ping --target www.google.com` 正确覆盖配置文件 ✅
- 无配置文件：使用硬编码默认值 ✅
- 端口补全：`192.168.11.41` → `192.168.11.41:6666`，已有端口的不重复添加 ✅
- 别名显示：TUI 结果视图显示 "梧州-移动" 而非 "192.168.11.41:6666" ✅
- 视图模式：`--view simple` 显示简洁视图，`--view tui` 显示详细表格 ✅

**修改文件**：
- `src/config.rs`：`ProbeClientConfig` 添加 16 个新字段（含 view），`Config` enum Box 化
- `crates/dping-cli/src/main.rs`：`ProbeArgs` 改为 `Option<T>`，添加配置解析逻辑、端口自动补全、别名解析、视图模式分支
- `crates/dping-cli/src/client.rs`：`build_probe_query` 处理 `Option` 字段
- `crates/dping-cli/src/tui.rs`：添加 `render_simple_results` 及辅助函数
- `crates/dping-server/src/main.rs`：适配 `Box<ServerConfig>` 解引用

---

## 2026-06-26

### ChaCha20 加密通信 + api-server → probe-server 重命名

**变更内容**：
- 实现 ChaCha20-Poly1305 加密通信功能
- 新增 `src/crypto.rs` 模块：加密/解密核心实现
- 新增 `EncryptConfig` 配置：支持服务器端加密配置
- 简化加密配置：移除 `enabled` 字段，`require_enc` 改为 `EncryptMode` 枚举（`yes`/`no`/`follow`）
- 服务器端 `/api` 端点支持 POST + 加密请求
- 客户端新增 `--enc` 参数支持加密发送
- 客户端新增 `--debug` 参数：打印请求/响应详细信息
- 修复服务器配置文件解析：支持 `dping-server:` 包装格式
- 将 `api-server` 重命名为 `probe-server` 以保持语义一致

**修改文件**：
- `Cargo.toml`：添加 chacha20poly1305、base64 依赖
- `src/crypto.rs`：新建加密/解密模块
- `src/config.rs`：添加 EncryptConfig，重命名 ApiServerConfig → ProbeServerConfig
- `src/lib.rs`：添加 crypto 模块导出
- `crates/dping-server/src/main.rs`：添加 POST 路由，重命名 CLI 参数
- `crates/dping-cli/src/client.rs`：添加加密发送支持
- `crates/dping-cli/src/main.rs`：添加 --enc 参数
- `apitest/api-encrypted.hurl`：新建加密测试用例
- `docs/ENCRYPTION.md`：新建加密文档
- `examples/server-encrypted.yaml`：服务器配置示例
- `examples/client-encrypted.yaml`：客户端配置示例
- 更新所有文档中的 api-server → probe-server 引用

---

### 配置重构 + 参数收敛 + 颜色高亮

**变更内容**：
1. **加密配置位置调整**：服务器 `encrypt` 从 `ServerConfig` 移到 `ProbeServerConfig`，便于理解
2. **客户端配置重构**：`ApiClientConfig` → `ProbeClientConfig`，新增 `ClientEncryptConfig` 含 `require-enc` 字段
3. **request_method 参数**：添加 `--request-method` (GET/POST)，加密时自动强制为 POST
4. **参数收敛**：根据 probe type 只发送相关参数（如 ping 不再发送 port/method/ua 等）
5. **版本号传递**：客户端发送 `User-Agent: dping-cli/{version}` header
6. **颜色高亮**：debug 输出支持 ANSI 颜色（使用 colored 库）

**修改文件**：
- `src/config.rs`：重构配置结构体，添加 RequestMethod/ClientEncryptConfig
- `crates/dping-server/src/main.rs`：更新加密配置路径，添加调试日志
- `crates/dping-cli/src/main.rs`：添加 --request-method 参数，更新配置引用
- `crates/dping-cli/src/client.rs`：重写：参数收敛、版本号、颜色高亮
- `examples/server-encrypted.yaml`：更新配置格式
- `examples/client-encrypted.yaml`：更新配置格式
- `Cargo.toml`：添加 colored 依赖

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

## 2026-06-30 (续)

### 更新 README 文档

**更新内容**：
- 在 Features 部分添加 Media Unlock Detection 功能说明（179 平台、平台/地区分组、并发检测、加密通信）
- 在 Quick Start 部分添加 unlock 命令示例（全部平台、指定平台、按地区、列出平台）
- 更新 Project Structure 部分，添加 `unlock_platforms.rs` 和 `unlock/` 模块
- 版本号更新到 2026.6.30

**修改文件**：`README.md`、`Cargo.toml`、`Cargo.lock`
