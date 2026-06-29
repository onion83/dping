# ChaCha20 加密通信实现总结

## 实现概述

按照方案2（POST + ChaCha20）实现了客户端与服务器之间的加密通信。

## 修改的文件

### 1. `Cargo.toml`
- 添加 `chacha20poly1305` 依赖（ChaCha20-Poly1305 AEAD 加密）
- 添加 `base64` 依赖（加密数据编码）

### 2. `src/crypto.rs`（新建）
- 实现 ChaCha20-Poly1305 加密/解密模块
- 支持 nonce 自动生成和提取
- 提供 Base64 编码/解码便捷函数
- 包含完整的单元测试

### 3. `src/lib.rs`
- 添加 `crypto` 模块导出

### 4. `src/config.rs`
- 添加 `EncryptConfig` 结构体（服务器端加密配置）
- 在 `ServerConfig` 中添加 `encrypt` 字段
- 在 `ProbeClientConfig` 中添加 `encrypt.key` 字段（客户端加密密钥）

### 5. `crates/dping-server/src/main.rs`
- 添加 POST 路由到 `/probe` 端点
- 实现 `handle_probe_encrypted` 函数处理加密请求
- 支持加密和非加密两种 POST 请求模式
- 支持 `require-enc` 配置强制加密（yes/no/follow）
- 加密请求的响应也会被加密

### 6. `crates/dping-cli/src/client.rs`
- 添加加密发送函数 `probe_single_encrypted`
- 更新 `probe_sequential` 和 `probe_parallel` 支持加密
- 自动判断使用 GET 或 POST 请求

### 7. `crates/dping-cli/src/main.rs`
- 添加 `--enc` 命令行参数
- 支持从配置文件读取加密密钥
- 优先使用命令行参数，其次使用配置文件

### 8. 新增文件
- `apitest/api-encrypted.hurl`：加密通信测试用例
- `docs/ENCRYPTION.md`：加密通信使用文档
- `examples/server-encrypted.yaml`：服务器配置示例
- `examples/client-encrypted.yaml`：客户端配置示例

## 工作原理

### 加密流程

1. 客户端将探测参数序列化为 JSON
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

### 服务器处理

1. 检查 `X-Enc` 头判断是否加密
2. 如果加密，从配置读取密钥
3. 解码 Base64 数据
4. 提取 nonce 和密文
5. 使用 ChaCha20-Poly1305 解密
6. 解析 JSON 参数
7. 执行探测任务
8. 返回结果（加密请求的响应也会被加密）

## 配置示例

### 服务器配置

```yaml
dping-server:
  probe:
    encrypt:
      algorithm: chacha20
      key: "your-secret-key"
      require-enc: follow  # yes | no | follow (default)
```

### 客户端配置

```yaml
dping-cli:
  probe:
    encrypt:
      key: "your-secret-key"
```

### 命令行使用

```bash
# 使用加密
dping-cli probe --endpoint server:6666 --type ping --target example.com --enc "key"

# 不使用加密
dping-cli probe --endpoint server:6666 --type ping --target example.com
```

## 安全特性

### 优点

1. **机密性**：ChaCha20 流密码加密探测参数
2. **完整性**：Poly1305 认证标签验证数据完整性
3. **新鲜性**：每次加密使用随机 nonce
4. **简单性**：预共享密钥，无需证书管理
5. **性能**：ChaCha20 在软件实现中性能优秀

### 限制

1. HTTP 头（User-Agent 等）无法加密
2. URL 路径（`/probe`）明文可见
3. 如需完全隐藏通信内容，应使用 HTTPS

## 测试

### 单元测试

```bash
cargo test
```

所有 7 个测试通过：
- `crypto::tests::test_encrypt_decrypt`
- `crypto::tests::test_base64_roundtrip`
- `crypto::tests::test_invalid_data`
- `crypto::tests::test_key_derivation`

### Hurl 测试

```bash
cd apitest
hurl api-encrypted.hurl
```

测试用例覆盖：
- 明文 GET 请求（基线）
- 明文 POST 请求
- 无效加密算法
- 缺少 data 字段
- 无效 Base64 数据
- 无效加密数据

## 向后兼容性

- 完全兼容现有 GET 请求
- 同一 `/api` 端点同时支持 GET 和 POST
- POST 请求支持加密和非加密两种模式
- 现有客户端无需修改即可继续使用

## 依赖版本

- `chacha20poly1305`: 0.10.1
- `base64`: 0.22.x