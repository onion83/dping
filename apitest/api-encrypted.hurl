# Encrypted API Tests
# Tests for Noise (Noise_NN_psk0_25519_ChaChaPoly_SHA256) encrypted communication
# Only the `noise` algorithm is accepted. Any other `X-Enc` value (e.g. chacha20)
# is rejected with 400 "Unsupported encryption algorithm".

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
# Test 3: Live Noise round-trip — DISABLED by default
# ------------------------------------------------------------
# A real encrypted round-trip needs BOTH:
#   1. a server started with `encrypt.require_enc` + a configured key
#      (see examples/server.yaml), and
#   2. a request body that is a Noise_NN_psk0 handshake message 1
#      (e_pub(32) || ChaChaPoly(ct_request)) sent with header `X-Enc: noise`.
# run-tests.sh boots an UNENCRYPTED server, so this test is commented out.
# hurl cannot easily build a binary Noise handshake, so the live round-trip
# is covered by Rust unit tests (src/noise.rs) and CLI smoke tests instead.
# ============================================
# POST http://localhost:6666/probe
# Content-Type: application/json
# X-Enc: chacha20
# {
#     "data": "<base64-encrypted-data>"
# }
# HTTP 200
# [Asserts]
# jsonpath "$.status" == 200

# ============================================
# Test 4: Health endpoint (always unencrypted)
# ============================================
GET http://localhost:6666/health
HTTP 200
[Asserts]
jsonpath "$.status" == "ok"
jsonpath "$.server" isString

# ============================================
# Test 5: Invalid encryption header
# ============================================
POST http://localhost:6666/probe
Content-Type: application/json
X-Enc: invalid-algorithm
{
    "type": "ping",
    "target": "example.com"
}
HTTP 400
[Asserts]
jsonpath "$.status" == 400
jsonpath "$.message" == "Unsupported encryption algorithm"

# ============================================
# Test 6: Missing data field in encrypted request
# Note: When no encryption key is configured, server returns 500
# ============================================
POST http://localhost:6666/probe
Content-Type: application/json
X-Enc: chacha20
{
    "wrong_field": "some-value"
}
HTTP *
[Asserts]
# Server should return an error (400 or 500)
jsonpath "$.status" >= 400

# ============================================
# Test 7: Invalid base64 in encrypted request
# Note: When no encryption key is configured, server returns 500
# ============================================
POST http://localhost:6666/probe
Content-Type: application/json
X-Enc: chacha20
{
    "data": "not-valid-base64!!!"
}
HTTP *
[Asserts]
# Server should return an error (401 or 500)
jsonpath "$.status" >= 400

# ============================================
# Test 8: Invalid encrypted data (too short)
# Note: When no encryption key is configured, server returns 500
# ============================================
POST http://localhost:6666/probe
Content-Type: application/json
X-Enc: chacha20
{
    "data": "dGVzdA=="
}
HTTP *
[Asserts]
# Server should return an error (401 or 500)
jsonpath "$.status" >= 400

# ============================================
# Test 9: Invalid JSON in POST body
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
# Test 10: Missing required target parameter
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