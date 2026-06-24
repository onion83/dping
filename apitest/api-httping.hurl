# HTTP Ping Probe API Tests
# GET /?type=httping&target=...&ssl=...

# Test 1: HTTP ping to localhost:6666 (self)
GET http://localhost:6666/?type=httping&target=www.baidu.com&port=80&count=3&timeout=2000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"
jsonpath "$.data.dns_server" isString
jsonpath "$.data.resolve_ip" isString
jsonpath "$.data.target_ip" isString
jsonpath "$.data.content.avg" isFloat
jsonpath "$.data.content.min" isFloat
jsonpath "$.data.content.max" isFloat
jsonpath "$.data.content.loss" isFloat

# Test 2: HTTPS ping to google.com
GET http://localhost:6666/?type=httping&target=www.baidu.com&port=443&ssl=yes&count=3&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"
jsonpath "$.data.content.avg" >= 0
jsonpath "$.data.dns_server" isString

# Test 3: HTTP ping with full URL as target
GET http://localhost:6666/?type=httping&target=https://www.qq.com&count=3&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"

# Test 4: HTTP ping with custom http_domain
GET http://localhost:6666/?type=httping&target=157.148.69.186&port=443&ssl=yes&http_domain=www.baidu.com&count=2&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"

# Test 5: HTTP ping with custom path
GET http://localhost:6666/?type=httping&target=www.baidu.com&path=/&count=20&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"

# Test 6: HTTP ping with custom DNS server
GET http://localhost:6666/?type=httping&target=www.baidu.com&port=80&count=3&dns=8.8.8.8&timeout=3000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"
jsonpath "$.data.dns_server" == "8.8.8.8"
jsonpath "$.data.resolve_ip" isString
jsonpath "$.data.target_ip" isString
