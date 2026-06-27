# Curl 命令示例

## 1. 明文 GET 请求（最简单）

```bash
curl "http://localhost:6666/probe?type=ping&target=www.baidu.com&count=1"
```

## 2. 明文 POST 请求

```bash
curl -X POST http://localhost:6666/probe \
  -H "Content-Type: application/json" \
  -d '{"type":"ping","target":"www.baidu.com","count":"1"}'
```

## 3. 加密 POST 请求

### 方法一：使用 dping-cli（推荐）

```bash
dping-cli probe \
  --endpoint localhost:6666 \
  --type ping \
  --target www.baidu.com \
  --count 1 \
  --enc "dping-secret-key-2026"
```

### 方法二：使用 Python 辅助脚本

1. 安装依赖：
```bash
pip install cryptography
```

2. 生成加密数据：
```bash
python3 examples/encrypt-helper.py \
  --key "dping-secret-key-2026" \
  --params '{"type":"ping","target":"www.baidu.com","count":"1"}'
```

3. 使用生成的 curl 命令：
```bash
curl -X POST http://localhost:6666/probe \
  -H "Content-Type: application/json" \
  -H "X-Enc: chacha20" \
  -d '{"data": "<base64-encoded-encrypted-data>"}'
```

### 方法三：手动构造（调试用）

加密数据格式：`[12字节nonce][加密密文][16字节认证标签]`

示例（使用 Python 交互式）：
```python
import base64
import json
from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305
import os

# 密钥（与服务器配置一致）
key_str = "dping-secret-key-2026"
key_bytes = key_str.encode('utf-8')
if len(key_bytes) < 32:
    key_bytes = (key_bytes * (32 // len(key_bytes) + 1))[:32]
else:
    key_bytes = key_bytes[:32]

# 探测参数
params = {"type": "ping", "target": "www.baidu.com", "count": "1"}
plaintext = json.dumps(params).encode('utf-8')

# 加密
nonce = os.urandom(12)
chacha = ChaCha20Poly1305(key_bytes)
ciphertext = chacha.encrypt(nonce, plaintext, None)
encrypted = nonce + ciphertext

# Base64 编码
encoded = base64.b64encode(encrypted).decode('utf-8')
print(f'curl -X POST http://localhost:6666/probe \\')
print(f'  -H "Content-Type: application/json" \\')
print(f'  -H "X-Enc: chacha20" \\')
print(f'  -d \'{{"data": "{encoded}"}}\'')
```

## 4. 测试不同加密模式

### 服务器配置：`require-enc: yes`（要求加密）

```bash
# 明文请求（会被拒绝）
curl "http://localhost:6666/probe?type=ping&target=example.com"
# 返回：{"status":403,"message":"Encryption required"}

# 加密请求（正常工作）
dping-cli probe --endpoint localhost:6666 --type ping --target example.com --enc "key"
```

### 服务器配置：`require-enc: no`（拒绝加密）

```bash
# 明文请求（正常工作）
curl "http://localhost:6666/probe?type=ping&target=example.com"

# 加密请求（会被拒绝）
dping-cli probe --endpoint localhost:6666 --type ping --target example.com --enc "key"
# 返回：{"status":403,"message":"Encryption not allowed"}
```

### 服务器配置：`require-enc: follow`（默认，自动跟随）

```bash
# 明文请求（正常工作）
curl "http://localhost:6666/probe?type=ping&target=example.com"

# 加密请求（正常工作）
dping-cli probe --endpoint localhost:6666 --type ping --target example.com --enc "key"
```

## 5. 健康检查端点

```bash
curl http://localhost:6666/health
```

返回：
```json
{"status":"ok","server":"dping-server"}
```

## 6. 错误处理示例

### 缺少加密密钥
```bash
curl -X POST http://localhost:6666/probe \
  -H "Content-Type: application/json" \
  -H "X-Enc: chacha20" \
  -d '{"data": "invalid"}'
```
返回：`{"status":500,"message":"Encryption key not configured"}`

### 无效加密算法
```bash
curl -X POST http://localhost:6666/probe \
  -H "Content-Type: application/json" \
  -H "X-Enc: invalid" \
  -d '{"data": "test"}'
```
返回：`{"status":400,"message":"Unsupported encryption algorithm"}`

### 缺少 data 字段
```bash
curl -X POST http://localhost:6666/probe \
  -H "Content-Type: application/json" \
  -H "X-Enc: chacha20" \
  -d '{"wrong_field": "test"}'
```
返回：`{"status":400,"message":"Missing 'data' field"}`
