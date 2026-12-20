#!/usr/bin/env bash
set -euo pipefail

BASE_URL="${TESTPOD_URL:-https://localhost:8443}"
DIRECT_API_URL="${TESTPOD_DIRECT_API_URL:-https://localhost:9443}"
NS="smoke-$(date +%s)"

echo "==> Running TestPod API & Auth Matrix against $BASE_URL (Namespace: $NS)"

echo "[1/7] Health & Readyz"
curl -sk "$BASE_URL/healthz" && echo ""
curl -sk "$BASE_URL/readyz" && echo ""

echo "[2/7] HTTP Methods: GET, POST, PUT, PATCH, DELETE, OPTIONS, HEAD, TRACE"
for m in GET POST PUT PATCH DELETE; do
  code=$(curl -sk -o /dev/null -w "%{http_code}" -X "$m" -H "X-Test-Namespace: $NS" -H "Content-Type: application/json" -d '{"ping":1}' "$BASE_URL/api/v1/methods")
  echo "  $m -> HTTP $code"
done
curl -sk -I -X HEAD "$BASE_URL/api/v1/methods" | head -n 1
curl -sk -i -X OPTIONS "$BASE_URL/api/v1/methods" | grep -i allow || true
# Nginx blocks TRACE by design (405); direct Rust TLS API (:9443) supports safe TRACE echo
curl -sk -X TRACE "$DIRECT_API_URL/api/v1/methods" | head -n 3

echo "[3/7] Basic Auth & API Key"
curl -sk -u "tester:TestPod@123" "$BASE_URL/api/v1/auth/protected/basic" | head -c 180 && echo ""
curl -sk -H "X-API-Key: tpk_demo_testpod_key_2026" "$BASE_URL/api/v1/auth/protected/api_key" | head -c 180 && echo ""

echo "[4/7] JWT Login -> Bearer Protected"
TOKEN=$(curl -sk -X POST -H "Content-Type: application/json" -d '{"identifier":"tester","password":"TestPod@123"}' "$BASE_URL/api/v1/auth/login" | node -e "let d='';process.stdin.on('data',c=>d+=c);process.stdin.on('end',()=>console.log(JSON.parse(d).access_token))")
curl -sk -H "Authorization: Bearer $TOKEN" "$BASE_URL/api/v1/auth/protected/bearer" | head -c 180 && echo ""

echo "[5/7] OAuth2 Client Credentials Flow"
OAUTH_TOKEN=$(curl -sk -X POST -u "testpod-confidential:testpod-oauth-secret" -d "grant_type=client_credentials&scope=api read" "$BASE_URL/oauth/token" | node -e "let d='';process.stdin.on('data',c=>d+=c);process.stdin.on('end',()=>console.log(JSON.parse(d).access_token))")
curl -sk -H "Authorization: Bearer $OAUTH_TOKEN" "$BASE_URL/api/v1/auth/protected/oauth2" | head -c 180 && echo ""

echo "[6/7] XML Input/Output & Binary Upload"
curl -sk -X POST -H "Content-Type: application/xml" -H "Accept: application/xml" -d '<order><id>99</id></order>' "$BASE_URL/api/v1/payloads/echo" | head -n 4
printf "binary-data-123" | curl -sk -X POST -H "X-Test-Namespace: $NS" -H "Content-Type: application/octet-stream" -H "X-Filename: probe.bin" --data-binary @- "$BASE_URL/api/v1/payloads/binary" && echo ""

echo "[7/7] Dynamic Endpoint Generator -> Stateful CRUD + Cleanup"
curl -sk -X POST -H "X-Test-Namespace: $NS" -H "Content-Type: application/json" \
  -d '{"slug":"ci-orders","name":"CI Orders","auth_type":"api_key","stateful_crud":true}' \
  "$BASE_URL/api/v1/generator/endpoints" > /dev/null

curl -sk -X POST -H "X-API-Key: tpk_demo_testpod_key_2026" -H "Content-Type: application/json" \
  -d '{"sku":"KB-99","qty":2}' "$BASE_URL/mock/$NS/ci-orders" && echo ""

curl -sk -X DELETE "$BASE_URL/api/v1/namespaces/$NS" && echo ""
echo "Done!"
