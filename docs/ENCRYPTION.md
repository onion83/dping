# Noise 加密通信

## 概述

dping 使用 **Noise transport 隧道**保护客户端与服务器之间的通信，覆盖 probe、unlock、shell 以及 remote 文件传输四大模块。

加密在**传输层**完成：整个 HTTP 交换（请求行、头部、正文）都在 Noise 加密流内传输，对外只暴露一次握手和一串密文帧。旧的 `X-Enc` 应用层加密（逐条消息握手）**已移除**——携带 `X-Enc` 头的请求会被服务器以 400 明确拒绝。

协议说明：握手受 `Noise_NN_psk0_25519_ChaChaPoly_SHA256` 启发，但**有意不与标准 Noise 库（如 snow）线兼容**——`MixKey` 的 HKDF 第二个输出直接用作 AEAD 密钥。两端运行同一份代码，协议自洽。

相比旧的 ChaCha20-Poly1305 应用层加密，隧道模式带来：

- **前向保密**：应用数据由每次会话全新 X25519 临时密钥对的 DH 结果保护，泄露 PSK 也无法解密录制的历史流量。
- **双向 PSK 认证**：PSK 在握手最开始就混入链密钥（`MixKey`），密钥错误或被篡改都会导致解密失败。
- **会话绑定（Transcript binding）**：握手的每个字节都折叠进 `h`（MixHash），把已认证的握手记录与加密载荷绑定。
- **无需证书 / PKI**：唯一的信任根是用户配置的 `encrypt.key`。
- **恰好 1 个 RTT**：握手只需两条消息，之后才建立 HTTP 会话。
- **元数据隐藏**：URL 路径、头部、正文全部加密（旧 X-Enc 模式下路径与头部明文可见）。

> 本协议为自定义实现，未经过独立密码学审计。下文列出设计机制，不构成安全认证。加密仅覆盖 API 通道，独立 TCP/UDP 测速与外部 iperf3 不在隧道内。

## 工作原理

### 连接识别

服务器在**同一端口**同时服务明文 HTTP/1.1 与隧道连接，通过每个连接的前 4 字节自动识别：

- `NOIS`（隧道 magic）→ 执行 Noise 握手，之后整个 HTTP 交换在密文流内进行；
- 其他 → 视为明文 HTTP/1.1（请求行永远以方法名开头，与 `NOIS` 不冲突）。

识别与握手在每个连接的首次 I/O 中惰性驱动（不阻塞 accept 循环），整体有 10 秒超时。

### 握手格式（1-RTT）

```
client -> server: "NOIS" || msg1
server -> client: msg2
msg1 = e_pub(32) || ChaChaPoly(空载荷)   // 固定 48 字节
msg2 = e_pub(32) || ChaChaPoly(空载荷)   // 固定 48 字节
```

- `e_pub` 是发送方的临时公钥（32 字节 X25519）。
- AEAD 密钥来自链密钥 `ck`，`ad = h`（MixHash 后的握手摘要）。

PSK 派生：`derive_psk(key) = HKDF-SHA256(salt="dping-noise-v1", ikm=key, info="psk")`（32 字节）。

### 传输帧

握手完成后双方 `Split(ck)` 派生两个方向的会话密钥（客户端→服务端 k1，反向 k2），后续字节按长度前缀帧传输：

```
frame = u32be(len) || ChaChaPoly(session_key, nonce=counter, plaintext)
单帧明文 ≤ 64 KiB；len 必须满足 16 ≤ len ≤ 64 KiB + 16（超限立即断开，防内存 DoS）
```

HTTP/1.1 请求与响应原样在该帧流上运行（hyper 两端无感知）。

## 配置

### 服务器配置

```yaml
dping-server:
  probe:
    encrypt:
      key: "your-secret-key-2026"
      require-enc: follow  # yes | no | follow (default)
  remote:
    enable: true
    encrypt:
      require-enc: yes      # 隧道握手仍使用 probe.encrypt.key
```

- `probe.encrypt.key`：唯一的隧道握手预共享密钥，使用足够长的随机值，拒绝空白密钥。`remote.encrypt` 只控制该模块的策略，不提供独立握手密钥。
- `require-enc`：
  - `follow`（默认）：明文与隧道都接受；
  - `yes`：只接受隧道连接，明文返回 403 "Encryption required"；
  - `no`：拒绝隧道连接（返回 403 "Encryption not allowed"）。
- 旧配置中的 `algorithm: noise` 字段已不再使用，会被忽略。

**安全门禁**：未配置 `encrypt.key` 且监听地址非纯回环时，服务器启动阶段会强制禁用 `shell.enable` / `remote.enable` 并输出错误日志（防止在公网暴露无鉴权的远程命令执行 / 文件读写）。

Shell 和 Remote 无论 `require-enc` 模式及监听地址如何，都必须通过真实认证隧道访问；回环地址仅豁免启动时的功能禁用门禁，不豁免逐请求认证。外来 `x-noise-tunnel` 头会被移除，连接状态由监听器确定。`/health` 不要求认证。

### 客户端配置

```yaml
dping-cli:
  probe:
    endpoint:
      - "server1:6666"
    encrypt:
      key: "your-secret-key-2026"
```

### 命令行参数

```bash
# 加密 probe
dping-cli probe ping example.com --endpoint server:6666 --enc "your-secret-key-2026"

# 加密 remote 下载 / 上传
dping-cli remote get /server/path/file.bin /local/dest --endpoint server:6666 --enc "your-secret-key-2026"
dping-cli remote put /local/file.bin /server/dest --endpoint server:6666 --enc "your-secret-key-2026"
```

配置了 `--enc`（或配置文件中的 `encrypt.key`）时，客户端自动使用 Noise 隧道；未提供时走明文。

## 安全说明

### 密钥管理

- `encrypt.key` 即预共享密钥（PSK），通过 HKDF-SHA256 派生为固定 32 字节 Noise PSK，不直接用作对称密钥。
- 密钥错误 / 缺失 / 被篡改都会在握手阶段失败（连接直接断开）。
- 服务器启动日志**不会**输出密钥的任何部分。

### 安全特性

- **机密性**：ChaCha20-Poly1305 AEAD。
- **完整性 / 认证**：Poly1305 认证标签 + Noise 握手 transcript 绑定。
- **前向保密**：应用数据由每次会话的临时 DH 派生密钥保护。
- **元数据隐藏**：HTTP 路径与头部也在密文内。
- **无 PKI**：仅依赖 PSK。

### 已知限制

- 隧道不提供对服务器身份的公钥认证——PSK 泄露者可双向冒充（Noise_NN 模式固有限制）。
- 流量分析仍可观察到连接级特征（握手大小、时序）。
- 明文模式下无任何保护；公网部署请配置 `encrypt.key` 并视需要 `require-enc: yes`。

## 测试

### 运行单元测试

```bash
cargo test --workspace --locked
```

`src/noise.rs` 内含握手、错误密钥/篡改拒绝、大 payload 分块传输等回归测试。

### 运行 hurl 测试

```bash
cd apitest
hurl api-encrypted.hurl
```

其中包含"携带 `X-Enc` 头的请求被拒绝"的回归用例。

## 故障排除

### 常见错误

1. **Noise tunnel: handshake ... failed / timed out**
   - 原因：PSK 不匹配、对端不是 dping 服务器、或网络中断。
   - 解决：确保客户端 `--enc` 与服务器端 `encrypt.key` 完全一致。

2. **400 X-Enc application-layer encryption was removed**
   - 原因：使用了旧版本的应用层加密请求。
   - 解决：升级客户端，使用 `--enc`（Noise 隧道）。

3. **403 Encryption required**
   - 原因：服务器 `require-enc: yes` 但客户端未加密。
   - 解决：客户端添加 `--enc` 参数。

4. **403 Encryption not allowed**
   - 原因：服务器 `require-enc: no` 但客户端使用了隧道。
   - 解决：客户端移除 `--enc`，或服务器改用 `require-enc: follow`。

5. **shell.enable / remote.enable force-DISABLED for safety**
   - 原因：未配置 `encrypt.key` 且监听地址非纯回环时，危险端点被安全门禁强制禁用。
   - 解决：配置 `probe.encrypt.key` 并通过 `--enc` 访问；仅修改回环监听不会豁免 Shell/Remote 的隧道认证。

## 实现细节

### 依赖

```toml
x25519-dalek = { version = "2", features = ["static_secrets"] }
hkdf = "0.12"
sha2 = "0.10"
chacha20poly1305 = "0.11"
getrandom = "0.2"
```

### 模块

- `src/noise.rs`：PSK 派生、握手、传输帧 `NoiseStream`（`AsyncRead`/`AsyncWrite`）、会话密钥（含单元测试）。
- `crates/dping-server/src/noise_listener.rs`：统一监听——同一端口自动识别明文/隧道连接。
- `crates/dping-cli/src/noise_http.rs`：客户端隧道 HTTP（连接 + 握手 + hyper 会话）。

### 兼容性

- 明文 GET / POST 请求不受影响（`require-enc: follow` 默认）。
- 旧 `X-Enc` 应用层加密请求被服务器明确拒绝（400）。
- 连接识别 magic 固定为 `NOIS`（`src/noise.rs` 的 `TUNNEL_MAGIC`）。
