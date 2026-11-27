.DEFAULT_GOAL := help
SHELL := /bin/bash

DC      := docker compose
DC_DEV  := docker compose -f docker-compose.yml -f docker-compose.dev.yml
GO_MODS := libs/go $(patsubst %/go.mod,%,$(wildcard bots/*/go.mod))

.PHONY: help
help: ## Список команд
	@grep -E '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-12s\033[0m %s\n", $$1, $$2}'

.env:
	@deploy/scripts/init-env.sh

.PHONY: env
env: .env ## Создать .env из .env.example со случайными секретами

.PHONY: up
up: .env ## Собрать и поднять всё (ждёт зелёных healthcheck)
	$(DC) up -d --build --wait

.PHONY: up-edge
up-edge: .env ## То же + edge-прокси Caddy (порты 80/443)
	$(DC) --profile edge up -d --build --wait

.PHONY: dev
dev: .env ## Dev-режим с hot reload (api на localhost:8080)
	$(DC_DEV) up -d --build --wait

.PHONY: down
down: ## Остановить (тома сохраняются)
	$(DC) --profile edge down

.PHONY: reset
reset: ## Остановить и УДАЛИТЬ тома (база, redis, бэкапы)
	$(DC) --profile edge down -v

.PHONY: ps
ps: ## Статус сервисов
	$(DC) --profile edge ps

.PHONY: logs
logs: ## Логи (make logs s=api — один сервис)
	$(DC) logs -f --tail=100 $(s)

.PHONY: gen
gen: ## openapi.yaml из Rust → Go-клиент в libs/go/apiclient
	cd api && cargo run -q --bin openapi > ../contracts/openapi.yaml
	cd deploy/codegen && GOWORK=off go tool oapi-codegen \
		-config ../../libs/go/apiclient/oapi-codegen.yaml \
		-o ../../libs/go/apiclient/client.gen.go ../../contracts/openapi.yaml

.PHONY: new-bot
new-bot: ## Новый бот из шаблона: make new-bot name=xxx
	@deploy/scripts/new-bot.sh "$(name)"

.PHONY: sync-bots
sync-bots: ## Обновить боты-заглушки из шаблона (кроме перечисленных в bots/.custom)
	@deploy/scripts/sync-bots.sh

.PHONY: test-event
test-event: ## Тестовое событие в Redis Stream: make test-event bot=announcer
	@test -n "$(bot)" || { echo "usage: make test-event bot=<name>"; exit 1; }
	$(DC) exec -T bot-$(bot) sh -c 'wget -q -O - --header "Content-Type: application/json" --header "X-Service-Token: $$SERVICE_TOKEN" --post-data "{\"target\":\"$(bot)\"}" http://api:8080/v1/events/test'; echo
	@echo "смотрите: make logs s=bot-$(bot)"

.PHONY: e2e
e2e: ## Сквозная проверка поднятого стека
	@deploy/scripts/e2e.sh

.PHONY: backup-now
backup-now: ## Сделать дамп Postgres прямо сейчас
	$(DC) exec -T backup sh /opt/backup/backup.sh

.PHONY: providers-smoke
providers-smoke: ## Живой смоук источников каталога (ручной, не в CI; настоящие запросы): make providers-smoke [OUT=файл.md]
	@deploy/scripts/providers-smoke.sh

.PHONY: test-db
test-db: ## Тесты схемы БД (временный Postgres в Docker или свой DATABASE_URL)
	@deploy/scripts/test-db.sh

# Адрес Postgres с хоста (dev: порт проброшен на 127.0.0.1). Если DATABASE_URL_HOST нет в .env, собираем из POSTGRES_*.
DB_ENV = set -a; . ./.env; set +a; DB_URL="$${DATABASE_URL_HOST:-postgres://$$POSTGRES_USER:$$POSTGRES_PASSWORD@127.0.0.1:5432/$$POSTGRES_DB}";

.PHONY: db-up
db-up: .env ## Поднять только Postgres (dev: доступен на 127.0.0.1:5432)
	$(DC_DEV) up -d --wait postgres

.PHONY: db-migrate
db-migrate: .env ## Применить миграции: sqlx migrate run (нужны sqlx-cli и db-up)
	@command -v sqlx >/dev/null || { echo "нужен sqlx-cli: cargo install sqlx-cli --locked --no-default-features --features rustls,postgres"; exit 1; }
	@$(DB_ENV) sqlx migrate run --source api/migrations --database-url "$$DB_URL"

.PHONY: db-reset
db-reset: db-up ## Пересоздать БД с нуля и применить миграции (ВСЕ ДАННЫЕ БД УДАЛЯЮТСЯ)
	$(DC_DEV) exec -T postgres sh -c 'psql -U "$$POSTGRES_USER" -d postgres -v ON_ERROR_STOP=1 -c "drop database if exists \"$$POSTGRES_DB\" with (force)" -c "create database \"$$POSTGRES_DB\""'
	@$(MAKE) --no-print-directory db-migrate

.PHONY: db-psql
db-psql: ## psql в контейнере postgres
	$(DC) exec postgres sh -c 'psql -U "$$POSTGRES_USER" -d "$$POSTGRES_DB"'

.PHONY: fmt
fmt: ## Форматирование Rust и Go
	cd api && cargo fmt
	gofmt -w libs bots

.PHONY: lint
lint: ## fmt --check, clippy, go vet, версия Postgres
	@deploy/scripts/check-pg-version.sh
	cd api && cargo fmt --check && cargo clippy --all-targets --features db-tests -- -D warnings
	@test -z "$$(gofmt -l libs bots)" || { gofmt -l libs bots; echo "gofmt: есть неотформатированные файлы"; exit 1; }
	@for m in $(GO_MODS); do (cd $$m && echo "go vet $$m" && go vet ./...) || exit 1; done

.PHONY: test
test: ## Все тесты: Rust (в т.ч. API и worker на настоящих Postgres/Redis) и Go. Нужен Docker или DATABASE_URL + TEST_REDIS_URL
	@TEST_MODE=all deploy/scripts/test-db.sh

.PHONY: test-unit
test-unit: ## Быстрые тесты без Docker: unit-тесты Rust и Go (интеграционный тест redisconsumer пропускается без TEST_REDIS_URL)
	cd api && cargo test
	@for m in $(GO_MODS); do (cd $$m && echo "go test $$m" && go test -race ./...) || exit 1; done
