# Media Unlock Detection API Tests
# GET /unlock?type=unlock&platforms=...&coroutine=...&timeout=...

# Test 1: Basic unlock check with default platforms
GET http://localhost:6666/unlock
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.message" == "ok"
jsonpath "$.server.hostname" isString
jsonpath "$.server.wan_ipv4" isString
jsonpath "$.server.lan_ipv4" isString
jsonpath "$.client.request" contains "type=unlock"
jsonpath "$.client.version" isString
jsonpath "$.version" == 2
jsonpath "$.timestamp" isInteger
jsonpath "$.data.type" == "unlock"
jsonpath "$.data.content.items" isArray
jsonpath "$.data.content.duration_ms" isInteger
jsonpath "$.data.content.total" isInteger
jsonpath "$.data.content.ok_count" isInteger
jsonpath "$.data.content.no_count" isInteger
jsonpath "$.data.content.error_count" isInteger

# Test 2: Unlock check with specific platforms (Netflix, TikTok)
GET http://localhost:6666/unlock?platforms=Netflix,TikTok&coroutine=5&timeout=10
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.message" == "ok"
jsonpath "$.data.type" == "unlock"
jsonpath "$.data.content.items" isArray
jsonpath "$.data.content.total" == 2
jsonpath "$.data.content.items[0].name" == "Netflix"
jsonpath "$.data.content.items[0].status" isString
jsonpath "$.data.content.items[0].region" isString
jsonpath "$.data.content.items[1].name" == "TikTok"
jsonpath "$.data.content.items[1].status" isString
jsonpath "$.data.content.items[1].region" isString

# Test 3: Unlock check with AI platforms
GET http://localhost:6666/unlock?platforms=ChatGPT,Claude,Copilot,Gemini&coroutine=4&timeout=15
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "unlock"
jsonpath "$.data.content.items" isArray
jsonpath "$.data.content.total" == 4
jsonpath "$.data.content.items[0].name" == "ChatGPT"
jsonpath "$.data.content.items[1].name" == "Claude"
jsonpath "$.data.content.items[2].name" == "Copilot"
jsonpath "$.data.content.items[3].name" == "Gemini"

# Test 4: Unlock check with timeout (should still return results)
GET http://localhost:6666/unlock?platforms=Netflix&timeout=1
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "unlock"
jsonpath "$.data.content.items" isArray
jsonpath "$.data.content.items[0].name" == "Netflix"
jsonpath "$.data.content.items[0].status" isString

# Test 5: Unlock check with invalid platform (should return error or empty)
GET http://localhost:6666/unlock?platforms=InvalidPlatform123
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "unlock"
jsonpath "$.data.content.items" isArray
jsonpath "$.data.content.total" == 1

# Test 6: Unlock check with POST method
POST http://localhost:6666/unlock
Content-Type: application/json

{
  "platforms": "Netflix,YouTube,TikTok",
  "coroutine": "3",
  "timeout": "10"
}

HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "unlock"
jsonpath "$.data.content.items" isArray
jsonpath "$.data.content.total" == 3

# Test 7: Unlock check with empty platforms (should use config defaults)
GET http://localhost:6666/unlock?coroutine=5&timeout=10
HTTP 200

[Asserts]
jsonpath "$.status" == 200
jsonpath "$.data.type" == "unlock"
jsonpath "$.data.content.items" isArray
jsonpath "$.data.content.total" >= 1