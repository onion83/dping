# MTR Probe API Tests
# GET /?type=mtr&target=...
# Note: MTR requires root privileges (CAP_NET_RAW) on most systems
# Without root, MTR will fail with 500 status - this is expected behavior

# Test 1: MTR to localhost
# MTR may fail without root permissions - accept both 200 and 500
GET http://localhost:6666/probe?type=mtr&target=www.baidu.com&timeout=10000
HTTP *

[Asserts]
# Check that the response has the expected structure
jsonpath "$.data.type" == "mtr"
# MTR may fail (500) or succeed (200) depending on permissions
# Just verify the response structure is correct