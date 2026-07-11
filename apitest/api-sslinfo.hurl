# SSL Info Probe API Tests
# GET /?type=sslinfo&target=...

# Test 1: SSL info for google.com
GET http://localhost:6666/probe?type=sslinfo&target=google.com&timeout=10000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.message" == "ok"
jsonpath "$.data.type" == "sslinfo"
jsonpath "$.data.dns_server" isString
jsonpath "$.data.resolve_ip" isString
jsonpath "$.data.target_ip" isString
jsonpath "$.data.content.issuer" isString
jsonpath "$.data.content.domains" isString
jsonpath "$.data.content.valid_from" isString
jsonpath "$.data.content.valid_to" isString
jsonpath "$.data.content.valid_days" isInteger

# Test 2: SSL info for github.com
GET http://localhost:6666/probe?type=sslinfo&target=github.com&timeout=10000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "sslinfo"
jsonpath "$.data.content.issuer" isString
jsonpath "$.data.content.valid_days" >= 0
jsonpath "$.data.dns_server" isString

# Test 3: SSL info with inet=ipv4
GET http://localhost:6666/probe?type=sslinfo&target=www.cloudflare.com&inet=ipv4&timeout=10000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "sslinfo"

# Test 4: SSL info for expired/invalid cert (should return error)
# GET http://localhost:6666/probe?type=sslinfo&target=expired.badssl.com&timeout=10000
# HTTP 200
# [Asserts]
# jsonpath "$.status" == 500

# Test 5: SSL info with custom DNS server
GET http://localhost:6666/probe?type=sslinfo&target=google.com&dns=8.8.8.8&timeout=10000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "sslinfo"
jsonpath "$.data.dns_server" == "8.8.8.8"
jsonpath "$.data.target_ip" isString

# Test 6: SSL info with custom port (default is 443)
GET http://localhost:6666/probe?type=sslinfo&target=google.com&port=443&timeout=10000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "sslinfo"
jsonpath "$.data.content.issuer" isString

# Test 7: SSL info with inet=ipv6 (may fail if IPv6 not available)
# IPv6 connectivity is environment-dependent, so tolerate either outcome:
# success (HTTP 200) or failure (HTTP 500). We only assert the response shape.
GET http://localhost:6666/probe?type=sslinfo&target=google.com&inet=ipv6&timeout=10000
HTTP *

[Asserts]
# IPv6 may not be available in all environments
jsonpath "$.data.type" == "sslinfo"
