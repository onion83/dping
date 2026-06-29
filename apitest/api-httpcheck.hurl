# HTTP Check Probe API Tests
# GET /?type=httpcheck&target=...

# Test 1: HTTP check to httpbin.org
GET http://localhost:6666/probe?type=httpcheck&target=https://www.baidu.com&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.message" == "ok"
jsonpath "$.data.type" == "httpcheck"
jsonpath "$.data.dns_server" isString
jsonpath "$.data.resolve_ip" isString
jsonpath "$.data.target_ip" isString
jsonpath "$.data.content.status" isInteger
jsonpath "$.data.content.headers" isString
jsonpath "$.data.content.body" isString

# Test 2: HTTP check to google.com
GET http://localhost:6666/probe?type=httpcheck&target=https://www.google.com&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httpcheck"
jsonpath "$.data.content.status" >= 200
jsonpath "$.data.content.status" < 400
jsonpath "$.data.dns_server" isString

# Test 3: HTTP check with inet=ipv4
GET http://localhost:6666/probe?type=httpcheck&target=https://www.baidu.com&inet=ipv6&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httpcheck"

# Test 4: HTTP check to local server
GET http://localhost:6666/probe?type=httpcheck&target=http://localhost:6666/health&timeout=2000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httpcheck"
jsonpath "$.data.content.status" == 200

# Test 5: HTTP check with custom DNS server
GET http://localhost:6666/probe?type=httpcheck&target=https://www.baidu.com&dns=8.8.8.8&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httpcheck"
jsonpath "$.data.dns_server" == "8.8.8.8"
jsonpath "$.data.resolve_ip" isString
jsonpath "$.data.target_ip" isString

# Test 6: HTTP check with custom ua (safari)
GET http://localhost:6666/probe?type=httpcheck&target=https://www.baidu.com&ua=safari&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httpcheck"

# Test 7: HTTP check with bare hostname + ssl=yes (tests ssl parameter support)
GET http://localhost:6666/probe?type=httpcheck&target=www.baidu.com&ssl=yes&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httpcheck"
jsonpath "$.data.content.status" isInteger

# Test 8: HTTP check with bare hostname + custom port (http default port 80)
GET http://localhost:6666/probe?type=httpcheck&target=localhost&port=6666&timeout=2000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httpcheck"
jsonpath "$.data.content.status" isInteger

# Test 9: HTTP check with bare hostname + ssl=yes + custom port (non-default)
GET http://localhost:6666/probe?type=httpcheck&target=www.baidu.com&ssl=yes&port=443&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httpcheck"

# Test 10: HTTP check with full URL (port/ssl in URL should override params)
GET http://localhost:6666/probe?type=httpcheck&target=https://www.baidu.com:443&ssl=no&port=80&timeout=5000
HTTP 200

[Asserts]
# When target is full URL, ssl/port params should be ignored
jsonpath "$.status" == 200
jsonpath "$.data.type" == "httpcheck"
