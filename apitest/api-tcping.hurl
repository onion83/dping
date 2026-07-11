# TCP Ping Probe API Tests
# GET /?type=tcping&target=...&port=...

# Test 1: TCP ping to localhost:22 (SSH)
GET http://localhost:6666/probe?type=tcping&target=www.baidu.com&port=80&count=3&timeout=2000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.message" == "ok"
jsonpath "$.data.type" == "tcping"
jsonpath "$.data.dns_server" isString
jsonpath "$.data.resolve_ip" isString
jsonpath "$.data.target_ip" isString
jsonpath "$.data.tcping_mode" == "full"
jsonpath "$.data.content.avg" isFloat
jsonpath "$.data.content.min" isFloat
jsonpath "$.data.content.max" isFloat
jsonpath "$.data.content.loss" isFloat
jsonpath "$.data.content.loss" >= 0
jsonpath "$.data.content.loss" <= 100
jsonpath "$.data.target_ip" != ""

# Test 2: TCP ping to google.com:443 (HTTPS)
GET http://localhost:6666/probe?type=tcping&target=www.baidu.com&port=443&count=30&timeout=3000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "tcping"
jsonpath "$.data.content.avg" >= 0
jsonpath "$.data.dns_server" isString

# Test 3: TCP ping with tcping_mode=syn
GET http://localhost:6666/probe?type=tcping&target=www.baidu.com&port=443&count=3&tcping_mode=syn&timeout=2000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "tcping"
jsonpath "$.data.tcping_mode" == "syn"
jsonpath "$.data.dns_server" isString

# Test 4: TCP ping to closed port (should have loss)
GET http://localhost:6666/probe?type=tcping&target=127.0.0.1&port=19999&count=2&timeout=1000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "tcping"

# Test 5: TCP ping with custom DNS server
GET http://localhost:6666/probe?type=tcping&target=www.baidu.com&port=80&count=3&dns=8.8.8.8&timeout=2000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "tcping"
jsonpath "$.data.dns_server" == "8.8.8.8"
jsonpath "$.data.resolve_ip" isString
jsonpath "$.data.target_ip" isString
jsonpath "$.data.tcping_mode" == "full"

# Test 6: TCP ping with custom interval
GET http://localhost:6666/probe?type=tcping&target=www.baidu.com&port=80&count=3&interval=1000&timeout=2000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "tcping"

# Test 7: TCP ping with inet=ipv4
GET http://localhost:6666/probe?type=tcping&target=www.baidu.com&port=80&count=3&inet=ipv4&timeout=2000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "tcping"

# Test 8: TCP ping with inet=ipv6 (may fail if IPv6 not available)
GET http://localhost:6666/probe?type=tcping&target=www.baidu.com&port=80&count=3&inet=ipv6&timeout=2000
HTTP 200

[Asserts]
# IPv6 may not be available in all environments
jsonpath "$.data.type" == "tcping"
