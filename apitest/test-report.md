# dping API Test Report

Generated: 2026-08-26 22:32:40

## Test Summary

| Test File | Status | Details |
|-----------|--------|---------|
| api-dns.hurl | ✅ PASSED | 11 assertions |
| api-encrypted.hurl | ✅ PASSED | 7 assertions |
| api-health.hurl | ✅ PASSED | 1 assertions |
| api-httpcheck.hurl | ✅ PASSED | 10 assertions |
| api-httping.hurl | ✅ PASSED | 13 assertions |
| api-mtr.hurl | ✅ PASSED | 1 assertions |
| api-ping.hurl | ✅ PASSED | 7 assertions |
| api-probe-errors.hurl | ✅ PASSED | 6 assertions |
| api-sslinfo.hurl | ✅ PASSED | 6 assertions |
| api-tcping.hurl | ✅ PASSED | 8 assertions |
| api-unlock.hurl | ❌ FAILED | 7 assertions |

## Detailed Results

### Health Check (`api-health.hurl`)
Tests the `/health` endpoint.

### Ping Probe (`api-ping.hurl`)
Tests ICMP ping functionality:
- Basic localhost ping
- External host ping (8.8.8.8)
- IPv4 inet filter
- `/probe` route support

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

### Media Unlock Probe (`api-unlock.hurl`)
Tests media unlock detection:
- Default platform detection
- Specific platform detection (Netflix, TikTok)
- AI platform detection (ChatGPT, Claude, Copilot, Gemini)
- Timeout handling
- Invalid platform handling
- POST method support

## Issues Found

### api-dns.hurl.stderr
```
Success api-dns.hurl (11 request(s) in 933 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 11 (11.8/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          935 ms (0h:0m:0s:935ms)

```

### api-encrypted.hurl.stderr
```
Success api-encrypted.hurl (7 request(s) in 249 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 7 (28.0/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          250 ms (0h:0m:0s:250ms)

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
Success api-httpcheck.hurl (10 request(s) in 2028 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 10 (4.9/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          2029 ms (0h:0m:2s:29ms)

```

### api-httping.hurl.stderr
```
Success api-httping.hurl (13 request(s) in 16162 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 13 (0.8/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          16164 ms (0h:0m:16s:164ms)

```

### api-mtr.hurl.stderr
```
Success api-mtr.hurl (1 request(s) in 33 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 1 (29.4/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          34 ms (0h:0m:0s:34ms)

```

### api-ping.hurl.stderr
```
Success api-ping.hurl (7 request(s) in 12506 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 7 (0.6/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          12507 ms (0h:0m:12s:507ms)

```

### api-probe-errors.hurl.stderr
```
Success api-probe-errors.hurl (6 request(s) in 3946 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 6 (1.5/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          3949 ms (0h:0m:3s:949ms)

```

### api-sslinfo.hurl.stderr
```
Success api-sslinfo.hurl (6 request(s) in 2556 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 6 (2.3/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          2557 ms (0h:0m:2s:557ms)

```

### api-tcping.hurl.stderr
```
Success api-tcping.hurl (8 request(s) in 23242 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 8 (0.3/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          23244 ms (0h:0m:23s:244ms)

```

### api-unlock.hurl.stderr
```
error: Assert failure
   --> api-unlock.hurl:76:0
    |
    | GET http://localhost:6666/unlock?platforms=InvalidPlatform123
    | ...
 76 | jsonpath "$.data.content.total" == 1
    |   actual:   integer <0>
    |   expected: integer <1>
    |

Failure api-unlock.hurl (5 request(s) in 51537 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 5 (0.1/s)
Succeeded files:   0 (0.0%)
Failed files:      1 (100.0%)
Duration:          51539 ms (0h:0m:51s:539ms)

```


---

**Test Environment:**
- OS: Darwin arm64
- Server: dping-server v2026.6.22
- Hurl: hurl 8.0.1 (x86_64-apple-darwin26.0) libcurl/8.7.1 (SecureTransport) LibreSSL/3.3.6 zlib/1.2.12 nghttp2/1.69.0
- Date: 2026-08-26 22:34:33
