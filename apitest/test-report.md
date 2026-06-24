# dping API Test Report

Generated: 2026-06-25 04:11:12

## Test Summary

| Test File | Status | Details |
|-----------|--------|---------|
| api-dns.hurl | ✅ PASSED | 9 assertions |
| api-health.hurl | ✅ PASSED | 1 assertions |
| api-httpcheck.hurl | ❌ FAILED | 5 assertions |
| api-httping.hurl | ✅ PASSED | 6 assertions |
| api-mtr.hurl | ❌ FAILED | 3 assertions |
| api-ping.hurl | ✅ PASSED | 5 assertions |
| api-sslinfo.hurl | ✅ PASSED | 4 assertions |
| api-tcping.hurl | ✅ PASSED | 5 assertions |

## Detailed Results

### Health Check (`api-health.hurl`)
Tests the `/health` endpoint.

### Ping Probe (`api-ping.hurl`)
Tests ICMP ping functionality:
- Basic localhost ping
- External host ping (8.8.8.8)
- IPv4 inet filter
- `/api` route support

### TCP Ping Probe (`api-tcping.hurl`)
Tests TCP connection timing:
- Localhost SSH port (22)
- External HTTPS port (443)
- TCP SYN mode
- Connection refused handling

### HTTP Ping Probe (`api-httping.hurl`)
Tests HTTP response timing:
- Local HTTP server
- HTTPS connections
- URL parameter priority
- Custom http_domain
- Custom http_path

### HTTP Check Probe (`api-httpcheck.hurl`)
Tests HTTP response inspection:
- Status code extraction
- Header extraction
- Body snippet (128 bytes)
- IPv4 inet filter

### DNS Probe (`api-dns.hurl`)
Tests DNS resolution:
- A record lookup
- AAAA record lookup
- MX record lookup
- NS record lookup
- TXT record lookup
- CNAME record lookup
- SOA record lookup
- SRV record lookup
- Custom DNS server

### MTR Probe (`api-mtr.hurl`)
Tests MTR route tracing:
- Localhost trace
- External host trace
- IPv4 inet filter

### SSL Info Probe (`api-sslinfo.hurl`)
Tests SSL certificate inspection:
- Certificate issuer
- Domain SANs
- Validity period
- IPv4 inet filter

## Issues Found

### api-dns.hurl.stderr
```
Success api-dns.hurl (9 request(s) in 137 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 9 (65.2/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          138 ms (0h:0m:0s:138ms)

```

### api-health.hurl.stderr
```
Success api-health.hurl (1 request(s) in 1 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 1 (1000.0/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          1 ms (0h:0m:0s:1ms)

```

### api-httpcheck.hurl.stderr
```
error: Assert failure
  --> api-httpcheck.hurl:9:0
   |
   | GET http://localhost:6666/?type=httpcheck&target=https://www.baidu.com&timeout=5000
   | ...
 9 | jsonpath "$.status" == 200
   |   actual:   integer <500>
   |   expected: integer <200>
   |

error: Assert failure
  --> api-httpcheck.hurl:10:0
   |
   | GET http://localhost:6666/?type=httpcheck&target=https://www.baidu.com&timeout=5000
   | ...
10 | jsonpath "$.message" == "ok"
   |   actual:   string <Error: error sending request for url (https://157.148.69.186/)>
   |   expected: string <ok>
   |

error: Assert failure
  --> api-httpcheck.hurl:15:0
   |
   | GET http://localhost:6666/?type=httpcheck&target=https://www.baidu.com&timeout=5000
   | ...
15 | jsonpath "$.data.content.status" isInteger
   |   actual:   none
   |   expected: integer
   |

error: Assert failure
  --> api-httpcheck.hurl:16:0
   |
   | GET http://localhost:6666/?type=httpcheck&target=https://www.baidu.com&timeout=5000
   | ...
16 | jsonpath "$.data.content.server_ip" isString
   |   actual:   none
   |   expected: string
   |

error: Assert failure
  --> api-httpcheck.hurl:17:0
   |
   | GET http://localhost:6666/?type=httpcheck&target=https://www.baidu.com&timeout=5000
   | ...
17 | jsonpath "$.data.content.headers" isString
   |   actual:   none
   |   expected: string
   |

error: Assert failure
  --> api-httpcheck.hurl:18:0
   |
   | GET http://localhost:6666/?type=httpcheck&target=https://www.baidu.com&timeout=5000
   | ...
18 | jsonpath "$.data.content.body" isString
   |   actual:   none
   |   expected: string
   |

Failure api-httpcheck.hurl (1 request(s) in 57 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 1 (17.2/s)
Succeeded files:   0 (0.0%)
Failed files:      1 (100.0%)
Duration:          58 ms (0h:0m:0s:58ms)

```

### api-httping.hurl.stderr
```
Success api-httping.hurl (6 request(s) in 16786 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 6 (0.4/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          16786 ms (0h:0m:16s:786ms)

```

### api-mtr.hurl.stderr
```
error: Assert failure
  --> api-mtr.hurl:13:0
   |
   | GET http://localhost:6666/?type=mtr&target=www.baidu.com&timeout=10000
   | ...
13 | jsonpath "$.data.dns_server" == "system"
   |   actual:   string <>
   |   expected: string <system>
   |

error: Assert failure
  --> api-mtr.hurl:14:0
   |
   | GET http://localhost:6666/?type=mtr&target=www.baidu.com&timeout=10000
   | ...
14 | jsonpath "$.data.content.report" isString
   |   actual:   none
   |   expected: string
   |

Failure api-mtr.hurl (1 request(s) in 20 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 1 (50.0/s)
Succeeded files:   0 (0.0%)
Failed files:      1 (100.0%)
Duration:          20 ms (0h:0m:0s:20ms)

```

### api-ping.hurl.stderr
```
Success api-ping.hurl (5 request(s) in 9786 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 5 (0.5/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          9789 ms (0h:0m:9s:789ms)

```

### api-sslinfo.hurl.stderr
```
Success api-sslinfo.hurl (4 request(s) in 1718 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 4 (2.3/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          1719 ms (0h:0m:1s:719ms)

```

### api-tcping.hurl.stderr
```
Success api-tcping.hurl (5 request(s) in 18966 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 5 (0.3/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          18968 ms (0h:0m:18s:968ms)

```


---

**Test Environment:**
- OS: Darwin arm64
- Server: dping-server v2026.6.22
- Hurl: hurl 8.0.1 (x86_64-apple-darwin26.0) libcurl/8.7.1 (SecureTransport) LibreSSL/3.3.6 zlib/1.2.12 nghttp2/1.69.0
- Date: 2026-06-25 04:12:00
