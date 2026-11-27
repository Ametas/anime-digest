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
| `postgres` | `postgres:18-alpine` | core | volume `pgdata`, healthcheck, порт не публикуется (в dev только `127.0.0.1:5432`) |
| `redis` | `redis:8-alpine` | core | пароль, AOF, volume `redisdata`, порт не публикуется |
| `api` | Rust (axum, tokio, sqlx, serde, utoipa, tracing JSON) | core, edge | миграции при старте, graceful shutdown |
| `worker` | тот же crate, бинарник `worker` | core | пока пустой цикл с логом; heartbeat-файл для healthcheck |
| `bot-<name>` | Go, `go-telegram/bot` | core | свой токен, не root, read-only FS, long polling |
| `proxy` | Caddy | edge | профиль `edge`; пока только `/health` → api |
| `backup` | `postgres:18-alpine` + crond | core | `pg_dump -Fc` по крону в volume `backups` |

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
* Пользователь передаётся как Telegram id в заголовке `X-On-Behalf-Of`; из него собирается `AuthContext` (пользователь, бот, права). Первый такой
  вызов создаёт пользователя. Права токена: `bot`, `payments` (по умолчанию только у `hub`), `admin` (`ADMIN_TOKEN_<NAME>`);
  переопределяются `SERVICE_SCOPES_<NAME>`. Подробности — `docs/hub-design.md` и раздел «Хаб» в README.
* Вход пользователя с сайта (Telegram Login / initData) — только заглушка `auth/web.rs`.

### API → боты
* Доменные события хаба: outbox → воркер → стримы `events.hub` и `events.billing` (минимум один раз, дедупликация по `event_id`);
  каталог тем — в README, «Каталог событий».
* Тестовые адресные события: Redis Streams, один stream `events` (`EVENTS_STREAM`), `MAXLEN ~ 10000`.
* Поля записи: `target` (имя бота или `*`), `type`, `payload` (JSON-строка).
* Отдельная consumer group на бота: `bot-<name>`. Бот создаёт группу сам (`XGROUP CREATE … $ MKSTREAM`),
  читает `XREADGROUP`, события не для него подтверждает без обработки. При старте один раз
  дочитывает свои pending-события.
* Тестовое событие: `POST /v1/events/test {"target":"<bot>"}` → `make test-event bot=<name>`.

### Эндпоинты API
| Метод | Путь | Доступ | Назначение |
|---|---|---|---|
| GET | `/health` | открыт | liveness: процесс жив |
| GET | `/ready` | открыт | готовность: Postgres и Redis, 503 при деградации (по нему healthcheck api) |
| GET | `/openapi.json` | открыт | спецификация |
| GET | `/v1/ping` | service token | сквозная проверка бот → API; пользователь не нужен |
| POST | `/v1/events/test` | service token | тестовое событие в Redis Stream |
| * | `/v1/me…`, `/v1/bots…`, `/v1/plans` | bot (+ `X-On-Behalf-Of`) | профиль, настройки, лимиты, рефералы, реестр ботов, тарифы |
| * | `/v1/payments…` | payments | счета, pre-checkout, платёж, возврат, автопродление |
| * | `/v1/admin…` | admin | выдача и отзыв подписок, карточка пользователя |

Полный список — `contracts/openapi.yaml`.

`/v1/events/test` — временный эндпоинт для проверки цепочки.

## 4. Данные

Миграции sqlx (`api/migrations`, вшиваются в бинарник, применяются при старте api). Подробно — `db/README.md`.
Отдельная схема Postgres на домен: `hub` (ядро: пользователи, identities, боты, настройки, outbox, аудит, `ensure_user`),
`billing` (единая подписка: тарифы, фичи, подписки, платежи, счётчики, view `v_user_plan` / `v_user_features`),
`catalog` (тайтлы, названия с `pg_trgm`), `diary` (первый модуль). Каждый новый бот — своя схема и миграция.

Принципы: bigint identity, статусы `text` + `CHECK` (без `enum`), `timestamptz`, `updated_at` + `hub.touch_updated_at()`;
лимиты проверяет API, БД защищает только целостность; view биллинга читаются только с фильтром по `user_id`.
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
| Telegram-библиотека `go-telegram/bot` v1.31 | современный API, чистый long polling, `WithServerURL` позволяет тестировать с фейковым Telegram |
| oapi-codegen v2.9.0 как `tool` в отдельном модуле `deploy/codegen` | закреплённая версия с checksum, не засоряет модули ботов; понимает OpenAPI 3.1 от utoipa |
| Go 1.26 везде | требование oapi-codegen v2.9; один toolchain на репозиторий |
| Имена схем не совпадают с `<Operation>Response` | иначе oapi-codegen генерирует конфликтующие типы (`HealthStatus`, `Pong`, `TestEventAccepted`) |
| Образы без `apk`/`apt` в финальной стадии | меньше поверхность и зависимость от сети при сборке |
| healthcheck без curl | `api healthcheck`, `worker healthcheck` (heartbeat-файл), `bot -healthcheck` |
| Группа создаётся с `$` | новый бот не получает историю чужих событий |
| Токены сервисов читаются из env api при старте | новый бот → перезапуск api (`docker compose up -d api bot-x`) |
| Redis URL с паролем у ботов | нужен консьюмеру Streams; к БД доступа у ботов нет |
| **Postgres 18 (`postgres:18-alpine`) — версия зафиксирована владельцем** | см. раздел «Решение: версия Postgres» ниже. Внешние ТЗ и промпты, где написано 16 или 19, версию не меняют |
| `public.users` из `0001` удалена миграцией `0002`, `/v1/ping` идёт через `hub.ensure_user` | не держать две таблицы пользователей |
| `billing.features.bot_code` → `hub.bots` RESTRICT, а не CASCADE | иначе удаление бота молча снесло бы лимиты, исключения и счётчики |
| Проверка локали БД в миграции `catalog` | в локали `C` триграммы кириллицы пустые, поиск молча ломается |
| `ensure_user` на advisory-блокировке | один пользователь при параллельных первых заходах, без осиротевших `users` |
| Хаб: один payload счёта с HMAC, платёж идемпотентен по `(provider, charge_id)`, платёж с аномалией сохраняется без доступа | деньги списаны — их нельзя потерять из виду; повторная доставка апдейта ничего не дублирует |
| Хаб: события — по доменным стримам, at-least-once | консьюмеру биллинга не нужен поток регистраций; новый бот добавляет свой домен без правок воркера |
| Хаб: бот — единственный, кому доступны платежи (`payments`) | обычный бот не может ни создать счёт, ни записать платёж |
| Награда за приглашение выключена по умолчанию | условия утверждает владелец |
| Дневник: каталог Shikimori — через GraphQL, REST только для ника и списка пользователя | GraphQL отдаёт страницу с деталями одним запросом (поиск, обход и импорт дешевле на порядок); схема не документирована — поля проверены живыми запросами |
| Боты — «одна страница» (`libs/go/spa`) | один живой экран на чат, правится на месте; команды и текст пользователя убираются |
| Дневник: единый предикат видимости тайтлов (`visible!`) | 18+, скрытые и непроверенные тайтлы не могут появиться ни в одном ответе |
| Дневник: лимит записей — счётчик в одной транзакции с данными | виден в тарифе хаба, не расходится с данными |
| `make test` = все тесты на настоящих Postgres и Redis | интеграционные тесты API и worker — часть приёмки; быстрый вариант без Docker — `make test-unit` |

## Решение: версия Postgres

**Postgres 18, образ `postgres:18-alpine`.** Решение владельца от 2026-11-26. Меняется только с его явного согласия:
ТЗ и промпты других исполнителей (в том числе те, где написано 16 или 19) версию не меняют, при расхождении считаем верным это решение.

Почему именно 18:

* схема не использует ничего новее 16; 24 теста схемы зелёные на 16.16, 18.7 и 19.0, то есть выбор определяется не совместимостью, а сроком жизни;
* **18.7**: семь патч-релизов, год в эксплуатации; поддержка проекта — до ноября 2030 (политика 5 лет с релиза). У 16 поддержка кончается в ноябре 2028,
  то есть принудительный апгрейд на живых данных через два года; 19.0 — первый релиз без истории патчей, managed-хостинги и инструменты отстают от свежего мажора;
* в образах 18+ каталог данных лежит в каталоге с номером версии (`/var/lib/postgresql/18/docker`), том монтируется на уровень выше: проще будущий `pg_upgrade`.

Как версия закреплена: `docker-compose.yml` (`postgres` и `backup`), `deploy/scripts/test-db.sh` (по умолчанию), CI (сервис `postgres`);
`deploy/scripts/check-pg-version.sh` (в `make lint` и CI) падает, если тег в этих файлах разошёлся. Проверить другую версию можно разово:
`PG_IMAGE=postgres:16-alpine make test-db`. Смена версии — отдельное решение: правится скрипт-страж, SPECS и этот раздел.
Возможный выход, если хостинг ограничит версию: вернуть 16 (SQL совместим, нужно перемонтировать том на `/var/lib/postgresql/data`).

## 8. Критерии приёмки и статус

| № | Критерий | Статус |
|---|---|---|
| 1 | `make up` поднимает всё, healthcheck зелёные | выполнено: 11 сервисов healthy (postgres, redis, api, worker, 6 ботов, backup) |
| 2 | `/health`, `openapi.json`, `make gen` без ручных правок | выполнено: `make gen` не меняет закоммиченные `openapi.yaml` и клиент |
| 3 | Бот на `/start` отвечает «pong», вызов API виден в логах | логика покрыта unit-тестом с фейковым Telegram (проверяет заголовки и ответ); вызов API виден в логах api и бота; с реальным токеном BotFather не проверялось |
| 4 | Событие в Redis Stream доходит до нужного бота | выполнено (`make e2e`: каждый бот получает своё и не получает чужое) |
| 5 | Postgres и Redis недоступны снаружи | выполнено (`make e2e`: нет опубликованных портов, недоступны с хоста) |
| 6 | `make new-bot name=test` создаёт рабочего бота | выполнено: бот собран, healthy, получил событие; затем удалён |
| 7 | README: запуск, добавление бота, схема | выполнено |
| 8 | Хаб: `make up` с хабом, `make test` зелёный, e2e (права токенов, пользователь, outbox → Redis) | выполнено, см. журнал проверки |
| 9 | Хаб: полный платёжный цикл в тестовой среде Telegram | **вручную**: `docs/hub-telegram-test-checklist.md`; не проверялось |
| 10 | Дневник: `make up`, `make test` зелёные, e2e (поиск, запись, события в `events.diary`, 18+, импорт закрыт на Free) | выполнено, см. журнал проверки |
| 11 | Дневник: живой бот (постеры, живой прогресс импорта, реальный список Shikimori) | **вручную**: `docs/diary-telegram-checklist.md`; не проверялось |

## 9. Журнал проверки

Прогон 2026-11-26 (песочница с Docker 29, Compose 5.7):

* `docker compose build` и `up --wait` на пустых томах: все сервисы healthy; `make e2e` — всё зелёное (healthcheck,
  `/health`, `openapi.json`, 401 без токена, pong с токеном каждого бота, доставка события адресату и недоставка
  остальным, отсутствие опубликованных портов, отсутствие `DATABASE_URL` у ботов).
* Миграция применена (`_sqlx_migrations`, `users`), `/v1/ping` создаёт пользователя.
* Профиль `edge`: proxy healthy; `/health` → 200, `/openapi.json` и `/v1/ping` через proxy → 404.
* `make backup-now`: дамп `pg_dump -Fc` лёг в volume `backups`.
* `make new-bot name=test`: бот собран и запущен, e2e зелёный; тестовый бот затем удалён.
* `make lint test`: fmt, clippy `-D warnings`, `go vet`, тесты Rust и Go (включая интеграционный тест консьюмера с Redis).
* Graceful shutdown: api, worker и бот завершаются с кодом 0 и логом остановки меньше чем за секунду.

Прогон хаба 2026-11-26: `make lint`; `make test` (Rust: 12 unit + 1 contract + 30 схема + 21 API + 16 платежи + 10 worker на настоящих Postgres 18
и Redis; Go: все модули с `-race`, включая `redisconsumer` с настоящим Redis); `make gen` не меняет файлы; `make up` + `make e2e` зелёные (в том числе права
токенов на `/v1/payments` и `/v1/admin`, создание пользователя, выдача подписки и появление `subscription.activated` в `events.billing`); `make reset`.
В логах контейнеров секреты (`PAYMENT_PAYLOAD_SECRET`, токены, пароли) не встречаются.

Не проверено: `make dev` (hot reload) — dev-стадии не собирались и не запускались, проверен только `compose config`; GitHub Actions не запускались;
`/start` с настоящим Telegram.

Особенность песочницы: сборка шла с `network: host` и базовыми образами с CA прокси (файлы вне репозитория). В репозитории
для этого есть только `ARG RUST_IMAGE` и `ARG GO_IMAGE`.
