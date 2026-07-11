# Noise 加密通信

## 概述

dping 使用 **Noise 协议**（`Noise_NN_psk0_25519_ChaChaPoly_SHA256`）保护客户端与服务器之间的通信，覆盖 probe、unlock、shell 以及 remote 文件传输四大模块。

相比原先基于 ChaCha20-Poly1305 之上的自定义应用层加密，Noise 握手带来以下收益：

- **前向保密**：每次请求都使用全新的 X25519 临时密钥对，泄露预共享密钥（PSK）也无法解密历史流量。
- **双向 PSK 认证**：PSK 在握手最开始就混入链密钥（`MixKey`），密钥错误或被篡改都会导致解密失败。
- **会话绑定（Transcript binding）**：握手的每个字节都折叠进 `h`（MixHash），把已认证的握手记录与加密载荷绑定。
- **无需证书 / PKI**：唯一的信任根是用户配置的 `encrypt.key`。
- **恰好 1 个 RTT**：握手只需两条消息（请求 + 响应），契合单次 HTTP 请求/响应模型。

## 工作原理

### 握手格式（1-RTT，Noise_NN_psk0）

```
message 1 (client -> server): e_pub(32) || ChaChaPoly(ct_request)
message 2 (server -> client): e_pub(32) || ChaChaPoly(ct_response)
```

- `e_pub` 是发送方的临时公钥（32 字节 X25519）。
- `ct_*` 是用当前链密钥 `ck` 对 AEAD 明文做 ChaCha20-Poly1305 加密的结果（含 16 字节认证标签），`ad = h`（MixHash 后的握手摘要）。
- 在 HTTP 上，请求/响应体就是上述二进制消息，并带 `X-Enc: noise` 头。

PSK 派生：`derive_psk(key) = HKDF-SHA256(salt="dping-noise-v1", ikm=key, info="psk")`（32 字节）。
握手链路初始化：`ck0 = MixKey(SHA256("Noise_NN_25519_ChaChaPoly_SHA256"), psk)`。

### 大文件流加密（remote 模块）

remote 文件传输的载荷可能远大于单次握手消息能容纳的体积，因此使用从 PSK 派生的会话密钥做分块 AEAD 流加密：

```
stream_key = MixKey(SHA256(protocol_name), psk)   // 仅依赖 PSK，双方独立计算
STREAM_CHUNK = 65536 (64 KiB)
每 0 基索引块 i: ChaChaPoly(stream_key, nonce=i, plaintext_chunk)
密文帧 = 拼接的若干 (65536 + 16) 字节块 + 末块（可能更短）
```

- 下载（GET）：响应 = `msg2(48 字节) || seal_stream(file)`。
- 上传（PUT）：请求 = `[u32 msg1_len][msg1][seal_stream(file)]`，响应 = `msg2(48 字节)`。

> 注意：大文件流加密使用 `stream_key`（由 PSK 派生），而非原始 PSK，且不再具备每次传输的前向保密；握手本身仍对前导元数据提供前向保密。

## 配置

### 服务器配置

```yaml
dping-server:
  probe:
    encrypt:
      algorithm: noise
      key: "your-secret-key-2026"
      require-enc: follow  # yes | no | follow (default)
  remote:
    enable: true
    encrypt: *encrypt       # 复用 probe 的 noise 配置，对 remote 传输加密
```

### 客户端配置

```yaml
dping-cli:
  probe:
    endpoint:
      - "server1:6666"
      - "server2:6666"
    encrypt:
      key: "your-secret-key-2026"
```

### 命令行参数

```bash
# 加密 probe
dping-cli probe --endpoint server:6666 --type ping --target example.com --enc "your-secret-key-2026"

# 加密 remote 下载
dping-cli remote get /server/path/file.bin /local/dest --endpoint server:6666 --enc "your-secret-key-2026"

# 加密 remote 上传
dping-cli remote put /local/file.bin /server/dest --endpoint server:6666 --enc "your-secret-key-2026"

# 调试输出
dping-cli probe --endpoint server:6666 --type ping --target example.com --enc "your-secret-key-2026" --debug
```

未提供 `--enc` 时走明文（要求服务器 `require-enc` 为 `follow` 或 `no`）。

## 安全说明

### 密钥管理

- `encrypt.key` 即预共享密钥（PSK），建议 16 字节以上。
- 通过 HKDF-SHA256 派生为固定 32 字节 Noise PSK，不直接用作对称密钥。
- 密钥错误 / 缺失 / 被篡改都会在握手阶段被拒绝（401 / 500）。

### 安全特性

- **机密性**：ChaCha20-Poly1305 AEAD 加密。
- **完整性 / 认证**：Poly1305 认证标签 + Noise 握手 transcript 绑定。
- **前向保密**：握手使用一次性 X25519 临时密钥（元数据交换层面）。
- **无 PKI**：仅依赖 PSK，无需证书。

### 已知限制

- HTTP 头（User-Agent、`X-Enc` 等）不加密，仅标明使用了 noise。
- URL 路径（`/probe`、`/remote/get` 等）明文可见。
- 如需完全隐藏通信内容与元数据，请使用 HTTPS（传输层 TLS）。

## 测试

### 运行单元测试

```bash
cargo test
```

### 运行 hurl 测试

```bash
cd apitest
hurl api-encrypted.hurl
```

### 手动测试

```bash
# 启动服务器（带 noise 加密配置）
cargo run --bin dping-server -- -c server.yaml

# 加密 probe（自动使用 Noise 握手，响应同样被加密）
cargo run --bin dping-cli -- probe \
    --endpoint 127.0.0.1:6666 \
    --type ping \
    --target example.com \
    --count 1 \
    --enc "test-key-123"
```

## 故障排除

### 常见错误

1. **Handshake failed: Noise open failed ...**
   - 原因：PSK（密钥）不匹配或请求被篡改。
   - 解决：确保客户端 `--enc` 与服务器端 `encrypt.key` 完全一致。

2. **400 Unsupported encryption algorithm**
   - 原因：发送了 `X-Enc` 头但算法不是 `noise`（当前唯一支持的算法）。
   - 解决：使用 Noise（客户端加 `--enc` 即自动采用 noise）。

3. **Encryption key not configured**
   - 原因：服务器收到加密请求但未配置 `encrypt.key`。
   - 解决：在服务器配置中添加 `encrypt.key`。

4. **403 Encryption required**
   - 原因：服务器 `require-enc: yes` 但客户端未加密。
   - 解决：客户端添加 `--enc` 参数。

5. **403 Encryption not allowed**
   - 原因：服务器 `require-enc: no` 但客户端发送了加密请求。
   - 解决：客户端移除 `--enc` 或使用 `require-enc: follow`。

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

- `src/noise.rs`：Noise_NN_psk0 握手、PSK 派生、流加密/解密核心实现（含单元测试）。
- `crates/dping-server/src/main.rs`：`handle_encrypted_post` 统一处理 probe/unlock/shell 的 Noise 握手。
- `crates/dping-server/src/remote.rs`：remote GET/PUT 的 Noise 握手与流加密。
- `crates/dping-cli/src/client.rs`：客户端 probe/unlock/shell 加密发送与响应解密。
- `crates/dping-cli/src/remote.rs`：客户端 remote download/upload 加密与解密。

### API 兼容性

- 未加密的 GET / POST 请求不受影响（`require-enc: follow` 默认）。
- `/probe`、`/unlock`、`/shell` 均同时支持明文与 `X-Enc: noise` 加密。
- `/remote/get`、`/remote/put` 支持明文与 noise 加密两种模式，加密响应带 `X-Enc: noise` 头。
- 加密请求的响应同样会被加密。
