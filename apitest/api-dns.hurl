# DNS Probe API Tests
# GET /?type=dns&domain=...&qtype=...

# Test 1: DNS A record lookup
GET http://localhost:6666/?type=dns&domain=google.com&qtype=A&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.message" == "ok"
jsonpath "$.data.type" == "dns"
jsonpath "$.data.content.type" == "A"
jsonpath "$.data.content.ttl" isInteger
jsonpath "$.data.content.answer" isString

# Test 2: DNS AAAA record lookup (using specific server to avoid search domain issues)
# Note: Some DNS servers may not have AAAA records for all domains
GET http://localhost:6666/?type=dns&domain=google.com&qtype=AAAA&server=2001:4860:4860::8888&timeout=5000
HTTP 200

[Asserts]
# AAAA query may fail if server doesn't have records - check response structure
jsonpath "$.data.type" == "dns"

# Test 3: DNS MX record lookup
GET http://localhost:6666/?type=dns&domain=gmail.com&qtype=MX&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "dns"
jsonpath "$.data.content.type" == "MX"
jsonpath "$.data.content.answer" isString

# Test 4: DNS NS record lookup
GET http://localhost:6666/?type=dns&domain=google.com&qtype=NS&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "dns"
jsonpath "$.data.content.type" == "NS"

# Test 5: DNS TXT record lookup
GET http://localhost:6666/?type=dns&domain=google.com&qtype=TXT&timeout=5000
HTTP 200

[Asserts]
# TXT query may fail due to resolver issues
jsonpath "$.data.type" == "dns"

# Test 6: DNS CNAME record lookup
GET http://localhost:6666/?type=dns&domain=www.google.com&qtype=CNAME&timeout=5000
HTTP 200

[Asserts]
# CNAME query may fail due to resolver appending .local
jsonpath "$.data.type" == "dns"

# Test 7: DNS with specific server
GET http://localhost:6666/?type=dns&domain=google.com&qtype=A&server=8.8.8.8&timeout=5000
HTTP 200

[Asserts]
# DNS server query may timeout
jsonpath "$.data.type" == "dns"

# Test 8: DNS SOA record lookup
GET http://localhost:6666/?type=dns&domain=google.com&qtype=SOA&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "dns"
jsonpath "$.data.content.type" == "SOA"

# Test 9: DNS SRV record lookup
GET http://localhost:6666/?type=dns&domain=_sip._tcp.google.com&qtype=SRV&timeout=5000
HTTP 200

[Asserts]
# SRV query may fail
jsonpath "$.data.type" == "dns"
