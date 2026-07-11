# Ping Probe API Tests
# GET /?type=ping&target=...&count=3

# Test 1: Basic ping to localhost
GET http://localhost:6666/probe?type=ping&target=223.5.5.5&count=3&timeout=2000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.message" == "ok"
jsonpath "$.server.hostname" isString
jsonpath "$.server.wan_ipv4" isString
jsonpath "$.server.lan_ipv4" isString
jsonpath "$.client.request" contains "type=ping"
jsonpath "$.client.version" isString
jsonpath "$.version" == 2
jsonpath "$.timestamp" isInteger
jsonpath "$.data.type" == "ping"
jsonpath "$.data.dns_server" isString
jsonpath "$.data.resolve_ip" isString
jsonpath "$.data.target_ip" isString
jsonpath "$.data.ping_mode" == "native"
jsonpath "$.data.content.avg" isFloat
jsonpath "$.data.content.min" isFloat
jsonpath "$.data.content.max" isFloat
jsonpath "$.data.content.p50" isFloat
jsonpath "$.data.content.p95" isFloat
jsonpath "$.data.content.p99" isFloat
jsonpath "$.data.content.stddev" isFloat
jsonpath "$.data.content.jitter" isFloat
jsonpath "$.data.content.loss" isFloat
jsonpath "$.data.content.loss" >= 0
jsonpath "$.data.content.loss" <= 100
jsonpath "$.data.target_ip" != ""

# Test 2: Ping to external host (8.8.8.8)
GET http://localhost:6666/probe?type=ping&target=8.8.8.8&count=3&timeout=3000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "ping"
jsonpath "$.data.content.avg" >= 0
jsonpath "$.data.content.loss" >= 0

# Test 3: Ping with inet=ipv4
GET http://localhost:6666/probe?type=ping&target=www.qq.com&count=3&inet=ipv4&timeout=3000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "ping"
jsonpath "$.data.content.p50" > 0.0
jsonpath "$.data.dns_server" == "system"
jsonpath "$.data.ping_mode" == "native"

# Test 4: Ping with custom DNS server
GET http://localhost:6666/probe?type=ping&target=www.baidu.com&count=3&dns=8.8.8.8&timeout=3000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "ping"
jsonpath "$.data.dns_server" == "8.8.8.8"
jsonpath "$.data.resolve_ip" isString
jsonpath "$.data.target_ip" isString
jsonpath "$.data.ping_mode" == "native"

# Test 5: Ping with custom interval
GET http://localhost:6666/probe?type=ping&target=8.8.8.8&count=3&interval=1000&timeout=3000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "ping"
jsonpath "$.data.ping_mode" == "native"

# Test 6: Ping with ping_mode=os (system ping command)
GET http://localhost:6666/probe?type=ping&target=8.8.8.8&count=3&ping_mode=os&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "ping"
jsonpath "$.data.ping_mode" == "os"

# Test 7: Ping via /probe route
GET http://localhost:6666/probe?type=ping&target=2400:3200::1&count=10&timeout=1000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "ping"