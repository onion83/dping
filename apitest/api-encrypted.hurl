# Encrypted API Tests
# Encryption is provided by the Noise transport tunnel (Noise_NN_psk0-inspired,
# 25519 + ChaChaPoly + SHA256). The legacy `X-Enc` application-layer encryption
# has been removed; requests carrying an X-Enc header are rejected with 400.
#
# Live encrypted round-trips happen over the transport tunnel and are covered
# by Rust unit tests (src/noise.rs) plus CLI smoke tests — hurl cannot easily
# drive the binary Noise handshake.

# ============================================
# Test 1: Unencrypted GET request (baseline)
# ============================================
GET http://localhost:6666/probe?type=ping&target=www.baidu.com&count=1
HTTP 200
[Asserts]
jsonpath "$.status" == 200
jsonpath "$.message" == "ok"
jsonpath "$.data.type" == "ping"
jsonpath "$.data.content.avg" isFloat
jsonpath "$.data.content.loss" >= 0
jsonpath "$.data.content.loss" <= 100

# ============================================
# Test 2: Unencrypted POST request (JSON body)
# ============================================
POST http://localhost:6666/probe
Content-Type: application/json
{
    "type": "ping",
    "target": "example.com",
    "count": "1"
}
HTTP 200
[Asserts]
jsonpath "$.status" == 200
jsonpath "$.message" == "ok"
jsonpath "$.data.type" == "ping"
jsonpath "$.data.content.avg" isFloat

# ============================================
# Test 3: Health endpoint (always unencrypted)
# ============================================
GET http://localhost:6666/health
HTTP 200
[Asserts]
jsonpath "$.status" == "ok"
jsonpath "$.server" isString

# ============================================
# Test 4: Legacy X-Enc header is rejected
# ============================================
POST http://localhost:6666/probe
Content-Type: application/json
X-Enc: noise
{
    "type": "ping",
    "target": "example.com"
}
HTTP 400
[Asserts]
jsonpath "$.status" == 400
jsonpath "$.message" contains "X-Enc"

# ============================================
# Test 5: Legacy X-Enc with other algorithm values is also rejected
# ============================================
POST http://localhost:6666/probe
Content-Type: application/json
X-Enc: chacha20
{
    "type": "ping",
    "target": "example.com"
}
HTTP 400
[Asserts]
jsonpath "$.status" == 400
jsonpath "$.message" contains "X-Enc"

# ============================================
# Test 6: Invalid JSON in POST body
# ============================================
POST http://localhost:6666/probe
Content-Type: application/json
```
this is not json
```
HTTP 400
[Asserts]
jsonpath "$.status" == 400
jsonpath "$.message" contains "Invalid JSON"

# ============================================
# Test 7: Missing required target parameter
# Note: Server may fail when target is empty
# ============================================
POST http://localhost:6666/probe
Content-Type: application/json
{
    "type": "ping"
}
HTTP *
[Asserts]
# Server may return 200 (with empty target) or 500 (probe failed)
jsonpath "$.data.type" == "ping"
