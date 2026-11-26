# Anime Hub

Монорепозиторий Telegram-ботов вокруг аниме: Rust API + воркер, Go-боты, Postgres, Redis.
Окружение поднимается одной командой. Готов **хаб** — общая основа экосистемы: единые пользователи, тарифы и лимиты,
оплата Telegram Stars, приглашения, события для ботов и бот-хаб (меню, тариф, настройки). Бизнес-логики отдельных
ботов (дневник, календарь и т. д.) пока нет — боты-заглушки отвечают `pong`. Устройство хаба — [`docs/hub-design.md`](docs/hub-design.md).

```
anime-hub/
├── contracts/openapi.yaml   # генерируется из Rust — источник истины
├── api/                     # Rust: axum, sqlx; бинарники api, worker, openapi
├── bots/
│   ├── _template/           # шаблон Go-бота (с общим middleware хаба)
│   ├── hub/                 # бот-хаб: меню, тариф, Pro, друзья, настройки, платежи
│   └── announcer/ subs/ calendar/ diary/ whatanime/ moderation/
├── libs/go/                 # config, logger, health, redisconsumer, apiclient (кодоген + обёртка Hub),
│                            # botmw (общий middleware), events (конверт и дедупликация), i18n
├── db/README.md             # схема БД: описание, диаграмма, каскады, правила для новых ботов
├── docs/                    # hub-design.md (устройство хаба), hub-telegram-test-checklist.md (ручная проверка оплаты)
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
| `make test-db` | тесты схемы БД (временный Postgres в Docker или свой `DATABASE_URL`) |
| `make db-up` / `db-migrate` / `db-reset` / `db-psql` | только Postgres (dev, на `127.0.0.1`) / миграции через sqlx-cli / пересоздать БД / psql |
| `make backup-now` | дамп Postgres прямо сейчас |
| `make lint` | fmt, clippy, go vet, версия Postgres |
| `make test` | **все** тесты: Rust (в т. ч. API, платежи и worker на настоящих Postgres и Redis) и Go. Нужен Docker либо `DATABASE_URL` + `TEST_REDIS_URL` |
| `make test-unit` | быстрые тесты без Docker (интеграционный тест `redisconsumer` пропускается без `TEST_REDIS_URL`) |

## Схема взаимодействия

```mermaid
flowchart LR
  TG[(Telegram)] <-- long polling --> B[bot-*]
  B -- "HTTP/JSON<br/>X-Service-Token, X-On-Behalf-Of" --> API[api]
  API -- "XADD events (тест)" --> R[(Redis)]
  W[worker] -- "outbox → XADD events.hub / events.billing" --> R
  R -- "XREADGROUP<br/>группа bot-&lt;name&gt;" --> B
  API --- PG[(Postgres)]
  W --- PG
  Caddy[proxy :80/:443] -- edge --> API
```

* **Сети.** `core` — postgres, redis, api, worker, боты. `edge` — proxy и api. Порты наружу
  публикует только `proxy` (профиль `edge`). Postgres и Redis портов не публикуют; в dev на
  `localhost:8080` пробрасывается только api.
* **Бот → API.** HTTP/JSON. Go-клиент генерируется из `contracts/openapi.yaml`. Каждый запрос
  несёт `X-Service-Token` (у каждого бота свой, проверяется middleware; сервис определяется по
  токену) и, если речь о пользователе, `X-On-Behalf-Of` (Telegram id): первый же такой вызов создаёт
  пользователя. Права токена — scope `bot` / `payments` / `admin` (см. «Хаб»). Вход пользователя с сайта
  (Telegram Login / initData) — заглушка в `api/src/auth/web.rs`.
* **API → бот.** Redis Streams. Доменные события хаба публикует воркер из outbox в стримы
  `events.hub` и `events.billing` (см. «Каталог событий»); у каждого бота своя consumer group
  `bot-<name>`. Тестовый стрим `events` адресует событие полем `target` (имя бота или `*`). Консьюмер —
  `libs/go/redisconsumer`, разбор и дедупликация — `libs/go/events`.
* **База.** `DATABASE_URL` есть только у `api` и `worker`. Боты к БД не ходят — только через API.
  Миграции sqlx лежат в `api/migrations` и применяются при старте api. Схемы `hub`, `billing`, `catalog`, `diary`,
  каскады, единая подписка и правила для новых ботов описаны в [`db/README.md`](db/README.md).
* **Контракт.** Эндпоинты описаны аннотациями utoipa. `make gen` пишет `contracts/openapi.yaml`
  и перегенерирует `libs/go/apiclient/client.gen.go` (oapi-codegen, версия закреплена в
  `deploy/codegen/go.mod`). Руками клиент не правим; CI проверяет, что результат закоммичен.

Полный список эндпоинтов — в `contracts/openapi.yaml` (`GET /openapi.json` отдаёт его же).
Служебные: `GET /health` (процесс жив), `GET /ready` (Postgres и Redis отвечают), `GET /v1/ping`.

## Хаб

**Что это.** Единая основа для всех ботов: аккаунт пользователя (по Telegram id), профиль и настройки
(часовой пояс, язык, время дайджеста, тихие часы, уведомления), состояние пары «пользователь × бот»
(блокировка бота), реестр ботов, приглашения, тарифы с лимитами и фичами, подписка Telegram Stars,
события для остальных ботов. Бизнес-правила (лимиты, расчёт тарифа, платежи) живут в API; бот и БД их не дублируют.

### Авторизация и права

| Заголовок | Назначение |
|---|---|
| `X-Service-Token` | токен сервиса. `SERVICE_TOKEN_<NAME>` — бот (scope `bot`), у хаба дополнительно `payments`; `ADMIN_TOKEN_<NAME>` — только `admin`. Свои права токену можно задать `SERVICE_SCOPES_<NAME>=bot,payments` |
| `X-On-Behalf-Of` | Telegram id пользователя, от имени которого действует бот. Первый вызов создаёт пользователя |
| `X-Request-Id` | сквозной идентификатор; если не передан, API создаёт его сам. Возвращается в ответе и попадает в логи |

Платёжные эндпоинты (`/v1/payments/*`) доступны только токену со scope `payments` (бот-хаб); обычный бот получает 403.
Админские (`/v1/admin/*`) — только `admin`. Ошибки — `application/problem+json` с машинным `code`:
`unauthorized`, `forbidden`, `invalid_payload`, `not_found`, `conflict`, `already_subscribed`, `feature_disabled`,
`limit_exceeded` (в `extra` — `feature`, `limit`, `used`), `rate_limited` (+ `Retry-After`), `payment_invalid`, `internal`.
Лимиты запросов: `RATE_LIMIT_TOKEN_PER_MIN` на токен и `RATE_LIMIT_USER_PER_MIN` на пользователя.

### Что даёт API боту

| Эндпоинт | Зачем |
|---|---|
| `GET/PATCH /v1/me`, `PUT /v1/me/settings` | профиль, часовой пояс (IANA, проверяется по базе Postgres), язык, настройки |
| `POST /v1/me/bot-state` | событие пары «пользователь × бот»: `seen`, `start`, `blocked`, `unblocked`; сюда же уходит реферальный код |
| `GET /v1/me/entitlements`, `GET /v1/me/features/{key}` | тариф и значения фич для пользователя |
| `POST /v1/me/usage/{key}` | атомарно потратить лимит. Исчерпан — `429 limit_exceeded`, фича выключена — `403 feature_disabled` |
| `GET /v1/me/referrals` | реферальный код и счётчики приглашений |
| `GET /v1/bots`, `PUT /v1/bots/self`, `GET /v1/plans` | реестр ботов (для кнопок «Мои боты»), самообновление username бота, тарифы |

Платежи: `POST /v1/payments/invoices` (счёт с подписанным payload), `/pre-checkout`, `/successful`, `/refunds`,
`GET /v1/payments/subscription`, `PUT /v1/payments/subscription/auto-renew`. Админ: `GET /v1/admin/users/{telegram_id}`,
`POST /v1/admin/users/{telegram_id}/subscriptions` (выдать), `DELETE /v1/admin/subscriptions/{id}` (отозвать), всё с аудитом.

### Платежи Telegram Stars (кратко)

1. Хаб просит API создать счёт: API проверяет тариф, подписывает payload (`HMAC`, ≤ 128 байт, срок жизни `INVOICE_TTL_SECONDS`)
   и возвращает цену и период. Хаб вызывает `createInvoiceLink` (валюта `XTR`, `subscription_period` = 30 дней).
2. На `pre_checkout_query` хаб спрашивает API и обязан ответить Telegram за 10 секунд; не смог проверить — отклоняет платёж.
3. На `successful_payment` хаб передаёт платёж в API. Запись идемпотентна по `telegram_payment_charge_id`: повторная
   доставка апдейта ничего не дублирует. Если API недоступен, хаб ставит платёж в очередь Redis и повторяет.
4. Автопродление — платежи с `is_recurring`; отмена и возобновление — через `editUserStarSubscription` и
   `PUT /v1/payments/subscription/auto-renew`. Возврат — `refundStarPayment` и `POST /v1/payments/refunds`.

Ручная проверка полного цикла в тестовой среде Telegram — [`docs/hub-telegram-test-checklist.md`](docs/hub-telegram-test-checklist.md).

### Как подключить бота к хабу

Боты, созданные `make new-bot`, уже используют `libs/go/botmw`. Middleware на каждый апдейт создаёт пользователя,
обновляет `last_seen` и статус бота, разбирает deep-link `/start` (`ref_<код>`, `from_<бот>`, `plan_<тариф>`),
передаёт `X-On-Behalf-Of` и `X-Request-Id`, обрабатывает `my_chat_member` (бот заблокирован/разблокирован).
Сессию достают через `botmw.SessionFrom(ctx)`. Готовые помощники: `BuyProKeyboard`, `LimitExhausted`,
`FeatureUnavailable`, `ReplyAPIError`, `HubLink`. Лимит тратят так:

```go
if _, err := b.api.Consume(ctx, "diary.max_entries", 1); err != nil {
    if !b.mw.ReplyAPIError(ctx, tg, s, err) { // «лимит исчерпан» / «недоступно на тарифе» + кнопка «Купить Pro»
        // прочие ошибки обрабатываем сами
    }
    return
}
```

Тексты бота лежат в каталоге `libs/go/i18n` (сейчас `ru`; добавить язык = зарегистрировать второй каталог).
Шаблон — `bots/_template`; `make sync-bots` обновляет общую часть в заглушках (кроме ботов из `bots/.custom`, например `hub`).

### Каталог событий

Воркер переносит записи `hub.outbox` в Redis Streams **минимум один раз**: после сбоя событие может прийти повторно
с тем же `event_id`, поэтому консьюмеры обязаны дедуплицировать (`events.Deduper` в `libs/go/events`). Поля записи стрима:
`event_id`, `v` (версия конверта, сейчас 1), `topic`, `ts` (UTC, RFC 3339), `user_id` (внутренний id или пусто), `data` (JSON темы).
Подписка в боте: `redisconsumer.Consumer{Stream: "events.billing", Broadcast: true, ...}`; префикс стримов — `EVENTS_STREAM_PREFIX`.

| Стрим | Тема | Когда | `data` |
|---|---|---|---|
| `events.hub` | `user.created` | первое появление пользователя | `provider` |
| `events.hub` | `user.started_bot` | пользователь впервые появился у этого бота | `bot_code` |
| `events.hub` | `user.blocked_bot` | пользователь заблокировал бота или вышел из чата | `bot_code`, `reason` (`blocked`/`left`) |
| `events.hub` | `user.unblocked_bot` | пользователь вернулся к боту после блокировки | `bot_code` |
| `events.hub` | `referral.attributed` | новый пользователь пришёл по приглашению | `referrer_user_id` |
| `events.billing` | `subscription.activated` | подписка началась (оплата, выдача админом, награда за приглашение) | `subscription_id`, `plan`, `source` (`grant`/`referral`), `starts_at`, `ends_at` |
| `events.billing` | `subscription.renewed` | автопродление | `subscription_id`, `plan`, … |
| `events.billing` | `subscription.canceled` | отключено автопродление, подписка отозвана или возвращена | `subscription_id`, `plan`, `reason` (`user`, `telegram`, `renewal_failed`, `refunded`, `admin_revoked`), `ends_at` |
| `events.billing` | `subscription.resumed` | автопродление включено снова | `subscription_id`, `plan` |
| `events.billing` | `subscription.expired` | срок вышел (после льготного часа для автопродляемых) | `subscription_id`, `plan` |
| `events.billing` | `payment.recorded` | платёж записан | `payment_id`, `amount`, `currency`, `plan`, `subscription_id`, `renewal`, `anomaly` |
| `events.billing` | `payment.refunded` | платёж возвращён | `payment_id`, `amount`, `subscription_id`, `reason` |

Уважайте тихие часы пользователя и `notifications_enabled` из `GET /v1/me`, когда по событию пишете человеку.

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
Логику нового бота пишем в `bots/reminders/bot.go`. Заглушка уже подключена к хабу и показывает, как им пользоваться:
`/start` отвечает `pong` (после вызова `/v1/ping`), `/plan` показывает тариф и остатки лимитов, `/use <ключ>` тратит лимит
(при отказе — текст и кнопка «Купить Pro» в боте-хабе), `handleEvent` получает события API.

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
| `PAYMENT_PAYLOAD_SECRET` | **только api** | HMAC-секрет подписи счетов Stars (≥ 32 символов). Не публиковать, не менять без нужды |
| `BILLING_MODE`, `INVOICE_TTL_SECONDS` | api | `subscription` (по умолчанию) или `one_time`; срок жизни счёта |
| `REFERRAL_REWARD_ENABLED/PLAN/DAYS` | api | награда за приглашение: **выключена**, пока владелец не утвердит условия |
| `RATE_LIMIT_TOKEN_PER_MIN`, `RATE_LIMIT_USER_PER_MIN` | api | лимиты запросов |
| `EVENTS_STREAM_PREFIX`, `OUTBOX_RETENTION_DAYS` | api, worker | префикс стримов событий; хранение опубликованных записей outbox |
| `ADMIN_TOKEN_<NAME>` | api | админский токен (scope `admin`) |
| `ACCOUNT_DELETION_ENABLED` | worker | заготовка удаления аккаунтов: выключена и ничего не удаляет |
| `HUB_ADMIN_IDS`, `HUB_SUPPORT_CONTACT`, `HUB_TERMS_URL` | `bot-hub` | администраторы с `/refund`, контакт по оплате (`/paysupport`), условия оплаты (`/terms`) |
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

GitHub Actions (`.github/workflows/ci.yml`): `cargo fmt/clippy/test`, интеграционные тесты на Postgres 18 и Redis
(схема, API, платежи, worker), `gofmt/go vet/go test` по всем модулям (с настоящим Redis), проверка актуальности
`openapi.yaml` и Go-клиента (`make gen` и `git diff --exit-code`), `docker compose build/up` + `make e2e`.

## Что не входит

Бизнес-логика отдельных ботов, парсинг Shikimori, сайт, вход с сайта, фактическое удаление аккаунтов.
Остальные боты (сейю, манга, VTuber, японский) добавляются позже через `make new-bot`.
