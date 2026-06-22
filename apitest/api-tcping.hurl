# TCP Ping Probe API Tests
# GET /?type=tcping&host=...&port=...

# Test 1: TCP ping to localhost:22 (SSH)
GET http://localhost:6666/?type=tcping&host=127.0.0.1&port=22&count=3&timeout=2000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.message" == "ok"
jsonpath "$.data.type" == "tcping"
jsonpath "$.data.content.avg" isFloat
jsonpath "$.data.content.min" isFloat
jsonpath "$.data.content.max" isFloat
jsonpath "$.data.content.loss" isFloat

# Test 2: TCP ping to google.com:443 (HTTPS)
GET http://localhost:6666/?type=tcping&host=google.com&port=443&count=3&timeout=3000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "tcping"
jsonpath "$.data.content.avg" >= 0

# Test 3: TCP ping with tcp_syn mode
GET http://localhost:6666/?type=tcping&host=127.0.0.1&port=6666&count=3&tcp_syn=yes&timeout=2000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "tcping"

# Test 4: TCP ping to closed port (should have loss)
GET http://localhost:6666/?type=tcping&host=127.0.0.1&port=19999&count=2&timeout=1000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "tcping"
