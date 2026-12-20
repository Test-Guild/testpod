SHELL := /usr/bin/env bash
ENGINE ?= $(shell command -v podman >/dev/null 2>&1 && echo podman || echo docker)

.PHONY: certs env up up-all up-core up-web up-api up-db up-mq up-mail up-obs down rebuild logs ps clean dev-backend dev-frontend test

certs:
	chmod +x scripts/generate-certs.sh
	./scripts/generate-certs.sh ./certs

env:
	@if [ ! -f .env ]; then cp .env.example .env && echo "Created .env from .env.example"; fi

# Start core platform (Postgres + API + Web + HTTPS Gateway)
up: up-core

up-core: certs env
	$(ENGINE) compose up -d --build postgres api web proxy

# Start EVERYTHING (Core + RabbitMQ + Redis + Mailpit + Prometheus + Grafana)
up-all: certs env
	$(ENGINE) compose up -d --build

# Independent single-service targets (zero cross-service dependencies)
up-web:
	$(ENGINE) compose up -d --build web

up-api: certs env
	$(ENGINE) compose up -d --build api

up-db: env
	$(ENGINE) compose up -d postgres

up-mq: env
	$(ENGINE) compose up -d rabbitmq redis

up-mail:
	$(ENGINE) compose up -d mailpit

up-obs:
	$(ENGINE) compose up -d prometheus grafana

down:
	$(ENGINE) compose down

rebuild: certs env
	$(ENGINE) compose build --no-cache
	$(ENGINE) compose up -d

logs:
	$(ENGINE) compose logs -f

ps:
	$(ENGINE) compose ps

clean:
	$(ENGINE) compose down -v --remove-orphans

dev-backend: certs env
	cd backend && TLS_CERT_PATH=../certs/fullchain.crt TLS_KEY_PATH=../certs/server.key cargo run

dev-frontend:
	cd frontend && npm run dev

test:
	cd backend && cargo test
	cd frontend && npm run build
