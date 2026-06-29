#!/bin/bash
# dping API Test Runner
# Usage: ./run-tests.sh [--keep-server]

set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_DIR="$(dirname "$SCRIPT_DIR")"
SERVER_BIN="$PROJECT_DIR/target/debug/dping-server"
REPORT_FILE="$SCRIPT_DIR/test-report.md"
PORT=6666
SERVER_PID=""

# Add Homebrew sbin to PATH for mtr
export PATH="/opt/homebrew/sbin:$PATH"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

cleanup() {
    if [ -n "$SERVER_PID" ] && [ "$1" != "--keep-server" ]; then
        echo -e "${YELLOW}Stopping dping-server (PID: $SERVER_PID)...${NC}"
        kill "$SERVER_PID" 2>/dev/null || true
        wait "$SERVER_PID" 2>/dev/null || true
    fi
}

trap cleanup EXIT

# Check if server binary exists
if [ ! -f "$SERVER_BIN" ]; then
    echo -e "${RED}Error: Server binary not found at $SERVER_BIN${NC}"
    echo "Run 'cargo build' first"
    exit 1
fi

# Check if hurl is installed
if ! command -v hurl &> /dev/null; then
    echo -e "${RED}Error: hurl is not installed${NC}"
    echo "Install with: brew install hurl"
    exit 1
fi

# Build server if needed
echo -e "${YELLOW}Building dping-server...${NC}"
cd "$PROJECT_DIR"
cargo build -p dping-server 2>&1 | tail -5

# Start server (unset DPING_SERVER_CONF to avoid loading encrypted config)
echo -e "${YELLOW}Starting dping-server on port $PORT...${NC}"
unset DPING_SERVER_CONF
RUST_LOG=dping=info "$SERVER_BIN" --probe-port "$PORT" &
SERVER_PID=$!

# Wait for server to be ready
echo -e "${YELLOW}Waiting for server to start...${NC}"
for i in {1..30}; do
    if curl -s "http://localhost:$PORT/health" > /dev/null 2>&1; then
        echo -e "${GREEN}Server is ready!${NC}"
        break
    fi
    if [ "$i" -eq 30 ]; then
        echo -e "${RED}Server failed to start within 30 seconds${NC}"
        exit 1
    fi
    sleep 1
done

# Run tests
echo ""
echo -e "${YELLOW}Running API tests...${NC}"
echo ""

cd "$SCRIPT_DIR"

# Initialize report
cat > "$REPORT_FILE" << EOF
# dping API Test Report

Generated: $(date '+%Y-%m-%d %H:%M:%S')

## Test Summary

| Test File | Status | Details |
|-----------|--------|---------|
EOF

TOTAL_TESTS=0
PASSED_TESTS=0
FAILED_TESTS=0

# Run each test file
for test_file in api-*.hurl; do
    if [ -f "$test_file" ]; then
        echo -e "${YELLOW}Running: $test_file${NC}"
        
        # Run hurl with JSON output for parsing
        if hurl --test --json "$test_file" 2>"$test_file.stderr" > "$test_file.result.json"; then
            echo -e "${GREEN}  ✓ PASSED${NC}"
            STATUS="✅ PASSED"
            PASSED=$((PASSED + 1))
        else
            echo -e "${RED}  ✗ FAILED${NC}"
            STATUS="❌ FAILED"
            if [ -f "$test_file.stderr" ]; then
                echo -e "${RED}  Error: $(head -1 "$test_file.stderr")${NC}"
            fi
        fi
        
        # Count assertions in file
        ASSERT_COUNT=$(grep -c "^\[Asserts\]" "$test_file" 2>/dev/null || echo 0)
        TOTAL_TESTS=$((TOTAL_TESTS + ASSERT_COUNT))
        
        # Add to report
        echo "| $test_file | $STATUS | $ASSERT_COUNT assertions |" >> "$REPORT_FILE"
    fi
done

# Generate detailed report
cat >> "$REPORT_FILE" << 'EOF'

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

EOF

# Add any errors to report
for stderr_file in *.stderr; do
    if [ -f "$stderr_file" ] && [ -s "$stderr_file" ]; then
        echo "### $stderr_file" >> "$REPORT_FILE"
        echo '```' >> "$REPORT_FILE"
        cat "$stderr_file" >> "$REPORT_FILE"
        echo '```' >> "$REPORT_FILE"
        echo "" >> "$REPORT_FILE"
    fi
done

# Final summary
echo "" >> "$REPORT_FILE"
echo "---" >> "$REPORT_FILE"
echo "" >> "$REPORT_FILE"
echo "**Test Environment:**" >> "$REPORT_FILE"
echo "- OS: $(uname -s) $(uname -m)" >> "$REPORT_FILE"
echo "- Server: dping-server v2026.6.22" >> "$REPORT_FILE"
echo "- Hurl: $(hurl --version 2>&1 | head -1)" >> "$REPORT_FILE"
echo "- Date: $(date '+%Y-%m-%d %H:%M:%S')" >> "$REPORT_FILE"

echo ""
echo -e "${GREEN}========================================${NC}"
echo -e "${GREEN}Test report generated: $REPORT_FILE${NC}"
echo -e "${GREEN}========================================${NC}"

# Cleanup temp files
rm -f *.result.json *.stderr 2>/dev/null || true

# Keep server running if requested
if [ "$1" = "--keep-server" ]; then
    echo -e "${YELLOW}Server kept running (PID: $SERVER_PID)${NC}"
    echo -e "${YELLOW}Stop with: kill $SERVER_PID${NC}"
    SERVER_PID=""  # Prevent cleanup
fi
