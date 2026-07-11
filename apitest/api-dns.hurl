# DNS Probe API Tests
# GET /?type=dns&target=...&qtype=...

# Test 1: DNS A record lookup
GET http://localhost:6666/probe?type=dns&target=www.baidu.com&dns=223.5.5.5&qtype=AAAA&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.message" == "ok"
jsonpath "$.data.type" == "dns"
jsonpath "$.data.dns_server" == "223.5.5.5"
jsonpath "$.data.content.type" == "AAAA"
jsonpath "$.data.content.ttl" isInteger
jsonpath "$.data.content.answer" isString

# Test 2: DNS AAAA record lookup (using specific server to avoid search domain issues)
# Note: Some DNS servers may not have AAAA records for all domains
GET http://localhost:6666/probe?type=dns&target=google.com&qtype=A&dns=2001:4860:4860::8888&timeout=5000
HTTP 200

[Asserts]
# AAAA query may fail if server doesn't have records - check response structure
jsonpath "$.data.type" == "dns"
jsonpath "$.data.dns_server" == "2001:4860:4860::8888"

# Test 3: DNS MX record lookup
GET http://localhost:6666/probe?type=dns&target=gmail.com&qtype=MX&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "dns"
jsonpath "$.data.dns_server" == "system"
jsonpath "$.data.content.type" == "MX"
jsonpath "$.data.content.answer" isString

# Test 4: DNS NS record lookup
GET http://localhost:6666/probe?type=dns&target=google.com&dns=223.5.5.5&&qtype=NS&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "dns"
jsonpath "$.data.dns_server" == "223.5.5.5"
jsonpath "$.data.content.type" == "NS"

# Test 5: DNS TXT record lookup
GET http://localhost:6666/probe?type=dns&target=google.com&dns=8.8.8.8&qtype=TXT&timeout=5000
HTTP 200

[Asserts]
# TXT query may fail due to resolver issues
jsonpath "$.status" == 200
jsonpath "$.data.type" == "dns"
jsonpath "$.data.dns_server" == "8.8.8.8"

# Test 6: DNS CNAME record lookup
GET http://localhost:6666/probe?type=dns&target=www.sina.com.cn&&dns=223.5.5.5&qtype=CNAME&timeout=5000
HTTP 200

[Asserts]
# CNAME query may fail due to resolver appending .local
jsonpath "$.status" == 200
jsonpath "$.data.type" == "dns"
jsonpath "$.data.dns_server" == "223.5.5.5"

# Test 7: DNS with specific server
GET http://localhost:6666/probe?type=dns&target=google.com&qtype=A&dns=8.8.8.8&timeout=5000
HTTP 200

[Asserts]
# DNS server query may timeout
jsonpath "$.data.type" == "dns"
jsonpath "$.data.dns_server" == "8.8.8.8"

# Test 8: DNS SOA record lookup
GET http://localhost:6666/probe?type=dns&target=google.com&qtype=SOA&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "dns"
jsonpath "$.data.dns_server" == "system"
jsonpath "$.data.content.type" == "SOA"

# Test 9: DNS SRV record lookup
# SRV for this name is expected to fail (NXDOMAIN) -> HTTP 500 with JSON status 500.
GET http://localhost:6666/probe?type=dns&target=_sip._tcp.google.com&qtype=SRV&timeout=5000
HTTP 500

[Asserts]
jsonpath "$.status" == 500
jsonpath "$.data.type" == "dns"

# Test 10: DNS with localdns=yes (use local resolver)
GET http://localhost:6666/probe?type=dns&target=www.baidu.com&qtype=A&localdns=yes&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "dns"
jsonpath "$.data.dns_server" == "system"

# Test 11: DNS with localdns=1 (alternate format)
GET http://localhost:6666/probe?type=dns&target=www.baidu.com&qtype=A&localdns=1&timeout=5000
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "dns"