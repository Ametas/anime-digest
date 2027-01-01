.DEFAULT_GOAL := help
SHELL := /bin/bash

DC      := docker compose
# Вместе со всеми профилями: остановить и показать надо и то, что включается отдельно.
DC_ALL  := $(DC) --profile edge --profile speech --profile stubs
DC_DEV  := docker compose -f docker-compose.yml -f docker-compose.dev.yml
# Веб (web/, pnpm). Без pnpm цели gen/lint/test пропускают веб с предупреждением; CI проверяет его всегда.
WEB_IF_PNPM := if command -v pnpm >/dev/null 2>&1; then
WEB_ELSE := ; else echo "pnpm не найден: веб пропущен (CI проверит)"; fi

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

.PHONY: deploy
deploy: .env ## Пересобрать и перезапустить один сервис, не трогая остальные (make deploy s=publisher)
	@test -n "$(s)" || { echo "make deploy s=<сервис>"; exit 1; }
	$(DC) up -d --build --no-deps --wait $(s)

.PHONY: up-edge
up-edge: .env ## То же + edge-прокси Caddy (порты 80/443)
	$(DC) --profile edge up -d --build --wait

.PHONY: up-asr
up-asr: .env ## Собрать и поднять распознавание речи (после make up; включается в админке, «Настройки → Функции»)
	$(DC) --profile speech up -d --build --wait asr

.PHONY: dev
dev: .env ## Dev-режим с hot reload (api на localhost:8080)
	$(DC_DEV) up -d --build --wait

.PHONY: down
down: ## Остановить (тома сохраняются)
	$(DC_ALL) down

.PHONY: reset
reset: ## Остановить и УДАЛИТЬ тома (база, redis, бэкапы)
	$(DC_ALL) down -v

.PHONY: ps
ps: ## Статус сервисов
	$(DC_ALL) ps

.PHONY: logs
logs: ## Логи (make logs s=api — один сервис)
	$(DC) logs -f --tail=100 $(s)

.PHONY: gen
gen: ## openapi.yaml из Rust → Go-клиент в libs/go/apiclient
	cd api && cargo run -q -p anime-publisher --bin openapi > ../contracts/openapi.yaml
	cd deploy/codegen && GOWORK=off go tool oapi-codegen \
		-config ../../libs/go/apiclient/oapi-codegen.yaml \
		-o ../../libs/go/apiclient/client.gen.go ../../contracts/openapi.yaml
	@$(WEB_IF_PNPM) $(MAKE) --no-print-directory web-gen $(WEB_ELSE)

.PHONY: frames
frames: ## Рамки наград: копия геометрии из API в компонент сайта
	cp api/src/services/diary/achievements/frames/wings.json web/packages/ui/src/primitives/Medallion/wings.json

.PHONY: new-bot
new-bot: ## Новый бот из шаблона: make new-bot name=xxx [visible=yes] [title="Название"]
	@deploy/scripts/new-bot.sh "$(name)" "$(visible)" "$(title)"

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

web/node_modules: web/pnpm-lock.yaml web/package.json
	cd web && pnpm install --frozen-lockfile
	@touch web/node_modules

.PHONY: web-install
web-install: web/node_modules ## Поставить зависимости веба (pnpm, lockfile не меняется)

.PHONY: web-gen
web-gen: web/node_modules ## Типы API для веба из contracts/openapi.yaml (site.gen.ts и admin.gen.ts)
	cd web && pnpm --filter @anime-hub/api gen

.PHONY: web-lint
web-lint: web/node_modules ## ESLint, stylelint, jscpd, типы веба
	cd web && pnpm lint

.PHONY: web-test
web-test: web/node_modules ## Тесты веба (vitest, bundle-guard)
	cd web && pnpm test

.PHONY: web-build
web-build: web/node_modules ## Сборка apps/site, apps/admin и проверка bundle-guard
	cd web && pnpm build

.PHONY: env-report
env-report: ## Отчёт по .env: все переменные со скрытыми секретами, повторы, устаревшие ключи (можно переслать целиком)
	@deploy/scripts/env-report.sh

.PHONY: web-audit
web-audit: web/node_modules ## Уязвимости зависимостей веба по политике проекта (нужна сеть): бандл — moderate и выше, инструменты — high и выше
	cd web && pnpm audit:guard

.PHONY: web-dev
web-dev: web/node_modules ## Dev-сервер сайта на 127.0.0.1:5173 (/api проксируется на api:8080)
	cd web && pnpm --filter @anime-hub/site dev

.PHONY: fmt
fmt: ## Форматирование Rust и Go
	cd asr && cargo fmt
	cd api && cargo fmt
	gofmt -w libs bots

.PHONY: lint
lint: ## fmt --check, clippy, go vet, версия Postgres. Свой каталог у clippy: можно make -j2 -O lint test, они не ждут друг друга
	@deploy/scripts/check-pg-version.sh
	cd asr && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings
	cd api && cargo fmt --check && cargo clippy --target-dir target/clippy --all-targets --features db-tests -- -D warnings
	@test -z "$$(gofmt -l libs bots)" || { gofmt -l libs bots; echo "gofmt: есть неотформатированные файлы"; exit 1; }
	@for m in $(GO_MODS); do (cd $$m && echo "go vet $$m" && go vet ./...) || exit 1; done
	@$(WEB_IF_PNPM) $(MAKE) --no-print-directory web-lint $(WEB_ELSE)

.PHONY: test
test: ## Все тесты: Rust (в т.ч. API и worker на настоящих Postgres/Redis) и Go. Нужен Docker или DATABASE_URL + TEST_REDIS_URL
	cd asr && cargo test --locked
	@TEST_MODE=all deploy/scripts/test-db.sh
	@$(WEB_IF_PNPM) $(MAKE) --no-print-directory web-test $(WEB_ELSE)

.PHONY: test-unit
test-unit: ## Быстрые тесты без Docker: unit-тесты Rust и Go (интеграционный тест redisconsumer пропускается без TEST_REDIS_URL)
	cd asr && cargo test --locked
	cd api && cargo test
	@for m in $(GO_MODS); do (cd $$m && echo "go test $$m" && go test -race ./...) || exit 1; done
	@$(WEB_IF_PNPM) $(MAKE) --no-print-directory web-test $(WEB_ELSE)
