# dping API Test Report

Generated: 2026-06-25 22:47:17

## Test Summary

| Test File | Status | Details |
|-----------|--------|---------|
| api-dns.hurl | ✅ PASSED | 11 assertions |
| api-health.hurl | ✅ PASSED | 1 assertions |
| api-httpcheck.hurl | ✅ PASSED | 10 assertions |
| api-httping.hurl | ✅ PASSED | 13 assertions |
| api-mtr.hurl | ❌ FAILED | 3 assertions |
| api-ping.hurl | ✅ PASSED | 7 assertions |
| api-sslinfo.hurl | ✅ PASSED | 6 assertions |
| api-tcping.hurl | ✅ PASSED | 8 assertions |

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
Success api-dns.hurl (11 request(s) in 173 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 11 (62.9/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          175 ms (0h:0m:0s:175ms)

```

### api-health.hurl.stderr
```
Success api-health.hurl (1 request(s) in 0 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 1 (1000.0/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          1 ms (0h:0m:0s:1ms)

```

### api-httpcheck.hurl.stderr
```
Success api-httpcheck.hurl (10 request(s) in 1713 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 10 (5.8/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          1714 ms (0h:0m:1s:714ms)

```

### api-httping.hurl.stderr
```
Success api-httping.hurl (13 request(s) in 15816 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 13 (0.8/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          15819 ms (0h:0m:15s:819ms)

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

Failure api-mtr.hurl (1 request(s) in 30 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 1 (31.2/s)
Succeeded files:   0 (0.0%)
Failed files:      1 (100.0%)
Duration:          32 ms (0h:0m:0s:32ms)

```

### api-ping.hurl.stderr
```
Success api-ping.hurl (7 request(s) in 14534 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 7 (0.5/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          14536 ms (0h:0m:14s:536ms)

```

### api-sslinfo.hurl.stderr
```
Success api-sslinfo.hurl (6 request(s) in 2388 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 6 (2.5/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          2389 ms (0h:0m:2s:389ms)

```

### api-tcping.hurl.stderr
```
Success api-tcping.hurl (8 request(s) in 23085 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 8 (0.3/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          23086 ms (0h:0m:23s:86ms)

```


---

**Test Environment:**
- OS: Darwin arm64
- Server: dping-server v2026.6.22
- Hurl: hurl 8.0.1 (x86_64-apple-darwin26.0) libcurl/8.7.1 (SecureTransport) LibreSSL/3.3.6 zlib/1.2.12 nghttp2/1.69.0
- Date: 2026-06-25 22:48:15
