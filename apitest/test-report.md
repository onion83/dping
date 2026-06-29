# dping API Test Report

Generated: 2026-06-27 10:49:28

## Test Summary

| Test File | Status | Details |
|-----------|--------|---------|
| api-dns.hurl | ❌ FAILED | 11 assertions |
| api-encrypted.hurl | ✅ PASSED | 9 assertions |
| api-health.hurl | ✅ PASSED | 1 assertions |
| api-httpcheck.hurl | ❌ FAILED | 10 assertions |
| api-httping.hurl | ❌ FAILED | 13 assertions |
| api-mtr.hurl | ❌ FAILED | 1 assertions |
| api-ping.hurl | ❌ FAILED | 7 assertions |
| api-sslinfo.hurl | ❌ FAILED | 6 assertions |
| api-tcping.hurl | ❌ FAILED | 8 assertions |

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

## Issues Found

### api-dns.hurl.stderr
```
error: Assert status code
   --> api-dns.hurl:6:6
    |
    | GET http://localhost:6666/?type=dns&target=www.baidu.com&dns=223.5.5.5&qtype=AAAA&timeout=5000
  6 | HTTP 200
    |      ^^^ actual value is <403>
    |

Failure api-dns.hurl (1 request(s) in 0 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 1 (1000.0/s)
Succeeded files:   0 (0.0%)
Failed files:      1 (100.0%)
Duration:          1 ms (0h:0m:0s:1ms)

```

### api-encrypted.hurl.stderr
```
Success api-encrypted.hurl (9 request(s) in 478 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 9 (18.8/s)
Succeeded files:   1 (100.0%)
Failed files:      0 (0.0%)
Duration:          479 ms (0h:0m:0s:479ms)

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
error: Assert status code
  --> api-httpcheck.hurl:6:6
   |
   | GET http://localhost:6666/?type=httpcheck&target=https://www.baidu.com&timeout=5000
 6 | HTTP 200
   |      ^^^ actual value is <403>
   |

Failure api-httpcheck.hurl (1 request(s) in 0 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 1 (1000.0/s)
Succeeded files:   0 (0.0%)
Failed files:      1 (100.0%)
Duration:          1 ms (0h:0m:0s:1ms)

```

### api-httping.hurl.stderr
```
error: Assert status code
   --> api-httping.hurl:6:6
    |
    | GET http://localhost:6666/?type=httping&target=www.baidu.com&port=80&count=3&timeout=2000
  6 | HTTP 200
    |      ^^^ actual value is <403>
    |

Failure api-httping.hurl (1 request(s) in 0 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 1 (1000.0/s)
Succeeded files:   0 (0.0%)
Failed files:      1 (100.0%)
Duration:          1 ms (0h:0m:0s:1ms)

```

### api-mtr.hurl.stderr
```
error: Invalid JSON
  --> api-mtr.hurl:13:1
   |
   | GET http://localhost:6666/?type=mtr&target=www.baidu.com&timeout=10000
   | ...
13 | jsonpath "$.data.type" == "mtr"
   | ^^^^^^^^^^^^^^^^^^^^^^ HTTP response is not a valid JSON
   |

Failure api-mtr.hurl (1 request(s) in 0 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 1 (1000.0/s)
Succeeded files:   0 (0.0%)
Failed files:      1 (100.0%)
Duration:          1 ms (0h:0m:0s:1ms)

```

### api-ping.hurl.stderr
```
error: Assert status code
  --> api-ping.hurl:6:6
   |
   | GET http://localhost:6666/?type=ping&target=223.5.5.5&count=3&timeout=2000
 6 | HTTP 200
   |      ^^^ actual value is <403>
   |

Failure api-ping.hurl (1 request(s) in 0 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 1 (1000.0/s)
Succeeded files:   0 (0.0%)
Failed files:      1 (100.0%)
Duration:          1 ms (0h:0m:0s:1ms)

```

### api-sslinfo.hurl.stderr
```
error: Assert status code
  --> api-sslinfo.hurl:6:6
   |
   | GET http://localhost:6666/?type=sslinfo&target=google.com&timeout=10000
 6 | HTTP 200
   |      ^^^ actual value is <403>
   |

Failure api-sslinfo.hurl (1 request(s) in 0 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 1 (1000.0/s)
Succeeded files:   0 (0.0%)
Failed files:      1 (100.0%)
Duration:          1 ms (0h:0m:0s:1ms)

```

### api-tcping.hurl.stderr
```
error: Assert status code
  --> api-tcping.hurl:6:6
   |
   | GET http://localhost:6666/?type=tcping&target=www.baidu.com&port=80&count=3&timeout=2000
 6 | HTTP 200
   |      ^^^ actual value is <403>
   |

Failure api-tcping.hurl (1 request(s) in 0 ms)
--------------------------------------------------------------------------------
Executed files:    1
Executed requests: 1 (1000.0/s)
Succeeded files:   0 (0.0%)
Failed files:      1 (100.0%)
Duration:          1 ms (0h:0m:0s:1ms)

```


---

**Test Environment:**
- OS: Darwin arm64
- Server: dping-server v2026.6.22
- Hurl: hurl 8.0.1 (x86_64-apple-darwin26.0) libcurl/8.7.1 (SecureTransport) LibreSSL/3.3.6 zlib/1.2.12 nghttp2/1.69.0
- Date: 2026-06-27 10:49:29
