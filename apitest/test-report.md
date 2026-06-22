# dping API Test Report

Generated: 2026-06-22 10:09:05

## Test Summary

| Test File | Status | Details |
|-----------|--------|---------|
| api-dns.hurl | ✅ PASSED | 9 assertions |
| api-health.hurl | ✅ PASSED | 1 assertions |
| api-httpcheck.hurl | ✅ PASSED | 4 assertions |
| api-httping.hurl | ✅ PASSED | 5 assertions |
| api-mtr.hurl | ✅ PASSED | 3 assertions |
| api-ping.hurl | ✅ PASSED | 4 assertions |
| api-sslinfo.hurl | ✅ PASSED | 3 assertions |
| api-tcping.hurl | ✅ PASSED | 4 assertions |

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
Success api-dns.hurl (9 request(s) in 19149 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 9 (0.5/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          19150 ms (0h:0m:19s:150ms)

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
Success api-httpcheck.hurl (4 request(s) in 1657 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 4 (2.4/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          1658 ms (0h:0m:1s:658ms)

```

### api-httping.hurl.stderr
```
Success api-httping.hurl (5 request(s) in 16729 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 5 (0.3/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          16730 ms (0h:0m:16s:730ms)

```

### api-mtr.hurl.stderr
```
Success api-mtr.hurl (3 request(s) in 40 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 3 (75.0/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          40 ms (0h:0m:0s:40ms)

```

### api-ping.hurl.stderr
```
Success api-ping.hurl (4 request(s) in 4112 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 4 (1.0/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          4113 ms (0h:0m:4s:113ms)

```

### api-sslinfo.hurl.stderr
```
Success api-sslinfo.hurl (3 request(s) in 1244 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 3 (2.4/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          1245 ms (0h:0m:1s:245ms)

```

### api-tcping.hurl.stderr
```
Success api-tcping.hurl (4 request(s) in 3525 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 4 (1.1/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          3526 ms (0h:0m:3s:526ms)

```


---

**Test Environment:**
- OS: Darwin arm64
- Server: dping-server v2026.6.22
- Hurl: hurl 8.0.1 (x86_64-apple-darwin26.0) libcurl/8.7.1 (SecureTransport) LibreSSL/3.3.6 zlib/1.2.12 nghttp2/1.69.0
- Date: 2026-06-22 10:09:51
