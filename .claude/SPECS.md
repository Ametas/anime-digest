# SPECS — спецификация проекта

Рабочий документ для разработки. Правила репозитория — в `CLAUDE.md`, открытые задачи — в `BACKLOG.md`,
запуск и использование — в `README.md`.

## 1. Цель и границы

Монорепозиторий семейства Telegram-ботов вокруг аниме. Текущий этап — **подготовка окружения без
бизнес-функционала**: поднимаются `api`, `worker`, `postgres`, `redis` и боты-заглушки, всё общается по
внутренней сети, сквозная проверка проходит.

Вне объёма: бизнес-логика, парсинг Shikimori, оплата, сайт. Боты «сейю», «манга», «VTuber», «японский»
добавляются позже через `make new-bot`.

## 2. Архитектура

```
Telegram ⇄ bot-* ──HTTP/JSON (X-Service-Token)──▶ api ──▶ postgres
              ▲                                   │  ▲
              └── Redis Streams (group bot-<n>) ◀─┴──┘ redis          worker ──▶ postgres
proxy (Caddy, профиль edge) ──▶ api
```

| Сервис | Технология | Сети | Примечание |
|---|---|---|---|
| `postgres` | `postgres:19-alpine` | core | volume `pgdata`, healthcheck, порт не публикуется |
| `redis` | `redis:8-alpine` | core | пароль, AOF, volume `redisdata`, порт не публикуется |
| `api` | Rust (axum, tokio, sqlx, serde, utoipa, tracing JSON) | core, edge | миграции при старте, graceful shutdown |
| `worker` | тот же crate, бинарник `worker` | core | пока пустой цикл с логом; heartbeat-файл для healthcheck |
| `bot-<name>` | Go, `go-telegram/bot` | core | свой токен, не root, read-only FS, long polling |
| `proxy` | Caddy | edge | профиль `edge`; пока только `/health` → api |
| `backup` | `postgres:19-alpine` + crond | core | `pg_dump -Fc` по крону в volume `backups` |

Сети: `core` (внутренняя связность) и `edge` (proxy ↔ api). Наружу публикуются только порты proxy;
в dev-режиме дополнительно `127.0.0.1:8080 → api`. `core` не `internal`, потому что ботам нужен выход к Telegram.

## 3. Взаимодействие

### Бот → API
* HTTP/JSON. Клиент генерируется командой `make gen` в `libs/go/apiclient` (oapi-codegen, версия закреплена
  в `deploy/codegen/go.mod` через `tool`-директиву).
* Авторизация сервис-к-сервису: заголовок `X-Service-Token`. Токены берутся из переменных
  `SERVICE_TOKEN_<NAME>` (все, что есть в окружении api; имя сервиса = `<name>` в нижнем регистре).
  Проверка — middleware `auth::service_auth`, сравнение за постоянное время. Имя вызывающего сервиса
  попадает в extensions (`Caller`) и в поле `service` лога запроса.
* Пользователь передаётся как `telegram_id` в заголовке `X-Telegram-Id` (экстрактор `TelegramUser`).
* Вход пользователя с сайта (Telegram Login / initData) — только заглушка `auth/web.rs`.

### API → боты
* Redis Streams, один stream `events` (`EVENTS_STREAM`), `MAXLEN ~ 10000`.
* Поля записи: `target` (имя бота или `*`), `type`, `payload` (JSON-строка).
* Отдельная consumer group на бота: `bot-<name>`. Бот создаёт группу сам (`XGROUP CREATE … $ MKSTREAM`),
  читает `XREADGROUP`, события не для него подтверждает без обработки. При старте один раз
  дочитывает свои pending-события.
* Тестовое событие: `POST /v1/events/test {"target":"<bot>"}` → `make test-event bot=<name>`.

### Эндпоинты API
| Метод | Путь | Доступ | Назначение |
|---|---|---|---|
| GET | `/health` | открыт | liveness + readiness (Postgres, Redis), 503 при деградации |
| GET | `/openapi.json` | открыт | спецификация |
| GET | `/v1/ping` | service token + `X-Telegram-Id` | сквозная проверка бот → API → БД; создаёт пользователя, если нет |
| POST | `/v1/events/test` | service token | тестовое событие в Redis Stream |

`/v1/ping` с записью пользователя и `/v1/events/test` — временные эндпоинты для проверки цепочки.

## 4. Данные

Миграции sqlx (`api/migrations`, вшиваются в бинарник, применяются при старте api).
Стартовая миграция `0001_create_users`: `users(id, telegram_id UNIQUE, created_at)` — только для проверки цепочки.
У ботов нет доступа к БД: `DATABASE_URL` есть только у `api` и `worker`.

## 5. Конфигурация

Секреты и конфиг — в `.env` (не коммитится), в репозитории `.env.example`. `make env` создаёт `.env`, подставляя
случайные секреты вместо `CHANGE_ME`. `DATABASE_URL` и `REDIS_URL` в `.env.example` собираются из паролей
через интерполяцию compose.

Переменные: `POSTGRES_USER/PASSWORD/DB`, `DATABASE_URL`, `REDIS_PASSWORD`, `REDIS_URL`, `SHIKIMORI_BASE_URL`,
`RUST_LOG`, `SITE_ADDRESS`, `BACKUP_CRON`, `BACKUP_KEEP_DAYS`, `BOT_<NAME>_TOKEN`, `SERVICE_TOKEN_<NAME>`.
Внутри контейнера бота имена обобщены: `BOT_NAME`, `BOT_TOKEN`, `SERVICE_TOKEN`, `API_URL`, `REDIS_URL`,
`EVENTS_STREAM`, `HEALTH_ADDR`, `LOG_LEVEL`, `TELEGRAM_API_URL` (необязательный, для тестов).

## 6. Шаблон бота и генератор

* `bots/_template` — отдельный Go-модуль; `libs/go` — общий модуль; связь через `go.work` (и `replace` в `go.mod` бота
  для сборки/`tidy` вне workspace).
* `libs/go`: `config` (env), `logger` (slog JSON), `health` (HTTP `/healthz` + `-healthcheck`),
  `redisconsumer` (Streams), `apiclient` (кодоген + обвязка с токеном).
* Бот: конфиг из env, JSON-логи, graceful shutdown, healthcheck. Создание клиента Telegram с `WithSkipGetMe`, поэтому
  контейнер здоров и с токеном-заглушкой. `/start` → `GET /v1/ping` → ответ «pong».
* Один `bots/Dockerfile` для всех ботов (`--build-arg BOT=<name>`, контекст — корень репозитория): multi-stage,
  итоговый образ alpine, пользователь `uid 10001`, CA-сертификаты копируются из build-стадии.
* `make new-bot name=xxx` (`deploy/scripts/new-bot.sh`): копирует шаблон, правит `go.mod`/`go.work`, добавляет сервис
  в `docker-compose.yml` и `docker-compose.dev.yml`, токен сервиса — в окружение api, переменные — в `.env.example`
  (и в `.env`, если он есть). Блоки между маркерами `>>> … <<<` в compose принадлежат скрипту.

## 7. Принятые решения

| Решение | Почему |
|---|---|
| Postgres 19 (`postgres:19-alpine`) | «актуальная стабильная версия»; том смонтирован в `/var/lib/postgresql`, как рекомендует образ |
| Telegram-библиотека `go-telegram/bot` v1.31 | современный API, чистый long polling, `WithServerURL` позволяет тестировать с фейковым Telegram |
| oapi-codegen v2.9.0 как `tool` в отдельном модуле `deploy/codegen` | закреплённая версия с checksum, не засоряет модули ботов; понимает OpenAPI 3.1 от utoipa |
| Go 1.26 везде | требование oapi-codegen v2.9; один toolchain на репозиторий |
| Имена схем не совпадают с `<Operation>Response` | иначе oapi-codegen генерирует конфликтующие типы (`HealthStatus`, `Pong`, `TestEventAccepted`) |
| Образы без `apk`/`apt` в финальной стадии | меньше поверхность и зависимость от сети при сборке |
| healthcheck без curl | `api healthcheck`, `worker healthcheck` (heartbeat-файл), `bot -healthcheck` |
| Группа создаётся с `$` | новый бот не получает историю чужих событий |
| Токены сервисов читаются из env api при старте | новый бот → перезапуск api (`docker compose up -d api bot-x`) |
| Redis URL с паролем у ботов | нужен консьюмеру Streams; к БД доступа у ботов нет |

## 8. Критерии приёмки и статус

| № | Критерий | Статус |
|---|---|---|
| 1 | `make up` поднимает всё, healthcheck зелёные | см. BACKLOG / итог проверки |
| 2 | `/health`, `openapi.json`, `make gen` без ручных правок | |
| 3 | Бот на `/start` отвечает «pong», вызов API виден в логах | покрыт unit-тестом с фейковым Telegram; с реальным токеном проверяется вручную |
| 4 | Событие в Redis Stream доходит до нужного бота | `make e2e` |
| 5 | Postgres и Redis недоступны снаружи | `make e2e` |
| 6 | `make new-bot name=test` создаёт рабочего бота | |
| 7 | README: запуск, добавление бота, схема | готово |

Фактический статус проверки фиксируется в разделе «Журнал проверки» ниже.

## 9. Журнал проверки

_(заполняется по итогам прогона)_
