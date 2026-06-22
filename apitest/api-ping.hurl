# Ping Probe API Tests
# GET /?type=ping&target=...&count=3

# Test 1: Basic ping to localhost
GET http://localhost:6666/?type=ping&target=127.0.0.1&count=3&timeout=2000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.message" == "ok"
jsonpath "$.server.hostname" isString
jsonpath "$.server.wan_ipv4" isString
jsonpath "$.server.lan_ipv4" isString
jsonpath "$.client.request" contains "type=ping"
jsonpath "$.client.version" isString
jsonpath "$.version" == 1
jsonpath "$.timestamp" isInteger
jsonpath "$.data.type" == "ping"
jsonpath "$.data.content.avg" isFloat
jsonpath "$.data.content.min" isFloat
jsonpath "$.data.content.max" isFloat
jsonpath "$.data.content.p50" isFloat
jsonpath "$.data.content.p95" isFloat
jsonpath "$.data.content.p99" isFloat
jsonpath "$.data.content.stddev" isFloat
jsonpath "$.data.content.jitter" isFloat
jsonpath "$.data.content.loss" isFloat

# Test 2: Ping to external host (8.8.8.8)
GET http://localhost:6666/?type=ping&target=8.8.8.8&count=3&timeout=3000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "ping"
jsonpath "$.data.content.avg" >= 0
jsonpath "$.data.content.loss" >= 0

# Test 3: Ping with inet=ipv4
GET http://localhost:6666/?type=ping&target=google.com&count=3&inet=ipv4&timeout=3000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "ping"

# Test 4: Ping via /api route
GET http://localhost:6666/api?type=ping&target=127.0.0.1&count=2&timeout=1000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "ping"
