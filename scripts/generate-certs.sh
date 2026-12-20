#!/usr/bin/env bash
set -euo pipefail

CERT_DIR="${1:-./certs}"
mkdir -p "$CERT_DIR"

echo "[TestPod] Generating Root CA and TLS certificates in $CERT_DIR..."

# 1. Root CA private key and certificate
if [[ ! -f "$CERT_DIR/ca.key" || ! -f "$CERT_DIR/ca.crt" ]]; then
  openssl genrsa -out "$CERT_DIR/ca.key" 4096
  openssl req -x509 -new -nodes -key "$CERT_DIR/ca.key" -sha256 -days 825 \
    -subj "/C=US/ST=TestLab/L=Local/O=TestPod Security/CN=TestPod Local Root CA" \
    -out "$CERT_DIR/ca.crt"
fi

# 2. Server certificate SAN extension config
cat > "$CERT_DIR/server.ext" <<EOF
authorityKeyIdentifier=keyid,issuer
basicConstraints=CA:FALSE
keyUsage = digitalSignature, nonRepudiation, keyEncipherment, dataEncipherment
extendedKeyUsage = serverAuth
subjectAltName = @alt_names

[alt_names]
DNS.1 = localhost
DNS.2 = api
DNS.3 = web
DNS.4 = proxy
DNS.5 = testpod.local
IP.1 = 127.0.0.1
IP.2 = ::1
EOF

openssl genrsa -out "$CERT_DIR/server.key" 2048
openssl req -new -key "$CERT_DIR/server.key" \
  -subj "/C=US/ST=TestLab/L=Local/O=TestPod/CN=localhost" \
  -out "$CERT_DIR/server.csr"

openssl x509 -req -in "$CERT_DIR/server.csr" \
  -CA "$CERT_DIR/ca.crt" -CAkey "$CERT_DIR/ca.key" -CAserial "$CERT_DIR/ca.srl" -CAcreateserial \
  -out "$CERT_DIR/server.crt" -days 365 -sha256 -extfile "$CERT_DIR/server.ext"

# Create fullchain for nginx/rustls
cat "$CERT_DIR/server.crt" "$CERT_DIR/ca.crt" > "$CERT_DIR/fullchain.crt"

# 3. Client certificate (for optional mTLS / client-cert testing)
cat > "$CERT_DIR/client.ext" <<EOF
authorityKeyIdentifier=keyid,issuer
basicConstraints=CA:FALSE
keyUsage = digitalSignature, keyEncipherment
extendedKeyUsage = clientAuth
EOF

openssl genrsa -out "$CERT_DIR/client.key" 2048
openssl req -new -key "$CERT_DIR/client.key" \
  -subj "/C=US/ST=TestLab/L=Local/O=TestPod/CN=testpod-mtls-client" \
  -out "$CERT_DIR/client.csr"
openssl x509 -req -in "$CERT_DIR/client.csr" \
  -CA "$CERT_DIR/ca.crt" -CAkey "$CERT_DIR/ca.key" -CAserial "$CERT_DIR/ca.srl" -CAcreateserial \
  -out "$CERT_DIR/client.crt" -days 365 -sha256 -extfile "$CERT_DIR/client.ext"

chmod 644 "$CERT_DIR/ca.crt" "$CERT_DIR/server.crt" "$CERT_DIR/fullchain.crt" "$CERT_DIR/client.crt"
chmod 644 "$CERT_DIR/server.key" "$CERT_DIR/client.key"
rm -f "$CERT_DIR/server.csr" "$CERT_DIR/client.csr" "$CERT_DIR/server.ext" "$CERT_DIR/client.ext" "$CERT_DIR/ca.srl"

echo "[TestPod] Done! Certificates created:"
ls -lh "$CERT_DIR"
