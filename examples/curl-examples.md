# Curl 命令示例

> 加密通信使用 Noise transport 隧道（整个 HTTP 交换在加密流内传输），curl
> 无法直接构造二进制握手，加密请求请使用 `dping-cli --enc`。旧的 `X-Enc`
> 应用层加密已移除，携带该头的请求会被 400 拒绝。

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

## 3. 加密请求（Noise 隧道）

加密在传输层完成，必须使用 dping-cli（或实现了 Noise 握手的客户端）：

```bash
dping-cli probe \
  --endpoint localhost:6666 \
  --type ping \
  --target www.baidu.com \
  --count 1 \
  --enc "dping-secret-key-2026"
```

服务器在同一端口自动识别明文 / 隧道连接，无需额外配置端口。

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

### 旧版 X-Enc 头被拒绝

```bash
curl -X POST http://localhost:6666/probe \
  -H "Content-Type: application/json" \
  -H "X-Enc: noise" \
  -d '{"type": "ping", "target": "example.com"}'
```

返回：`{"status":400,"message":"X-Enc application-layer encryption was removed; use the Noise transport tunnel (dping-cli --enc)"}`
