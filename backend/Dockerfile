# syntax=docker/dockerfile:1

FROM rust:1-bookworm AS builder

RUN apt-get update && apt-get install -y --no-install-recommends cmake \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Cache dependencies separately from source
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src migrations \
    && echo "fn main() {}" > src/main.rs \
    && cargo build --release \
    && rm -rf src

# Build real application
COPY migrations ./migrations
COPY src ./src
RUN touch src/main.rs && cargo build --release

FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    wget \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 testpod \
    && useradd --system --uid 10001 --gid testpod --create-home testpod \
    && mkdir -p /var/lib/testpod/uploads /etc/testpod/certs \
    && chown -R testpod:testpod /var/lib/testpod

COPY --from=builder /app/target/release/testpod-api /usr/local/bin/testpod-api

USER 10001:10001
WORKDIR /home/testpod

EXPOSE 8080 8443

ENTRYPOINT ["/usr/local/bin/testpod-api"]
