# dping API Test Report

Generated: 2026-07-12 02:00:10

## Test Summary

| Test File | Status | Details |
|-----------|--------|---------|
| api-dns.hurl | ✅ PASSED | 11 assertions |
| api-encrypted.hurl | ✅ PASSED | 9 assertions |
| api-health.hurl | ✅ PASSED | 1 assertions |
| api-httpcheck.hurl | ✅ PASSED | 10 assertions |
| api-httping.hurl | ✅ PASSED | 13 assertions |
| api-mtr.hurl | ✅ PASSED | 1 assertions |
| api-ping.hurl | ✅ PASSED | 7 assertions |
| api-probe-errors.hurl | ✅ PASSED | 6 assertions |
| api-sslinfo.hurl | ✅ PASSED | 6 assertions |
| api-tcping.hurl | ❌ FAILED | 8 assertions |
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
Success api-dns.hurl (11 request(s) in 158 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 11 (69.2/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          159 ms (0h:0m:0s:159ms)

```

### api-encrypted.hurl.stderr
```
Success api-encrypted.hurl (9 request(s) in 171 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 9 (52.0/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          173 ms (0h:0m:0s:173ms)

```

### api-health.hurl.stderr
```
Success api-health.hurl (1 request(s) in 0 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 1 (inf/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          0 ms (0h:0m:0s:0ms)

```

### api-httpcheck.hurl.stderr
```
Success api-httpcheck.hurl (10 request(s) in 1866 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 10 (5.4/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          1867 ms (0h:0m:1s:867ms)

```

### api-httping.hurl.stderr
```
Success api-httping.hurl (13 request(s) in 17511 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 13 (0.7/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          17512 ms (0h:0m:17s:512ms)

```

### api-mtr.hurl.stderr
```
Success api-mtr.hurl (1 request(s) in 15 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 1 (66.7/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          15 ms (0h:0m:0s:15ms)

```

### api-ping.hurl.stderr
```
Success api-ping.hurl (7 request(s) in 14032 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 7 (0.5/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          14034 ms (0h:0m:14s:34ms)

```

### api-probe-errors.hurl.stderr
```
Success api-probe-errors.hurl (6 request(s) in 3868 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 6 (1.6/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          3870 ms (0h:0m:3s:870ms)

```

### api-sslinfo.hurl.stderr
```
Success api-sslinfo.hurl (6 request(s) in 2400 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 6 (2.5/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          2401 ms (0h:0m:2s:401ms)

```

### api-tcping.hurl.stderr
```
error: HTTP connection
  --> api-tcping.hurl:35:5
   |
35 | GET http://localhost:6666/probe?type=tcping&target=www.baidu.com&port=443&count=3&tcping_mode=syn&timeout=2000
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ (7) Failed to connect to localhost port 6666 after 0 ms: Couldn't connect to server
   |

Failure api-tcping.hurl (2 request(s) in 17131 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 2 (0.1/s)
Succeeded files:   0 (0.0%)
Failed files:      1 (100.0%)
Duration:          17132 ms (0h:0m:17s:132ms)

```

### api-unlock.hurl.stderr
```
error: HTTP connection
   --> api-unlock.hurl:5:5
    |
  5 | GET http://localhost:6666/unlock
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ (7) Failed to connect to localhost port 6666 after 0 ms: Couldn't connect to server
    |

Failure api-unlock.hurl (0 request(s) in 0 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 0 (0.0/s)
Succeeded files:   0 (0.0%)
Failed files:      1 (100.0%)
Duration:          1 ms (0h:0m:0s:1ms)

```


---

**Test Environment:**
- OS: Darwin arm64
- Server: dping-server v2026.6.22
- Hurl: hurl 8.0.1 (x86_64-apple-darwin26.0) libcurl/8.7.1 (SecureTransport) LibreSSL/3.3.6 zlib/1.2.12 nghttp2/1.69.0
- Date: 2026-07-12 02:01:08
