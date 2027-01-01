# Neksa

Монорепозиторий Telegram-ботов вокруг аниме: Rust API + воркер, Go-боты, Postgres, Redis.
Окружение поднимается одной командой. Готов **хаб** — общая основа экосистемы: единые пользователи, тарифы и лимиты,
оплата Telegram Stars, приглашения, события для ботов и бот-хаб (меню, тариф, настройки). Готов первый модуль —
**«Дневник просмотра»**: каталог аниме с синхронизацией из источников (Shikimori, AniList, MyAnimeList, AniLiberty, Annict — любые из них или ни один) и поиском, записи со статусами и прогрессом,
статистика, импорт списка (Shikimori, Kitsu, YummyAnime, файл MAL XML) и бот. Остальные боты (календарь, сейю и т. д.) пока заглушки, отвечают `pong`.
Устройство хаба — [`docs/hub-design.md`](docs/hub-design.md), дневника — [`docs/diary-design.md`](docs/diary-design.md).
[Истории и достижения](docs/stories.md) · [Передача пилота достижений](docs/achievements-handoff.md) · [Голосовой ввод](docs/voice-input.md) · [Команды дневника](docs/voice-commands.md) · [Запуск TinyASR](docs/voice-input.md#запуск-и-откат)

```
anime-hub/
├── contracts/openapi.yaml   # генерируется из Rust — источник истины
├── api/                     # Rust: axum, sqlx; бинарники api, worker, openapi; крейты в crates/ (в т. ч. publisher)
├── asr/                     # TinyASR для голосового ввода, опциональный профиль speech
├── bots/
│   ├── _template/           # шаблон Go-бота (с общим middleware хаба)
│   ├── hub/                 # бот-хаб: меню, тариф, Pro, друзья, настройки, платежи
│   ├── diary/               # бот «Дневник просмотра»: поиск, списки, карточка, статистика, импорт
│   └── announcer/ subs/ calendar/ whatanime/ moderation/
├── web/                     # React: apps/site, apps/admin, общие packages (web/README.md)
├── libs/go/                 # config, logger, health, redisconsumer, apiclient (кодоген + обёртка Hub),
│                            # botrun (запуск бота), botmw (общий middleware), events (конверт и дедупликация),
│                            # i18n, emoji, forum, spa, mascots, digestcover (обложки канала)
├── db/README.md             # схема БД: описание, диаграмма, каскады, правила для новых ботов
├── docs/                    # hub-design.md, diary-design.md (устройство), *-checklist.md (ручная проверка в живом Telegram)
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
| `make up-asr` | поднять [распознавание речи](docs/voice-input.md#запуск-и-откат) (профиль `speech`); включается отдельно в админке |
| `docker compose --profile stubs up -d --build` | поднять ещё и ботов-заглушек (`calendar`, `subs`, `whatanime`); по умолчанию они не запускаются |
| `make dev` | dev-режим с hot reload (cargo-watch, air); api на `localhost:8080` |
| `make down` / `make reset` | остановить / остановить и удалить тома |
| `make logs s=api` | логи сервиса (без `s` — всех) |
| `make gen` | `openapi.yaml` из Rust → Go-клиент в `libs/go/apiclient` |
| `make new-bot name=xxx [visible=yes] [title="Название"]` | новый бот из шаблона; `visible=yes` — показывать на сайте и в боте-хабе, иначе скрыт |
| `make test-event bot=xxx` | тестовое событие в Redis Stream для бота |
| `make e2e` | сквозная проверка поднятого стека |
| `make test-db` | тесты схемы БД (временный Postgres в Docker или свой `DATABASE_URL`) |
| `make db-up` / `db-migrate` / `db-reset` / `db-psql` | только Postgres (dev, на `127.0.0.1`) / миграции через sqlx-cli / пересоздать БД / psql |
| `make backup-now` | дамп Postgres прямо сейчас |
| `make lint` | fmt, clippy, go vet, версия Postgres |
| `make test` | **все** тесты: Rust (в т. ч. API, платежи и worker на настоящих Postgres и Redis) и Go. Нужен Docker либо `DATABASE_URL` + `TEST_REDIS_URL` |
| `make test-unit` | быстрые тесты без Docker (интеграционный тест `redisconsumer` пропускается без `TEST_REDIS_URL`) |

## Схема взаимодействия

Проект развёртывания — [один домен через пул мостов и доработки оркестратора](docs/dns-pool-design.md).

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
  пользователя. Права токена — scope `bot` / `payments` / `admin` / `moderation` / `support` (см. «Хаб»). Сайт ходит в тот же API без сервисного
  токена: пользователь входит виджетом Telegram Login (бот хаба, `BOT_HUB_TOKEN`), получает серверную сессию
  (cookie `__Host-session`), Caddy пропускает к API только публичные маршруты под `/api` (`docs/web-design.md`, §6.4а).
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

Проект для обсуждения — [Telegram-канал, виртуальная редакция и модерация публикаций](docs/channel-editorial-design.md).

**Что это.** Единая основа для всех ботов: аккаунт пользователя (по Telegram id), профиль и настройки
(часовой пояс, язык, время дайджеста, тихие часы, уведомления), состояние пары «пользователь × бот»
(блокировка бота), реестр ботов, приглашения, тарифы с лимитами и фичами, подписка Telegram Stars,
события для остальных ботов. Бизнес-правила (лимиты, расчёт тарифа, платежи) живут в API; бот и БД их не дублируют.

### Авторизация и права

| Заголовок | Назначение |
|---|---|
| `X-Service-Token` | токен сервиса. `SERVICE_TOKEN_<NAME>` — бот (scope `bot`), у хаба дополнительно `payments` и `support` ([поддержка](docs/support.md)); `ADMIN_TOKEN_<NAME>` — только `admin`; у бота `moderation` дополнительно `moderation` (вердикты по сайтам). Свои права токену можно задать `SERVICE_SCOPES_<NAME>=bot,payments` |
| `X-On-Behalf-Of` | Telegram id пользователя, от имени которого действует бот. Первый вызов создаёт пользователя |
| `X-Request-Id` | сквозной идентификатор; если не передан, API создаёт его сам. Возвращается в ответе и попадает в логи |

Платёжные эндпоинты (`/v1/payments/*`) доступны только токену со scope `payments` (бот-хаб); обычный бот получает 403.
Админские (`/v1/admin/*`) — только `admin`. Ошибки — `application/problem+json` с машинным `code`:
`unauthorized`, `forbidden`, `invalid_payload`, `not_found`, `conflict`, `already_subscribed`, `feature_disabled`,
`limit_exceeded` (в `extra` — `feature`, `limit`, `used`), `rate_limited` (+ `Retry-After`), `payment_invalid`, `internal`.
Лимиты запросов: `RATE_LIMIT_TOKEN_PER_MIN` на токен, `RATE_LIMIT_USER_PER_MIN` на пользователя через ботов и `RATE_LIMIT_WEB_PER_MIN` на пользователя через сайт (у сайта свой счётчик).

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
Бот отвечает только в личке: апдейты из групп middleware отбрасывает, пользователя по ним не заводит. Боту, который работает в группе
(модерация, канал), нужен `Groups: true` в `botmw.Config`.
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
Шаблон — `bots/_template`; `make sync-bots` обновляет общую часть в заглушках (кроме ботов из `bots/.custom`: у них свой код; бот со своими файлами вне списка останавливает скрипт).

### Каталог событий

Воркер переносит записи `hub.outbox` в Redis Streams **минимум один раз** (стрим домена — первый сегмент темы: `diary.*` → `events.diary`): после сбоя событие может прийти повторно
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
| `events.diary` | `diary.entry_added` | запись добавлена (вручную или импортом) | `entry_id`, `title_id`, `status`, `progress`, `rating`, `source` (`api` или `import`), `provider` (источник данных, если запись добавлена из результата поиска по источнику) |
| `events.diary` | `diary.entry_updated` | изменилось хотя бы одно поле записи; повтор той же операции события не даёт | те же поля (итоговые значения) и `changes`: у изменённых полей `{from, to}`, у заметки `true` (текст заметки не передаётся) |
| `events.diary` | `diary.entry_completed` | запись перешла в «Просмотрено» (ровно одно событие на переход; импорт его не шлёт) | поля записи и `finished_at` |
| `events.diary` | `diary.entry_removed` | запись убрана из дневника | `entry_id`, `title_id`, `status`, `progress` |
| `events.diary` | `diary.dub_released` | вышла серия с русской озвучкой у тайтла, на который подписан пользователь (за флагом `DUB_SUBSCRIPTIONS_ENABLED`) | `title_id`, `name`, `episode`, `at`, `chat_id`, `lang`, `kind`, `provider` |
| `events.diary` | `diary.friend_notice` | адресное уведомление о дружбе: приглашение принято или другу прислали тайтл (воркер `friends`, с учётом выключателя, статуса бота и тихих часов) | `kind` (`invite_accepted`, `share_received`), `ref_id`, `friend` (имя как у друзей), `title_id`, `title`, `chat_id`, `lang`, `tz` |
| `events.moderation` | `moderation.site_review` | в чьей-то ссылке «где смотрел» появился сайт, которого ещё не проверяли (одно событие на сайт; без адресата и без сведений о пользователе) | `site_id`, `host`, `sample_url` |
| `events.moderation` | `moderation.csp_violation` | браузер сообщил о новом нарушении CSP сайта (сводка по сигнатуре, не больше 20 в час; без сведений о пользователе) | `directive`, `blocked`, `section`, `source`, `sample` |
| `events.friends` | `friends.invite_created` / `friends.invite_revoked` | приглашение создано / отозвано (код не передаётся) | `invite_id` |
| `events.friends` | `friends.link_created` / `friends.link_removed` | дружба создана / снята (в том числе блокировкой) | `link_id` |
| `events.friends` | `friends.blocked` / `friends.unblocked` | пользователь заблокировал / разблокировал другого (без имён) | — (в конверте `user_id`) |
| `events.friends` | `friends.visibility_changed` | владелец сменил уровень видимости для друга (`null` — «как у всех») | `link_id`, `level` |
| `events.friends` | `friends.share_sent` / `friends.share_accepted` / `friends.share_declined` | тайтл отправлен другу / принят / отклонён (без текста и имён) | `share_id`, `title_id` (у `share_sent`) |

Уважайте тихие часы пользователя и `notifications_enabled` из `GET /v1/me`, когда по событию пишете человеку.

## Дневник просмотра

Первый модуль на хабе. Правила живут в сервисном слое API (`api/src/services/{catalog,diary,providers}`), бот ходит только в API
и в Redis (своё состояние диалога и кеш), в базу не ходит. Пользователи, тариф и лимиты — через хаб. Подробности и диаграммы —
[`docs/diary-design.md`](docs/diary-design.md); ручная проверка в живом Telegram — [`docs/diary-telegram-checklist.md`](docs/diary-telegram-checklist.md).

**Что умеет**

| Область | Как устроено |
|---|---|
| Каталог | воркер обновляет онгоинги и анонсы (число вышедших серий, время следующей), страницами подтягивает популярное; запись идемпотентна. Поиск локальный, триграммный: терпит опечатки, регистр и `ё/е`, ранжирует по похожести и популярности; если результатов мало, один раз спрашивает включённые источники параллельно (жёсткий потолок по времени, недоступность не ломает поиск) |
| 18+ | `is_adult` решает одно место (`catalog/merge.rs`) консервативно: тайтл скрыт, если так считает **хотя бы один** источник (рейтинг `rx`, флаги `isAdult` и `nsfw`, жанры Hentai, Erotica, Yaoi, Yuri, Doujinshi); «18+» в экосистеме означает только хентай, поэтому флаг `R18_PLUS` у AniLiberty голосом не считается (его ставят и этти, и насилию); такие, а также скрытые и непроверенные тайтлы исключены **во всех SQL-запросах** одним предикатом (`visible!` в `services/mod.rs`): их нет в поиске, карточках, списках, статистике, дневнике и импорте. `r_plus` по умолчанию виден (`CATALOG_HIDE_R_PLUS=true` скрывает) |
| Записи | статусы, прогресс «на какую серию дошёл», оценка 1–10, заметка до 1000 символов. Изменения — абсолютные значения (повтор безопасен), записи блокируются на время изменения. Правила: потолок прогресса, `planned → watching` при первом прогрессе, автозавершение на последней серии, ручное «Просмотрено» ставит максимум |
| Лимит | `diary.max_entries` из данных тарифа; тратится и освобождается в той же транзакции, что и запись. Превышение — `limit_exceeded`, бот показывает «Купить Pro» |
| Статистика | тайтлы по статусам, серии, примерное время (всегда помечено как оценка), средняя оценка, распределение оценок, любимые жанры; «за всё время» и «за год» (по журналу) |
| Импорт | из публичного списка Shikimori, AniList или MyAnimeList по нику (какие из них включены — по конфигурации), по флагу тарифа `diary.import`; задача создаётся сразу, воркер доделывает; возобновляем после падения без дублей; не перезаписывает записи, пропускает 18+, останавливается на лимите тарифа |
| Источники | общий лимитер на API и воркер (Redis) с запасом ниже реальных порогов, пауза после 429 (`Retry-After`), повторы с отступом, выключатель, здоровье источников; подробности — раздел ниже |

**Эндпоинты** (`X-Service-Token` бота и `X-On-Behalf-Of`; полный список — `contracts/openapi.yaml`):

| Эндпоинт | Назначение |
|---|---|
| `GET /v1/catalog/search?q=&limit=&offset=` | поиск тайтлов |
| `GET /v1/catalog/titles/{id}` | карточка тайтла и запись пользователя одним запросом |
| `GET /v1/me/diary/summary` | счётчики по статусам и остаток лимита |
| `GET/POST /v1/me/diary/entries` | список (курсорная пагинация, фильтр, сортировка) и создание |
| `GET/PATCH/DELETE /v1/me/diary/entries/{title_id}` | чтение, изменение абсолютными значениями, удаление |
| `GET /v1/me/diary/stats?period=all\|year\|month` | статистика |
| `GET /v1/me/diary/groups` | тот же список, сгруппированный по франшизам: франшиза с 2+ записями пользователя — одна строка (`franchise`), остальные — записи (`entry`) |
| `GET /v1/me/diary/franchises/{id}` | экран франшизы: все видимые тайтлы каталога в порядке выхода с отметками дневника (`titles`), записи пользователя (`entries`) |
| `POST /v1/me/diary/franchises/from-source` | добавить состав франшизы, найденной в поиске по источнику (`source`, `external_id`, `status`, `main_only`) |
| `POST /v1/me/diary/franchises/{id}/add-all` | добавить в дневник весь состав франшизы (состав берётся у источника; лимит тарифа проверяется на каждом тайтле: `limit_reached`) |
| `GET/PUT /v1/me/diary/settings` | флаги модуля; `group_franchises` (по умолчанию да), `main_story_only` (во франшизах только основная история) и `preferred_source` (источник названий, постера и описания) |
| `POST /v1/me/diary/imports`, `GET …/imports/{id}`, `GET …/imports/active` | импорт и его прогресс |

**Подписка на русскую озвучку** (за флагом `DUB_SUBSCRIPTIONS_ENABLED`, по умолчанию выключена; нужен допущенный AniLiberty): `GET/PUT/DELETE /v1/me/diary/dub-subscriptions[/{title_id}]`,
в карточке тайтла — `dub_subscription_available` и `dub_subscribed`, в боте — переключатель в карточке и `/dub`. Уведомление приходит, когда серия вышла: идемпотентно, с учётом часового пояса, тихих часов и статуса бота, через очередь с ограничением скорости.
Лимит подписок — фича тарифа `diary.dub_subscriptions` (значения-заглушки: Free 3, Pro 50). Подробности — [`docs/multisource-search-design.md`](docs/multisource-search-design.md).

**Бот «Дневник»** (`bots/diary`): один «живой» экран, который правится, а не пересылается; меню, поиск, списки (8 на странице), карточка с постером
и шкалой прогресса, смена статуса, оценка, заметка, статистика, настройки, импорт с живым прогрессом. `callback_data` до 64 байт без состояния, кнопки несут
целевое значение («поставить 15 серию»), поэтому двойной тап и повторная доставка безопасны. Состояние диалога (ждём поиск, заметку, ник) — в Redis на 10 минут.
Постер уходит по URL; если Telegram его не принял, показывается текстовая карточка, а `file_id` удачных постеров кешируется. Ссылок «где смотреть» в боте нет.

**Навигация бота.** Внизу любого экрана, кроме главного меню, всегда один и тот же ряд «← Назад · 🏠 Меню»: его добавляет `withNav` (`bots/diary/nav.go`), экраны сами эти кнопки не рисуют.
Бот помнит адрес текущего экрана и стек предыдущих (Redis, глубина 20); «Назад» (`bk`) снимает верх стека и повторяет тот адрес, поэтому возврат ведёт именно на предыдущий экран с актуальными данными. Кнопки, которые правят данные на месте (серия, оценка, переключатели), стек не двигают.
Токен «откуда пришли» в `callback_data` карточек остаётся только для действий, после которых сам экран исчезает (удаление записи) и для листания соседних карточек франшизы. Экран перерисовывается правкой сообщения; пауза правки (`libs/go/spa/rich.go`) включается лишь после 3 неудач подряд и на 5 минут.

**Страницы внутри франшизы.** Нажатие на «N / M» (состав франшизы из поиска, карточка записи дневника, экран франшизы) разворачивает клавиатуру с номерами страниц: до 10 в строке, до 5 строк; при большем числе страниц снизу ряд стрелок и переход по блокам по 50 (1–50, 51–100 …). Сборка — `bots/diary/page_grid.go`, предел 10×10 закреплён тестом.

**Источник данных тайтла.** Источник названия, постера, описания и оценки ★ можно выбрать для конкретного тайтла (в карточке — «Изм.» у подписи источника; таблица `diary.title_source_prefs`, миграция `0022`). Он перекрывает общий выбор в настройках; тайтл, добавленный из поиска другого источника, закрепляется за ним сам. Если у выбранного источника записи ещё нет, API сам находит её (по названию и перекрёстным id); для франшизы бот спрашивает, перепривязать ли и остальные тайтлы (до 12 за вызов).

**Уведомления.** `/notify` — единое окно: тайтлы, на которые включены уведомления о выходе серий и озвучки, переход в карточку и быстрая отписка; настройки времени — Pro. Окно — таблица «тайтл · серии · озвучка» с эмодзи-выключателями (столбец озвучки и легенда про неё появляются, только если подписки на озвучку включены флагом `DUB_SUBSCRIPTIONS_ENABLED`); меню тайтла — таблица «что включено» и выключатели с цветом включённого. Дизайн — [`docs/notify-design.md`](docs/notify-design.md).

**Ссылка для просмотра.** У записи дневника можно сохранить ссылку, где человек смотрит тайтл (`GET/PUT/DELETE /v1/me/diary/entries/{title_id}/link`, таблицы `diary.watch_links` и `diary.watch_sites`, миграция `0024`). В карточке ссылка — кнопка между рядом серий и заметкой, рядом «Изм.» (изменить или удалить); пока ссылки нет, в ряду «Оценить / Добавить заметку» стоит «Добавить ссылку». Ссылка сохраняется сразу, проверка не мешает; адрес приводится к `http(s)` с доменным именем (не IP, не `localhost`, без логина и нестандартного порта). Друзьям ссылка не показывается, как и заметка. Сайт проверяют админы чата модерации: первая ссылка на новый хост (без `www.`) даёт событие `moderation.site_review`, вердикт один на сайт и действует для всех ссылок на него; при отклонении ссылки на этот сайт у всех молча удаляются (записи дневника остаются), а сайт остаётся в чёрном списке: попытка добавить ссылку на него даёт `409` (`site_rejected`), бот отвечает «сайт не прошёл проверку модераторов» и ждёт другую ссылку.

**Проверка сайтов (`bot-moderation`).** Создайте супергруппу, включите в ней топики («Темы»), добавьте бота админом с правом управлять темами и пропишите id группы в `MODERATION_CHAT_ID` (обычно `-100…`), затем перезапустите бота. Бот сам создаёт в группе топик «Проверка сайтов» (`MODERATION_TOPIC_NAME`), запоминает его в Redis и присылает туда сообщение с сайтом, примером ссылки и двумя кнопками «Одобрить» / «Отклонить». Нажатие принимается только от админов группы (`getChatMember`); вердикт уходит в API (`POST /v1/moderation/site-reviews/{id}/verdict`, scope `moderation`), а сообщение переписывается на итог с именем админа и временем, кнопки исчезают. Первый вердикт окончательный: опоздавшему админу бот покажет действующее решение. Топик удалили — бот создаст новый, закрыли — откроет. Пока `MODERATION_CHAT_ID` не задан, события ждут в стриме и обрабатываются после настройки и перезапуска бота.

**Эмодзи.** В текстах и подписях кнопок пишем шорткоды `:имя:` (словарь `emoji.Names` в `libs/go/emoji`), не символы. Библиотека подставляет обычный эмодзи или, если боту доступны премиум-эмодзи, эмодзи набора `tgiosicons` (`DIARY_EMOJI_SET`): в Rich-тексте — `<tg-emoji>`, в кнопке — иконка кнопки. Набор читается через `getStickerSet` и кешируется в Redis, сбой набора оставляет обычные символы. Для набора по умолчанию часть имён закреплена за конкретными эмодзи по присланным владельцем спискам (`libs/go/emoji/pinned.go`, данные — `sets_data.go`): акценты (подтверждение, оценка, поиск, настройки, озвучка, выход серии) берутся из анимированного набора `tgmacicons` (138 шт.), строки и кнопки — из статичного `tgiosicons` (399 шт.); имена без закрепления ищутся в наборе по символу. Закреплённые алиасы работают, когда основной набор загружен. Переключатели «включено/выключено» (`:toggle_on:`, `:toggle_off:`) берутся из другого набора, Beigeaesthetic (`emoji.ExtraSets`); для имени можно задать запасные символы поиска в наборе (`emoji.Alternatives`). Бот хаб и `libs/go/botmw` пока на обычных символах.

**Друзья.** Приглашения по коду, видимость дневника по уровням, рекомендации тайтлов — [`docs/friends-design.md`](docs/friends-design.md). Экран друга — таблица «что видно кому» (у каждой строки свой эмодзи), выбранный уровень видимости подсвечен цветом, «Удалить из друзей» и «Заблокировать» красные; приём рекомендаций показывает эмодзи-переключатель. Дневник друга — тот же экран, что и свой (вкладки статусов со счётчиками, таблица, страницы), только без жанров и сортировки. Имя друга — его имя в Telegram (бот передаёт его в `bot-state`), если он не задал своё; никнейм не показывается. Если имени ещё нет, бот сам спрашивает его у Telegram (`getChat`) и записывает через API. Экран «Настройки показа» задаёт общий уровень для всех друзей и общий приём рекомендаций; уровень для конкретного друга главнее общего, кнопка «Как у всех» его снимает.

**Тесты.** `make test` гоняет интеграционные тесты на настоящих Postgres и Redis (источники замоканы локальным HTTP-сервером; реальной сети в тестах нет):
`api/tests/{catalog,catalog_admin,ingest,providers,import_sources,diary,diary_stats,diary_import}.rs`, юнит-тесты правил и экранов, тесты бота на заглушках. Замер производительности на ~100 тыс. записей —
`cargo test --features db-tests --test it diary_perf:: -- --ignored --nocapture`.

## Источники метаданных каталога

Каталог не привязан к одному источнику. Поддерживаются пять: **Shikimori**, **AniList**, **MyAnimeList** (официальный API v2), **AniLiberty** (AniLibria, API v1), **Annict** (REST v1, нужен токен, есть английские названия и id MAL, но нет флага 18+: запись показывается только после проверки по id MAL);
любое подмножество, в том числе пустое (`CATALOG_PROVIDERS=none` — каталог живёт на сохранённых данных). По умолчанию включён только Shikimori:
остальные включаются после того, как владелец принял условия их использования (что именно и почему — [`docs/providers-research.md`](docs/providers-research.md),
раздел «Решения владельца»). Архитектура, модель данных, правила сопоставления и слияния, план миграции и восстановления —
[`docs/catalog-providers-design.md`](docs/catalog-providers-design.md); результат живой проверки источников — [`docs/providers-live-smoke.md`](docs/providers-live-smoke.md).

* **Модель.** Канонический тайтл (`catalog.titles`, его `id` и все ссылки на него не меняются), соответствия внешних id (`title_external_ids`), сырые записи
  источников (`source_records`: пересборка тайтла без сети), события выхода серий (`schedule_events`: `air_jp` — эфир в Японии, `dub_ru` — русская озвучка,
  с указанием источника), карантин (`quarantine`) и ручные решения (`match_overrides`). Откуда взято каждое значение — `titles.field_sources`.
* **Сопоставление.** Только по идентификаторам (перекрёстные id: MAL ↔ Shikimori ↔ AniList `idMal` ↔ AniLiberty). Совпадение названий **никогда** не склеивает
  тайтлы сам; спорное (конфликт id, неоднозначность, неизвестный тайтл у источника, который не может создавать тайтлы) уходит в карантин. Вручную: закрепить и
  разорвать соответствие.
* **Слияние.** Приоритеты по группам полей из конфигурации (`CATALOG_PRIORITY`, `CATALOG_PRIORITY_<ГРУППА>`); пустое значение не стирает имеющееся; значения выключенного
  источника в сборку не идут, а его голос «18+» сохраняется.
* **Лимиты.** Единый лимитер на источник в Redis для API и воркера; по умолчанию ниже реальных порогов (AniList 15/24 запросов в минуту при действующих 30, документация
  обещает 90; Shikimori 45/60 при 90 и т. д.), выше известных пределов конфигурация не принимается. 429 → пауза по `Retry-After`; воркер повторяет с отступом;
  выключатель размыкается после серии отказов; состояние видно в `GET /v1/admin/catalog/providers`, в логах и в счётчиках.
* **Ссылок «где смотреть» нет.** Потоковые адреса и торрент-ссылки не запрашиваются и не хранятся ни в каком виде; в карточке только нейтральные ссылки на страницы
  тайтла у источников (`CATALOG_LINK_PRIORITY`, `CATALOG_LINK_EXCLUDE`).
* **Админка (scope `admin`, без интерфейса):** `GET /v1/admin/catalog/providers`, `GET /v1/admin/catalog/quarantine`, `POST …/quarantine/{id}/ignore`,
  `POST /v1/admin/catalog/pins`, `POST /v1/admin/catalog/unlink`, `POST /v1/admin/catalog/providers/{code}/purge` (удалить всё, полученное от источника). Каждое
  изменение пишется в `hub.audit_log`.
* **Живой смоук** (вручную, не в CI): `make providers-smoke [OUT=файл.md]`. Настоящие запросы, отчёт с задержками и признаками дрейфа схемы; проверяет только допущенные источники.

**Допуск источников по политике.** У каждого источника есть статус (`<P>_STATUS`): `confirmed` (условия прочитаны и разрешают), `owner_accepted` (решение владельца), `needs_permission`, `forbidden`, `unknown`
(что прочитано и что решил владелец — [`docs/sources-policy.md`](docs/sources-policy.md)). Работают, синхронизируются и доступны пользователям **только `confirmed` и `owner_accepted`**: источник с любым другим статусом
заблокирован, даже если он есть в `CATALOG_PROVIDERS` (в `GET /v1/admin/catalog/providers` — `blocked_by_policy`). По умолчанию допущен один Shikimori. `CATALOG_ALLOW_UNCONFIRMED=true` — только для разработки.
Включение подтверждённого источника — статус в `.env`, без правки кода.

**Живой поиск по источникам** ([`docs/multisource-search-design.md`](docs/multisource-search-design.md)):
`GET /v1/catalog/sources` — допущенные источники (код, официальное название, возможности, атрибуция как данные, правила изображений) и источник по умолчанию;
`GET /v1/catalog/source-search?source=&q=&page=` — поиск для сайта и ботов: без `source` сначала каталог, а если там пусто, источник по умолчанию; с `source` — в выбранном источнике в реальном времени. Каталог он **не пополняет**: кеш только в Redis на `<P>_CACHE_TTL_SECS`, добавленное в дневник
сохраняется отдельным шагом. Ответ всегда единого формата с явным статусом (`ok`, `empty`, `unavailable`, `rate_limited`), признаком повтора, названием для показа на языке пользователя
(язык → ромадзи → оригинал), признаком «уже в дневнике» по идентификаторам (своим и перекрёстным), `can_add` с причиной отказа и `group_key` (франшиза у источников, которые её отдают; сейчас Shikimori; страница результатов приходит ещё и сгруппированной: `franchises`).
Поиск в Annict понимает только японские названия, поэтому для русского/английского запроса бот-API сначала берёт японское название у Shikimori (перекрёстный поиск, `docs/multisource-search-design.md`, раздел 8).
Один пользователь не множит обращения к чужим API: квоты `SOURCE_SEARCH_PER_USER_PER_MIN` (поиск) и `SOURCE_LOOKUP_PER_USER_PER_MIN` (запись тайтла, состав франшизы), кеш, объединение одинаковых одновременных запросов. 18+ скрывается осторожно, в том числе если источник флага не дал.
`source=all` зарезервирован.
Состав франшизы — `GET /v1/catalog/source-franchise?source=&external_id=&page=` (Shikimori, AniLiberty и Annict; сезоны, фильмы и спешлы в порядке выхода/просмотра; ничего не пишет в БД, кеш в Redis, одна квота на весь состав; 404 у источника без франшиз; 18+ скрыт). У AniLiberty и Annict в результатах поиска ключа франшизы нет, состав открывается по запросу (`franchises[].lookup`).
Карточка результата — `GET /v1/catalog/source-titles/{source}/{external_id}` (в БД не пишет), добавление — `POST /v1/me/diary/entries/from-source`: тайтл сопоставляется с каталогом по идентификаторам (дубля нет, даже если он добавлен из другого источника),
лимит тарифа проверяется до приёма, 18+ не добавляется, происхождение пишется в `title_external_ids.origin = diary_add` и в событие `diary.entry_added` (`provider`). Прежний запасной поиск, сохранявший найденное в каталог, по умолчанию выключен (`CATALOG_REMOTE_FILL`).
В боте «Дневник» состояние поиска (запрос, источник, страница по каждому источнику) лежит в Redis с коротким sid в `callback_data`; список источников бот берёт у API; экран поиска по источникам —
`bots/diary/search_view.go`: результаты — таблица Rich Message (запрос в шапке, варианты кнопками в ячейках), под ней страницы «◀ N ▶» (всегда три кнопки), затем разделитель и кнопки источников и режима «по тайтлам / по франшизам» внутри сообщения (они остаются и на экране ожидания). В режиме «по франшизам» строка — франшиза, она открывает состав.

Добавить пятый источник — реализовать `Provider` (`api/src/services/providers/`), указать пределы и возможности в `config.rs` и добавить фикстуры; остальной код
(сопоставление, слияние, синхронизация, поиск, импорт) возможностями провайдера управляется и не меняется.

## Добавить бота

```bash
make new-bot name=reminders visible=yes title="Напоминания"   # name: строчные латинские буквы и цифры; без visible=yes бот скрыт
```

Скрипт копирует `bots/_template`, подключает модуль в `go.work`, добавляет сервис `bot-reminders`
в оба compose-файла, токен сервиса — в окружение api, переменные `BOT_REMINDERS_TOKEN` и
`SERVICE_TOKEN_REMINDERS` — в `.env.example` и `.env`. Дальше:

```bash
# вписать реальный BOT_REMINDERS_TOKEN в .env, затем
docker compose up -d --build api bot-reminders
```

`api` перезапускается, потому что читает токены сервисов из окружения при старте.
Логику нового бота пишем в `bots/reminders/bot.go` (запуск и конфиг уже в `libs/go/botrun`). Заглушка уже подключена к хабу и показывает, как им пользоваться:
`/start` отвечает `pong` (после вызова `/v1/ping`), `/plan` показывает тариф и остатки лимитов, `/use <ключ>` тратит лимит
(при отказе — текст и кнопка «Купить Pro» в боте-хабе), `handleEvent` получает события API.

Запуск у всех ботов один — библиотека `libs/go/botrun`: общие переменные окружения (`BOT_NAME`, `BOT_TOKEN`, `API_URL`, `SERVICE_TOKEN`, `REDIS_URL`, `EVENTS_STREAM`, `HEALTH_ADDR`, `TELEGRAM_API_URL`, `TELEGRAM_TEST_ENV`),
`-healthcheck`, сигналы и остановка, клиент API, Telegram-клиент, консьюмеры Redis Stream и регистрация бота в хабе (`getMe` → API). `main.go` бота — одна строка `botrun.Main(build)`,
`build` собирает бота и возвращает `botrun.App` (опции Telegram-клиента, обработчик событий, дополнительные консьюмеры, фоновые задачи). Своих копий `main.go`/`config.go` у ботов нет:
поведение запуска правится в одном месте. Свои переменные бот читает в `build` (см. `configFrom` в `bots/diary/config.go` и `bots/hub/config.go`).
Дальше: slog в JSON, одна Telegram-библиотека на всех — [go-telegram/bot](https://github.com/go-telegram/bot).

## Конфигурация

Всё в `.env` (в git только `.env.example`):

| Переменная | Кому | Назначение |
|---|---|---|
| `POSTGRES_USER/PASSWORD/DB` | postgres, backup | доступ к базе |
| `DATABASE_URL` | **api, worker** | строка подключения |
| `REDIS_PASSWORD`, `REDIS_URL` | redis, api, worker, боты | Redis с паролем |
| `CATALOG_PROVIDERS` | api, worker | какие источники включены: `shikimori`, `anilist`, `mal`, `anilibria`; пусто — только Shikimori, `none` — ни одного |
| `<P>_BASE_URL`, `<P>_RPS`, `<P>_RPM_WORKER`, `<P>_RPM_API`, `<P>_TIMEOUT_SECS`, `<P>_BULK_CRAWL`, `<P>_CAN_CREATE` | api, worker | для каждого источника (`SHIKIMORI_`, `ANILIST_`, `MAL_`, `ANILIBRIA_`, `ANNICT_`): адрес, лимиты, таймаут, разрешён ли постраничный обход, может ли создавать тайтлы; значения по умолчанию и потолки — `.env.example` |
| `SHIKIMORI_APP_NAME`, `CATALOG_USER_AGENT` | api, worker | название приложения в User-Agent (требование Shikimori) и общий User-Agent |
| `ANNICT_TOKEN` | api, worker | токен Annict «только чтение» (**секрет**, нужен только при включении `annict`; в логи не попадает) |
| `MAL_CLIENT_ID` | api, worker | Client ID приложения MyAnimeList (**секрет**, нужен только при включении `mal`; в логи не попадает) |
| `<P>_STATUS`, `CATALOG_ALLOW_UNCONFIRMED` | api, worker | статус допуска источника (работают только `confirmed` и `owner_accepted`); `CATALOG_ALLOW_UNCONFIRMED` — только для разработки |
| `<P>_LIVE_SEARCH`, `<P>_STORE_ON_ADD`, `<P>_CACHE_TTL_SECS`, `<P>_IMAGES`, `<P>_ATTRIBUTION_TEXT/URL` | api | политика источника для живого поиска: можно ли пересылать запросы, сохранять при добавлении, срок кеша, изображения, атрибуция |
| `DUB_SUBSCRIPTIONS_ENABLED`, `DUB_NOTIFY_INTERVAL_SECS`, `DUB_NOTIFY_BATCH` | api, worker | подписка на выход русской озвучки (выключена по умолчанию), интервал и размер пачки рассылки |
| `SEARCH_DEFAULT_SOURCE`, `SOURCE_SEARCH_PER_USER_PER_MIN`, `SOURCE_LOOKUP_PER_USER_PER_MIN`, `CATALOG_REMOTE_FILL` | api | источник поиска по умолчанию, квота живых запросов на пользователя, прежний запасной поиск (выключен) |
| `CATALOG_PRIORITY`, `CATALOG_PRIORITY_<ГРУППА>` | api, worker | приоритет источников при слиянии, общий и по группам полей |
| `CATALOG_LINK_PRIORITY`, `CATALOG_LINK_EXCLUDE` | api | порядок и исключения нейтральных ссылок на тайтл |
| `PROVIDER_RETRIES`, `PROVIDER_API_TIMEOUT_SECS`, `PROVIDER_API_ATTEMPTS`, `PROVIDER_API_ATTEMPT_TIMEOUT_MS`, `PROVIDER_BREAKER_FAILURES/WINDOW_SECS/OPEN_SECS` | api, worker | повторы воркера, бюджет запроса, который ждёт человек (8 с), его число коротких попыток (3 по 2,5 с), выключатель источников |
| `CATALOG_*_INTERVAL_SECS`, `CATALOG_*_MAX_PAGES`, `CATALOG_*_PER_RUN` | worker | расписание и размеры пачек фоновых задач |
| `CATALOG_HIDE_R_PLUS` | api, worker | скрывать и тайтлы с рейтингом `r_plus` |
| `CATALOG_SYNC_ENABLED` | worker | `false` — воркер не ходит ни в один источник (оффлайн-стенд, CI) |
| `PAYMENT_PAYLOAD_SECRET` | **только api** | HMAC-секрет подписи счетов Stars (≥ 32 символов). Не публиковать, не менять без нужды |
| `BILLING_MODE`, `INVOICE_TTL_SECONDS` | api | `subscription` (по умолчанию) или `one_time`; срок жизни счёта |
| `REFERRAL_REWARD_ENABLED/PLAN/DAYS` | api | награда за приглашение: **выключена**, пока владелец не утвердит условия |
| `RATE_LIMIT_TOKEN_PER_MIN`, `RATE_LIMIT_USER_PER_MIN`, `RATE_LIMIT_WEB_PER_MIN` | api | лимиты запросов |
| `EVENTS_STREAM_PREFIX`, `OUTBOX_RETENTION_DAYS` | api, worker | префикс стримов событий; хранение опубликованных записей outbox |
| `ADMIN_TOKEN_<NAME>` | api | админский токен (scope `admin`) |
| `ACCOUNT_DELETION_ENABLED` | worker | заготовка удаления аккаунтов: выключена и ничего не удаляет |
| `HUB_ADMIN_IDS`, `HUB_SUPPORT_CONTACT`, `HUB_TERMS_URL` | `bot-hub` | администраторы с `/refund`, контакт по оплате (`/paysupport`), условия оплаты (`/terms`) |
| `HUB_RICH_MESSAGES`, `DIARY_RICH_MESSAGES` | `bot-hub`, `bot-diary` | экраны Rich Messages (Bot API 10.1+); `false` — обычные сообщения (запасной вариант) |
| `DIARY_PREMIUM_EMOJI`, `DIARY_EMOJI_SET` | `bot-diary` | премиум-эмодзи (нужен доступ бота) и имя набора (по умолчанию `tgiosicons`); `false` или сбой набора — обычные эмодзи |
| `MODERATION_CHAT_ID`, `MODERATION_TOPIC_NAME`, `MODERATION_EVENTS_STREAM` | `bot-moderation` | чат модерации сайтов (супергруппа с топиками), имя топика (по умолчанию «Проверка сайтов») и стрим событий (в compose — из `EVENTS_STREAM_PREFIX`); без чата проверки ждут в стриме |
| `DIARY_EVENTS_STREAM` | `bot-diary` | доменный стрим дневника (озвучка, друзья); в compose выставляется из `EVENTS_STREAM_PREFIX` |
| `TELEGRAM_TEST_ENV` | `bot-hub` | `true` — тестовая среда Telegram (ручная проверка оплаты без денег) |
| `NOTIFY_INTERVAL_SECS`, `NOTIFY_BATCH`, `NOTIFY_SYNC_PERIOD_HOURS`, `FRIENDS_INTERVAL_SECS`, `FRIENDS_BATCH` | worker | уведомления о выходе серий и о дружбе: интервал, размер пачки, период сбора расписания |
| `BOT_<NAME>_TOKEN` | `bot-<name>` | токен Telegram-бота |
| `SERVICE_TOKEN_<NAME>` | api и `bot-<name>` | токен бота для `X-Service-Token` |
| `SITE_ADDRESS` | proxy, api | адрес сайта для Caddy; домен из него — для ссылок в постах канала |
| `SITE_PUBLIC_URL` | api | публичный адрес сайта (`https://…`), если `SITE_ADDRESS` — порт за внешним прокси |
| `BOT_HUB_TOKEN` | `bot-hub` и api | токен бота хаба; API проверяет им подпись виджета входа на сайте и спрашивает у Telegram имя бота (`getMe`) |
| `TELEGRAM_API_URL` | api | адрес Bot API для `getMe` (пусто — `https://api.telegram.org`); нужен тестам и стендам |
| `WEB_DEV_LOGIN_TELEGRAM_ID` | api (только dev-compose) | включает `POST /v1/auth/dev-login` для локальной разработки интерфейса; в проде пусто |
| `BACKUP_CRON`, `BACKUP_KEEP_DAYS` | backup | расписание и срок хранения дампов |

## Dev-режим

`make dev` накладывает `docker-compose.dev.yml`: api и worker пересобираются через cargo-watch,
боты — через air, исходники монтируются в контейнеры. Первая сборка долгая (зависимости и cargo-watch
компилируются), поэтому у healthcheck большой `start_period`. api и worker делят один каталог сборки: общая
библиотека компилируется один раз.

## Сборка образа api

Зависимости собираются один раз (`cargo chef cook`), каталог `target` и реестр crates лежат в кеше BuildKit
(`--mount=type=cache` в `api/Dockerfile`), release инкрементальный: после правки пересобираются только изменённые
части нашего крейта. Кеш сбрасывает `docker builder prune` — тогда одна сборка снова полная. Тесты (`api/tests`)
в контекст сборки не входят. Профиль задаёт `API_CARGO_PROFILE` в `.env`: `release` (по умолчанию) или `fast`
(наш крейт с `opt-level = 1`, для частых выкладок).

## Крейты API

`api/` — Cargo workspace: приложение (`api/src`, крейт `anime-api`) и самостоятельные части в `api/crates/`:
`anime-core` (единый формат ошибок, SQL-предикаты общих правил — `visible!`, `tagged_in!`, тихие часы и др., статус записи
дневника, словарь тегов), `anime-recommend` (правила подбора: вкус, сходство, порядок, пул, офлайн-оценка, «с этим смотрят»;
страницы подбора с карточками каталога остались в приложении), `anime-tags` (разметка тегов моделью: промпт и разбор
ответа, живые и пакетные прогоны, ручной импорт, проверка владельцем, метрики), `anime-providers` (клиенты источников метаданных, лимитер и
выключатель в Redis), `anime-llm` (клиенты языковых моделей) и `anime-commands` (грамматика [команд дневника](docs/voice-commands.md)
и сравнение названий). Отдельно стоит `anime-publisher` — не часть API, а
свой сервис и образ: редакция рубрик и утренний дайджест ([docs/publisher.md](docs/publisher.md)).
Компилятор проверяет крейт целиком в один поток, поэтому чем меньше главный крейт, тем быстрее пересборка после правки;
в приложении они доступны под прежними путями (`services::providers`, `services::llm`, `services::recommend`, `services::tags`). Версии зависимостей —
в `[workspace.dependencies]` корневого `Cargo.toml`.

## Тесты Rust

Интеграционные тесты — один бинарник `it` (`api/tests/it/`, модуль на файл): библиотека линкуется один раз, а не по разу
на файл, а тесты разных файлов идут в общем пуле потоков. Часть тестов: `cargo test --features db-tests --test it friends::`.
`make test` и `make test-db` поднимают одноразовый Postgres и сначала применяют миграции к его `template1`
(`api/tests/template_db.rs`, только при `TEST_DB_TEMPLATE=1`): база каждого `#[sqlx::test]` копируется из шаблона
за ~0,1 с вместо прогона всех миграций. Тесты в основном ждут Postgres, поэтому потоков не меньше восьми
(`RUST_TEST_THREADS`). У зависимостей в тестовой сборке нет отладочной информации, у нашего крейта — только номера строк.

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

Бизнес-логика остальных ботов, сайт и вход с сайта, публичные списки дневника и уведомления о новых сериях (флаги только хранятся),
импорт из MyAnimeList, пересмотры, фактическое удаление аккаунтов. Остальные боты (сейю, манга, VTuber, японский) добавляются позже
через `make new-bot`.
