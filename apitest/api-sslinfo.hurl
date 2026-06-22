# SSL Info Probe API Tests
# GET /?type=sslinfo&target=...

# Test 1: SSL info for google.com
GET http://localhost:6666/?type=sslinfo&target=google.com&timeout=10000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.message" == "ok"
jsonpath "$.data.type" == "sslinfo"
jsonpath "$.data.content.resolve_ip" isString
jsonpath "$.data.content.issuer" isString
jsonpath "$.data.content.domains" isString
jsonpath "$.data.content.valid_from" isString
jsonpath "$.data.content.valid_to" isString
jsonpath "$.data.content.valid_days" isInteger

# Test 2: SSL info for github.com
GET http://localhost:6666/?type=sslinfo&target=github.com&timeout=10000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "sslinfo"
jsonpath "$.data.content.issuer" isString
jsonpath "$.data.content.valid_days" >= 0

# Test 3: SSL info with inet=ipv4
GET http://localhost:6666/?type=sslinfo&target=baidu.com&inet=ipv4&timeout=10000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "sslinfo"

# Test 4: SSL info for expired/invalid cert (should return error)
# GET http://localhost:6666/?type=sslinfo&target=expired.badssl.com&timeout=10000
# HTTP 200
# [Asserts]
# jsonpath "$.status" == 500
