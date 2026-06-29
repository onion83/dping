# ChaCha20-Poly1305 加密通信

## 概述

dping 支持使用 ChaCha20-Poly1305 AEAD 加密算法保护客户端与服务器之间的通信。

## 工作原理

### 加密流程

1. **客户端**将探测参数序列化为 JSON
2. 使用预共享密钥进行 ChaCha20-Poly1305 加密
3. 生成随机 12 字节 nonce，与密文拼接
4. Base64 编码后放入 POST body 的 `data` 字段
5. 设置 HTTP 头 `X-Enc: chacha20`

### 请求格式

```
POST /probe HTTP/1.1
Content-Type: application/json
X-Enc: chacha20

{
    "data": "<base64-encoded-encrypted-json>"
}
```

### 数据格式

加密后的数据格式：
```
[12 字节 nonce][加密后的密文][16 字节认证标签]
```

## 配置

### 服务器配置

```yaml
dping-server:
  probe:
    encrypt:
      algorithm: chacha20
      key: "your-secret-key-2026"
      require-enc: follow  # yes | no | follow (default)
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
# 使用加密
dping-cli probe --endpoint server:6666 --type ping --target example.com --enc "your-secret-key-2026"

# 不使用加密（默认）
dping-cli probe --endpoint server:6666 --type ping --target example.com

# 使用加密并启用调试输出
dping-cli probe --endpoint server:6666 --type ping --target example.com --enc "your-secret-key-2026" --debug
```

## 安全说明

### 密钥管理

- 密钥应为预共享密钥，长度建议 16 字节以上
- 短密钥会自动重复填充到 32 字节
- 长密钥会截断到 32 字节

### 安全特性

- **机密性**：ChaCha20 流密码加密
- **完整性**：Poly1305 认证标签验证
- **新鲜性**：每次加密使用随机 nonce

### 已知限制

- HTTP 头（User-Agent 等）无法加密
- URL 路径（`/probe`）明文可见
- 如需完全隐藏通信内容，请使用 HTTPS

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
# 启动服务器
cargo run --bin dping-server -- -c server.yaml

# 使用加密发送请求（加密请求会自动使用 POST，响应也会被加密）
cargo run --bin dping-cli -- probe \
    --endpoint 127.0.0.1:6666 \
    --type ping \
    --target example.com \
    --count 1 \
    --enc "test-key-123"
```

## 故障排除

### 常见错误

1. **Decryption failed: InvalidNonceLength**
   - 原因：加密数据格式错误
   - 解决：检查密钥是否匹配

2. **Decryption failed: Error**
   - 原因：密钥不匹配或数据损坏
   - 解决：确保客户端和服务器使用相同密钥

3. **Encryption not configured on server**
   - 原因：服务器未配置加密密钥
   - 解决：在服务器配置中添加 `encrypt.key`

4. **Encryption required**
   - 原因：服务器设置 `require-enc: yes` 但客户端未加密
   - 解决：客户端添加 `--enc` 参数

5. **Encryption rejected**
   - 原因：服务器设置 `require-enc: no` 但客户端发送了加密请求
   - 解决：客户端移除 `--enc` 参数或使用 `require-enc: follow`

## 实现细节

### 依赖

```toml
chacha20poly1305 = "0.10"
base64 = "0.22"
```

### 模块

- `src/crypto.rs`：加密/解密核心实现
- `crates/dping-server/src/main.rs`：服务器端加密处理
- `crates/dping-cli/src/client.rs`：客户端加密发送

### API 兼容性

- 完全向后兼容：现有 GET 请求不受影响
- `/probe` 端点同时支持 GET 和 POST
- POST 请求支持加密和非加密两种模式
- 加密请求的响应也会被加密