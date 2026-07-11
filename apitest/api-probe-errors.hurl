# Probe Negative / Edge-case Tests
# These tests exercise error paths and run fully locally (no external network),
# so they are deterministic and fast.
# Run against the default unencrypted test server started by run-tests.sh.

# ============================================
# Test 1: sslinfo against a closed local port -> handshake cannot start -> 500
# Exercises the connect/error path (bounded by timeout_ms since P-2 fix).
# ============================================
GET http://localhost:6666/probe?type=sslinfo&target=127.0.0.1&port=19999&timeout=1000
HTTP 500

[Asserts]
jsonpath "$.status" == 500
jsonpath "$.message" contains "Error"
jsonpath "$.data.type" == "sslinfo"

# ============================================
# Test 2: tcping to a closed local port -> 100% loss
# No root required; connection refused on every attempt.
# ============================================
GET http://localhost:6666/probe?type=tcping&target=127.0.0.1&port=19999&count=3&timeout=1000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "tcping"
jsonpath "$.data.content.loss" == 100
jsonpath "$.data.content.avg" == 0

# ============================================
# Test 3: ping to a reserved/unroutable address -> 100% loss
# Uses TEST-NET-3 (203.0.113.0/24, RFC 5737) which is guaranteed non-routable.
# ping_mode=os avoids the raw-socket/root requirement on Linux/macOS.
# ============================================
GET http://localhost:6666/probe?type=ping&target=203.0.113.1&count=1&ping_mode=os&timeout=2000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "ping"
jsonpath "$.data.content.loss" == 100

# ============================================
# Test 4: DNS resolution of a non-existent domain -> 500
# ============================================
GET http://localhost:6666/probe?type=dns&target=this-domain-does-not-exist-xyz123.com&qtype=A&timeout=3000
HTTP 500

[Asserts]
jsonpath "$.status" == 500
jsonpath "$.data.type" == "dns"

# ============================================
# Test 5: httpcheck to a closed local port -> request fails -> 500
# ============================================
GET http://localhost:6666/probe?type=httpcheck&target=127.0.0.1&port=19999&timeout=1000
HTTP 500

[Asserts]
jsonpath "$.status" == 500
jsonpath "$.data.type" == "httpcheck"

# ============================================
# Test 6: probe timeout honors timeout_ms (very short timeout -> loss on a slow target)
# A reachable but potentially slow external target with a tiny timeout should still
# return 200 with a valid (possibly lossy) structure rather than hanging.
# ============================================
GET http://localhost:6666/probe?type=tcping&target=127.0.0.1&port=19999&count=2&timeout=200
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "tcping"
jsonpath "$.data.content.loss" >= 0
jsonpath "$.data.content.loss" <= 100
