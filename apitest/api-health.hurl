# Health Check API Test
# GET /health

GET http://localhost:6666/health
HTTP 200

[Asserts]
jsonpath "$.status" == "ok"
jsonpath "$.server" isString
jsonpath "$.version" isString
