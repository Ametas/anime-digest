# Anime Hub

Монорепозиторий Telegram-ботов вокруг аниме: Rust API + воркер, Go-боты, Postgres, Redis.
Сейчас это **подготовленное окружение без бизнес-логики**: всё поднимается одной командой,
боты отвечают `pong`, события из API доходят до ботов через Redis Streams.

```
anime-hub/
├── contracts/openapi.yaml   # генерируется из Rust — источник истины
├── api/                     # Rust: axum, sqlx; бинарники api, worker, openapi
├── bots/
│   ├── _template/           # шаблон Go-бота
│   └── announcer/ subs/ calendar/ diary/ whatanime/ moderation/
├── libs/go/                 # config, logger, health, redisconsumer, apiclient (кодоген)
├── db/README.md             # схема БД: описание, диаграмма, каскады, правила для новых ботов
├── deploy/                  # Caddyfile, скрипты, бэкапы, кодоген
├── docker-compose.yml  docker-compose.dev.yml  .env.example  Makefile
└── .claude/                 # SPECS.md, BACKLOG.md (рабочие заметки разработки)
```

## Быстрый старт

Нужны Docker с Compose v2 и make.

```bash
make up
```

`make up` сам создаст `.env` из `.env.example` (случайные секреты вместо `CHANGE_ME`), соберёт образы,
поднимет всё и дождётся зелёных healthcheck. Токены ботов в `.env` — заглушки: контейнеры живы
и здоровы, но Telegram отвечает им ошибкой. Чтобы бот заработал, впишите токен от @BotFather в
`BOT_<NAME>_TOKEN` и выполните `docker compose up -d bot-<name>`.

Проверка всей цепочки (healthcheck, авторизация, события Redis, изоляция Postgres/Redis):

```bash
make e2e
```

### Команды

| Команда | Что делает |
|---|---|
| `make up` / `make up-edge` | поднять всё / то же с прокси Caddy (профиль `edge`, порты 80/443) |
| `make dev` | dev-режим с hot reload (cargo-watch, air); api на `localhost:8080` |
| `make down` / `make reset` | остановить / остановить и удалить тома |
| `make logs s=api` | логи сервиса (без `s` — всех) |
| `make gen` | `openapi.yaml` из Rust → Go-клиент в `libs/go/apiclient` |
| `make new-bot name=xxx` | новый бот из шаблона |
| `make test-event bot=xxx` | тестовое событие в Redis Stream для бота |
| `make e2e` | сквозная проверка поднятого стека |
| `make test-db` | тесты схемы БД (временный Postgres в Docker) |
| `make db-up` / `db-migrate` / `db-reset` / `db-psql` | только Postgres (dev, на `127.0.0.1`) / миграции через sqlx-cli / пересоздать БД / psql |
| `make backup-now` | дамп Postgres прямо сейчас |
| `make lint` / `make test` | fmt/clippy/go vet · тесты Rust и Go |

## Схема взаимодействия

```mermaid
flowchart LR
  TG[(Telegram)] <-- long polling --> B[bot-*]
  B -- "HTTP/JSON<br/>X-Service-Token, X-Telegram-Id" --> API[api]
  API -- "XADD events" --> R[(Redis)]
  R -- "XREADGROUP<br/>группа bot-&lt;name&gt;" --> B
  API --- PG[(Postgres)]
  W[worker] --- PG
  Caddy[proxy :80/:443] -- edge --> API
```

* **Сети.** `core` — postgres, redis, api, worker, боты. `edge` — proxy и api. Порты наружу
  публикует только `proxy` (профиль `edge`). Postgres и Redis портов не публикуют; в dev на
  `localhost:8080` пробрасывается только api.
* **Бот → API.** HTTP/JSON. Go-клиент генерируется из `contracts/openapi.yaml`. Каждый запрос
  несёт `X-Service-Token` (у каждого бота свой, проверяется middleware; сервис определяется по
  токену) и, если речь о пользователе, `X-Telegram-Id`. Вход пользователя с сайта (Telegram Login /
  initData) — заглушка в `api/src/auth/web.rs`.
* **API → бот.** Redis Streams: один stream `events`, у каждого бота своя consumer group
  `bot-<name>`. Событие адресуется полем `target` (имя бота или `*`); остальные боты подтверждают
  его, не обрабатывая. Консьюмер — `libs/go/redisconsumer`, публикация — `api/src/events.rs`.
* **База.** `DATABASE_URL` есть только у `api` и `worker`. Боты к БД не ходят — только через API.
  Миграции sqlx лежат в `api/migrations` и применяются при старте api. Схемы `hub`, `billing`, `catalog`, `diary`,
  каскады, единая подписка и правила для новых ботов описаны в [`db/README.md`](db/README.md).
* **Контракт.** Эндпоинты описаны аннотациями utoipa. `make gen` пишет `contracts/openapi.yaml`
  и перегенерирует `libs/go/apiclient/client.gen.go` (oapi-codegen, версия закреплена в
  `deploy/codegen/go.mod`). Руками клиент не правим; CI проверяет, что результат закоммичен.

Эндпоинты: `GET /health` (проверяет Postgres и Redis), `GET /openapi.json`, `GET /v1/ping`,
`POST /v1/events/test` (последние два — с `X-Service-Token`).

## Добавить бота

```bash
make new-bot name=reminders   # строчные латинские буквы и цифры
```

Скрипт копирует `bots/_template`, подключает модуль в `go.work`, добавляет сервис `bot-reminders`
в оба compose-файла, токен сервиса — в окружение api, переменные `BOT_REMINDERS_TOKEN` и
`SERVICE_TOKEN_REMINDERS` — в `.env.example` и `.env`. Дальше:

```bash
# вписать реальный BOT_REMINDERS_TOKEN в .env, затем
docker compose up -d --build api bot-reminders
```

`api` перезапускается, потому что читает токены сервисов из окружения при старте.
Логику нового бота пишем в `bots/reminders/bot.go`: `/start` уже вызывает `/v1/ping` и отвечает `pong`,
`handleEvent` получает события API.

Шаблон: конфиг из env (`config.go`), slog в JSON, graceful shutdown, healthcheck (`bot -healthcheck`),
одна Telegram-библиотека на всех — [go-telegram/bot](https://github.com/go-telegram/bot).

## Конфигурация

Всё в `.env` (в git только `.env.example`):

| Переменная | Кому | Назначение |
|---|---|---|
| `POSTGRES_USER/PASSWORD/DB` | postgres, backup | доступ к базе |
| `DATABASE_URL` | **api, worker** | строка подключения |
| `REDIS_PASSWORD`, `REDIS_URL` | redis, api, worker, боты | Redis с паролем |
| `SHIKIMORI_BASE_URL` | api | домены Shikimori меняются — адрес только здесь |
| `BOT_<NAME>_TOKEN` | `bot-<name>` | токен Telegram-бота |
| `SERVICE_TOKEN_<NAME>` | api и `bot-<name>` | токен бота для `X-Service-Token` |
| `SITE_ADDRESS` | proxy | адрес сайта для Caddy |
| `BACKUP_CRON`, `BACKUP_KEEP_DAYS` | backup | расписание и срок хранения дампов |

## Dev-режим

`make dev` накладывает `docker-compose.dev.yml`: api и worker пересобираются через cargo-watch,
боты — через air, исходники монтируются в контейнеры. Первая сборка долгая (зависимости и cargo-watch
компилируются), поэтому у healthcheck большой `start_period`.

## Бэкапы

Контейнер `backup` по крону (`BACKUP_CRON`, по умолчанию 03:00 UTC) делает `pg_dump` в формате custom
в отдельный volume `backups`; дампы старше `BACKUP_KEEP_DAYS` удаляются. Восстановление:

```bash
docker compose exec -T backup sh -c 'ls /backups'
docker compose exec -T backup sh -c 'pg_restore --clean --if-exists -d "$PGDATABASE" /backups/<файл>.dump'
```

## CI

GitHub Actions (`.github/workflows/ci.yml`): `cargo fmt/clippy/test`, `gofmt/go vet/go test` по всем
модулям, проверка актуальности `openapi.yaml` и Go-клиента, `docker compose build/up` + `make e2e`.

## Что не входит

Бизнес-логика, парсинг Shikimori, оплата, сайт. Остальные боты (сейю, манга, VTuber, японский) добавляются
позже через `make new-bot`.
