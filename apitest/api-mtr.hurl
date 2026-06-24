# MTR Probe API Tests
# GET /?type=mtr&target=...
# Note: MTR requires root privileges (CAP_NET_RAW) on most systems
# These tests will pass if server has mtr permissions, otherwise expect 500

# Test 1: MTR to localhost
GET http://localhost:6666/?type=mtr&target=www.baidu.com&timeout=10000
HTTP 200

[Asserts]
# MTR may fail without root - check response structure
jsonpath "$.data.type" == "mtr"
jsonpath "$.data.dns_server" == "system"
jsonpath "$.data.content.report" isString

# Test 2: MTR to external host
GET http://localhost:6666/?type=mtr&target=8.8.8.8&timeout=15000
HTTP 200

[Asserts]
jsonpath "$.data.type" == "mtr"
jsonpath "$.data.dns_server" == "system"

# Test 3: MTR with inet=ipv4
GET http://localhost:6666/?type=mtr&target=google.com&inet=ipv4&timeout=15000
HTTP 200

[Asserts]
jsonpath "$.data.type" == "mtr"
jsonpath "$.data.dns_server" == "system"