# HTTP Check Probe API Tests
# GET /?type=httpcheck&target=...

# Test 1: HTTP check to httpbin.org
GET http://localhost:6666/?type=httpcheck&target=https://www.baidu.com&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.message" == "ok"
jsonpath "$.data.type" == "httpcheck"
jsonpath "$.data.dns_server" isString
jsonpath "$.data.resolve_ip" isString
jsonpath "$.data.target_ip" isString
jsonpath "$.data.content.status" isInteger
jsonpath "$.data.content.server_ip" isString
jsonpath "$.data.content.headers" isString
jsonpath "$.data.content.body" isString

# Test 2: HTTP check to google.com
GET http://localhost:6666/?type=httpcheck&target=https://www.google.com&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httpcheck"
jsonpath "$.data.content.status" >= 200
jsonpath "$.data.content.status" < 400
jsonpath "$.data.dns_server" isString

# Test 3: HTTP check with inet=ipv4
GET http://localhost:6666/?type=httpcheck&target=https://www.baidu.com&inet=ipv6&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httpcheck"

# Test 4: HTTP check to local server
GET http://localhost:6666/?type=httpcheck&target=http://localhost:6666/health&timeout=2000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httpcheck"
jsonpath "$.data.content.status" == 200

# Test 5: HTTP check with custom DNS server
GET http://localhost:6666/?type=httpcheck&target=https://www.baidu.com&dns=8.8.8.8&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httpcheck"
jsonpath "$.data.dns_server" == "8.8.8.8"
jsonpath "$.data.resolve_ip" isString
jsonpath "$.data.target_ip" isString
