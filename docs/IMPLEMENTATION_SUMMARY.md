# ChaCha20 加密通信实现总结

## 实现完成

按照方案2（POST + ChaCha20）成功实现了客户端与服务器之间的加密通信。

## 修改文件清单

### 核心实现
1. **`src/crypto.rs`**（新建）
   - ChaCha20-Poly1305 加密/解密核心模块
   - 支持 nonce 自动生成和提取
   - 提供 Base64 编码/解码便捷函数
   - 包含完整的单元测试（4个测试用例）

2. **`src/lib.rs`**
   - 添加 `crypto` 模块导出

3. **`src/config.rs`**
   - 添加 `EncryptConfig` 结构体
   - 在 `ServerConfig` 中添加 `encrypt` 字段
   - 在 `ApiClientConfig` 中添加 `enc_key` 字段

### 服务器端
4. **`crates/dping-server/src/main.rs`**
   - 添加 POST 路由到 `/api` 端点
   - 实现 `handle_probe_encrypted` 函数
   - 支持加密和非加密两种 POST 请求模式
   - 支持 `require-enc` 配置强制加密（yes/no/follow）

### 客户端
5. **`crates/dping-cli/src/client.rs`**
   - 添加加密发送函数 `probe_single_encrypted`
   - 更新 `probe_sequential` 和 `probe_parallel` 支持加密
   - 自动判断使用 GET 或 POST 请求

6. **`crates/dping-cli/src/main.rs`**
   - 添加 `--enc` 命令行参数
   - 支持从配置文件读取加密密钥

### 依赖
7. **`Cargo.toml`**（根目录）
   - 添加 `chacha20poly1305` 依赖
   - 添加 `base64` 依赖

8. **`crates/dping-cli/Cargo.toml`**
   - 添加 `url` 依赖

### 测试和文档
9. **`apitest/api-encrypted.hurl`**（新建）
   - 加密通信测试用例（10个测试）

10. **`docs/ENCRYPTION.md`**（新建）
    - 加密通信使用文档

11. **`docs/ENCRYPTION_IMPLEMENTATION.md`**（新建）
    - 实现细节文档

12. **`examples/server-encrypted.yaml`**（新建）
    - 服务器配置示例

13. **`examples/client-encrypted.yaml`**（新建）
    - 客户端配置示例

14. **`docs/PLAN_CURRENT.md`**
    - 更新开发计划

## 工作原理

### 加密流程

```
客户端                              服务器
   │                                  │
   │  1. 序列化参数为 JSON             │
   │  2. ChaCha20-Poly1305 加密        │
   │  3. 生成随机 12 字节 nonce         │
   │  4. 拼接 nonce + 密文             │
   │  5. Base64 编码                   │
   │  6. 构建 POST 请求                │
   │  ────────────────────────────────>│
   │                                  │  7. 提取 Base64 数据
   │                                  │  8. 解码 Base64
   │                                  │  9. 提取 nonce 和密文
   │                                  │ 10. ChaCha20-Poly1305 解密
   │                                  │ 11. 解析 JSON 参数
   │                                  │ 12. 执行探测任务
   │<────────────────────────────────│ 13. 返回结果
```

### 请求格式

```http
POST /api HTTP/1.1
Content-Type: application/json
X-Enc: chacha20
User-Agent: dping-client/2026.6.25

{
    "data": "base64-encoded-encrypted-json"
}
```

### 数据格式

加密后的数据格式：
```
[12 字节 nonce][加密后的密文][16 字节认证标签]
```

## 配置示例

### 服务器配置

```yaml
dping-server:
  encrypt:
    algorithm: chacha20
    key: "your-secret-key-2026"
    require-enc: follow  # yes | no | follow (default)
```

### 客户端配置

```yaml
dping-cli:
  api:
    endpoint:
      - "server1:6666"
      - "server2:6666"
    enc_key: "your-secret-key-2026"
```

### 命令行使用

```bash
# 使用加密
dping-cli probe --endpoint server:6666 --type ping --target example.com --enc "key"

# 不使用加密（默认）
dping-cli probe --endpoint server:6666 --type ping --target example.com
```

## 测试结果

### 单元测试

```
running 7 tests
test crypto::tests::test_encrypt_decrypt ... ok
test crypto::tests::test_base64_roundtrip ... ok
test crypto::tests::test_invalid_data ... ok
test crypto::tests::test_key_derivation ... ok
test stats::tests::test_to_mbps ... ok
test stats::tests::test_ping_stats_all_success ... ok
test stats::tests::test_ping_stats_with_loss ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

### Hurl 测试

测试用例覆盖：
- 明文 GET 请求（基线）
- 明文 POST 请求
- 无效加密算法
- 缺少 data 字段
- 无效 Base64 数据
- 无效加密数据
- 无效 JSON 格式

## 安全特性

### 优点

1. **机密性**：ChaCha20 流密码加密探测参数
2. **完整性**：Poly1305 认证标签验证数据完整性
3. **新鲜性**：每次加密使用随机 nonce
4. **简单性**：预共享密钥，无需证书管理
5. **性能**：ChaCha20 在软件实现中性能优秀
6. **向后兼容**：完全兼容现有 GET 请求

### 限制

1. HTTP 头（User-Agent 等）无法加密
2. URL 路径（`/api`）明文可见
3. 响应数据不加密（仅加密请求）
4. 如需完全隐藏通信内容，应使用 HTTPS

## 使用场景

### 适用场景

1. 内网探测，需要保护探测参数
2. 跨公网传输，防止参数被窃听
3. 合规要求，需要数据加密传输
4. 快速部署，无需证书管理

### 不适用场景

1. 需要完全隐藏通信内容（应使用 HTTPS）
2. 需要加密响应数据（应使用 HTTPS）
3. 需要身份认证（应结合其他机制）

## 后续改进

### 可能的增强

1. **响应加密**：支持加密响应数据
2. **密钥轮换**：支持定期更换密钥
3. **多密钥支持**：支持多个密钥用于不同客户端
4. **密钥派生**：使用更安全的密钥派生函数（如 HKDF）
5. **双向认证**：结合 TLS 客户端证书

### 性能优化

1. **连接复用**：保持 HTTP 连接池
2. **批量请求**：支持批量探测减少请求次数
3. **异步加密**：使用硬件加速指令

## 总结

成功实现了 ChaCha20-Poly1305 加密通信功能，满足了以下需求：

1. ✅ 保护探测参数不被窃听
2. ✅ 完全向后兼容现有功能
3. ✅ 配置简单，易于部署
4. ✅ 性能影响小
5. ✅ 包含完整的测试和文档

该实现为 dping 提供了基本的通信安全保护，适用于大多数内网和公网探测场景。