# HTTP Ping Probe API Tests
# GET /?type=httping&host=...&ssl=...

# Test 1: HTTP ping to localhost:6666 (self)
GET http://localhost:6666/?type=httping&host=127.0.0.1&port=6666&count=3&timeout=2000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"
jsonpath "$.data.content.avg" isFloat
jsonpath "$.data.content.min" isFloat
jsonpath "$.data.content.max" isFloat
jsonpath "$.data.content.loss" isFloat

# Test 2: HTTPS ping to google.com
GET http://localhost:6666/?type=httping&host=google.com&ssl=yes&count=3&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"
jsonpath "$.data.content.avg" >= 0

# Test 3: HTTP ping with URL parameter (highest priority)
GET http://localhost:6666/?type=httping&url=https://www.baidu.com&count=3&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"

# Test 4: HTTP ping with custom http_domain
GET http://localhost:6666/?type=httping&host=142.250.80.46&port=443&ssl=yes&http_domain=google.com&count=2&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"

# Test 5: HTTP ping with custom http_path
GET http://localhost:6666/?type=httping&host=httpbin.org&http_path=/get&count=2&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httping"
