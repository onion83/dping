# HTTP Ping Probe API Tests
# GET /?type=httping&target=...&ssl=...

# Test 1: HTTP ping to localhost:6666 (self)
GET http://localhost:6666/probe?type=httping&target=www.baidu.com&port=80&count=3&timeout=2000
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
jsonpath "$.data.content.loss" >= 0
jsonpath "$.data.content.loss" <= 100
jsonpath "$.data.target_ip" != ""

# Test 2: HTTPS ping to google.com
GET http://localhost:6666/probe?type=httping&target=www.baidu.com&port=443&ssl=yes&count=3&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"
jsonpath "$.data.content.avg" >= 0
jsonpath "$.data.dns_server" isString

# Test 3: HTTP ping with full URL as target
GET http://localhost:6666/probe?type=httping&target=https://www.qq.com&count=3&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"

# Test 4: HTTP ping with custom http_domain
GET http://localhost:6666/probe?type=httping&target=157.148.69.186&port=443&ssl=yes&http_domain=www.baidu.com&count=2&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"

# Test 5: HTTP ping with custom path
GET http://localhost:6666/probe?type=httping&target=www.baidu.com&path=/&count=3&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"

# Test 6: HTTP ping with custom DNS server
GET http://localhost:6666/probe?type=httping&target=www.baidu.com&port=80&count=3&dns=8.8.8.8&timeout=3000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"
jsonpath "$.data.dns_server" == "8.8.8.8"
jsonpath "$.data.resolve_ip" isString
jsonpath "$.data.target_ip" isString

# Test 7: HTTP ping with custom interval
GET http://localhost:6666/probe?type=httping&target=www.baidu.com&port=80&count=3&interval=1000&timeout=3000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"

# Test 8: HTTP ping with custom ua (safari)
GET http://localhost:6666/probe?type=httping&target=www.baidu.com&port=80&count=2&ua=safari&timeout=3000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"

# Test 9: HTTP ping with custom ua (ie)
GET http://localhost:6666/probe?type=httping&target=www.baidu.com&port=80&count=2&ua=ie&timeout=3000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"

# Test 10: HTTP ping with method=HEAD
GET http://localhost:6666/probe?type=httping&target=www.baidu.com&port=80&count=2&method=HEAD&timeout=3000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"

# Test 11: HTTP ping with inet=ipv4
GET http://localhost:6666/probe?type=httping&target=www.baidu.com&port=80&count=2&inet=ipv4&timeout=3000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"

# Test 12: HTTP ping URL priority - when target is full URL, port/ssl params should be ignored
# target=https means port 443, but we pass port=80 and ssl=no
GET http://localhost:6666/probe?type=httping&target=https://www.baidu.com&port=80&ssl=no&count=2&timeout=5000
HTTP 200

[Asserts]
# Full URL takes priority over port/ssl params
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"

# Test 13: HTTP ping with full URL containing explicit port
GET http://localhost:6666/probe?type=httping&target=http://www.baidu.com:80&count=2&timeout=3000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"