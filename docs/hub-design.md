# Хаб экосистемы: заметка о проектировании

Хаб превращает схему БД в платформу: единый пользователь, единая подписка и лимиты, платежи Telegram Stars, события.
Состоит из трёх частей: (A) hub-домен в Rust API, (B) задачи воркера, (C) бот-хаб и общий middleware на Go.
Источник истины по таблицам и каскадам: [`db/README.md`](../db/README.md).

## 1. Эндпоинты

Все пути под `/v1`, кроме служебных. Авторизация: `X-Service-Token` (токен бота) и, для пользовательских эндпоинтов, `X-On-Behalf-Of`
(Telegram id). Права токена: `bot` (все боты), `payments` (только бот-хаб), `admin` (заготовка под админку). Нарушение = 403 `forbidden`.

| Группа | Эндпоинт | Scope |
|---|---|---|
| Служебные | `GET /health`, `GET /ready` (БД и Redis), `GET /openapi.json`, `GET /v1/ping` | — / bot |
| Профиль | `GET /v1/me`, `PATCH /v1/me` (часовой пояс, язык, имя), `PUT /v1/me/settings` (время дайджеста, тихие часы, уведомления) | bot |
| Связь с ботом | `POST /v1/me/bot-state` (`start`, `seen`, `blocked`, `unblocked`, `left`) | bot |
| Реестр ботов | `GET /v1/bots` (только видимые, `hub.bots.visible`; доступен и сессии сайта), `PUT /v1/bots/self` (бот сообщает свой username) | bot |
| Доступ и лимиты | `GET /v1/me/entitlements`, `GET /v1/me/features/{key}`, `POST /v1/me/usage/{key}` | bot |
| Рефералы | `GET /v1/me/referrals` (атрибуция идёт при создании пользователя, см. §4) | bot |
| Тарифы | `GET /v1/plans` | bot |
| Платежи | `POST /v1/payments/invoices`, `POST /v1/payments/pre-checkout`, `POST /v1/payments/successful`, `POST /v1/payments/refunds`, `GET /v1/payments/by-charge/{id}`, `GET /v1/payments/subscription`, `PUT /v1/payments/subscription/auto-renew` | payments |
| [Поддержка](support.md) | `POST /v1/support/messages`, `PUT /v1/support/topic`, `POST /v1/support/posts`, `POST /v1/support/answers`, `PUT /v1/support/topics/{topic_id}/status` | support |
| Админка | `GET /v1/admin/users/{telegram_id}`, `POST /v1/admin/users/{telegram_id}/subscriptions` (выдать), `DELETE /v1/admin/subscriptions/{id}` (отозвать) | admin |

Ошибки: `application/problem+json` с полями `type`, `title`, `status`, `code`, `detail`, `request_id`. Коды: `unauthorized`, `forbidden`,
`invalid_payload`, `not_found`, `feature_disabled` (403), `limit_exceeded` (429), `rate_limited` (429 + `Retry-After`), `conflict`,
`already_subscribed` (409), `payment_invalid` (422), `internal`. `X-Request-Id` сквозной: принимается от бота (если валиден) или генерируется,
возвращается в ответе и попадает в лог.

## 2. События

Событие пишется в `hub.outbox` в той же транзакции, что и изменение. Конверт одинаков для всех:
`{"id": "<uuid>", "v": 1, "topic": "subscription.activated", "ts": "<RFC3339>", "user_id": 42, "data": {...}}`.
`id` задаётся один раз при записи и не меняется при повторной публикации: консьюмер дедуплицирует по нему (at-least-once).
Конверт собирает SQL-функция `hub.emit_event`: один формат и для Rust, и для функций БД (создание пользователя пишет `user.created` атомарно).

Воркер публикует в **стримы по доменам**: `events.hub` (`user.*`, `referral.*`) и `events.billing` (`subscription.*`, `payment.*`);
имя стрима = `events.` + домен темы (неизвестный домен = его первый сегмент). Запись стрима: поля `event_id`, `v`, `topic`, `ts`, `user_id`, `data` (JSON).
Почему по доменам, а не один общий: консьюмеру биллинга не нужно читать поток регистраций, а новые боты добавляют свой домен без правок воркера.
Старый стрим `events` (адресные тестовые события) остаётся как есть.

## 3. Платёжный поток (Stars)

```mermaid
sequenceDiagram
    participant U as Пользователь
    participant H as Бот-хаб
    participant T as Telegram
    participant A as API
    participant D as Postgres

    U->>H: «Оформить Pro»
    H->>A: POST /payments/invoices {plan}
    A->>D: тариф, активные подписки
    A-->>H: цена, период, подписанный payload
    H->>T: createInvoiceLink (XTR, subscription_period)
    T-->>H: ссылка
    H-->>U: кнопка «Оплатить ⭐»
    U->>T: оплата
    T->>H: pre_checkout_query
    H->>A: POST /payments/pre-checkout
    A-->>H: ok / причина отказа
    H->>T: answerPreCheckoutQuery (до 10 с)
    T->>H: successful_payment
    H->>A: POST /payments/successful
    A->>D: одна транзакция: платёж + подписка + outbox
    A-->>H: подписка, duplicate=false/true
    H-->>U: «Pro активен до …»
    Note over A,D: воркер публикует outbox в events.billing
```

* **Payload** (лимит Telegram 128 байт): `v1.<s|o>.<user_id>.<plan>.<amount>.<exp>.<mac>`, MAC = HMAC-SHA256 (секрет в env), усечён до 128 бит.
  В нём пользователь, тариф, **цена на момент выставления**, тип (подписка/разовая), срок годности (по умолчанию 1 час).
* **pre-checkout**: подпись, срок, совпадение пользователя, активный тариф, `XTR`, сумма = сумме в payload = текущей цене. Исключение: документация
  не говорит, приходит ли pre-checkout на продление, и не говорит, с каким payload оно идёт. Поэтому устаревший payload подписки принимается,
  только если у пользователя есть автопродляемая подписка на этот тариф, а сумма равна подписанной.
* **Запись платежа**: идемпотентно по `(provider, provider_charge_id)` (`ON CONFLICT DO NOTHING`, затем чтение сохранённого результата).
  Первый платёж подписки (`is_first_recurring`) создаёт подписку и сохраняет её charge id; продление (`is_recurring` без `is_first_recurring`)
  находит подписку пользователя по тарифу и продлевает ту же строку до `subscription_expiration_date`. Разовые покупки создают новую строку, начало =
  конец уже активной подписки того же тарифа (оплаченное время не теряется).
* Платёж с неверной подписью или чужим пользователем **сохраняется с пометкой аномалии без выдачи доступа** (деньги списаны, их нельзя потерять
  из виду) и возвращает 422.

## 4. Принятые решения и отклонения

1. **Реферал при создании.** Миграция добавляет `hub.ensure_user_ex(..., referral_code)` → `(user_id, created)`: атрибуция срабатывает только в ветке
   создания, внутри той же блокировки; самореферал невозможен (у нового пользователя ещё нет кода). `hub.ensure_user` остался обёрткой. Код приходит
   в заголовке `X-Referral-Code` и учитывается только если запрос создал пользователя. Награда: конфиг `REFERRAL_REWARD_*`, по умолчанию выключена.
2. **Период лимита.** Колонка `billing.features.period` (`none`/`day`/`month`); граница периода считается в часовом поясе пользователя
   (`billing.current_period_start`). Потребление лимита одной SQL-операцией `INSERT … ON CONFLICT DO UPDATE … WHERE used + n <= limit`.
3. **Запас на продление.** `billing.renewal_grace()` = 1 час: у автопродляемых подписок доступ и статус `active` держатся ещё час после `ends_at`
   (представление `v_user_plan` и воркер используют одну функцию). Остальные подписки заканчиваются точно в срок.
4. **Ссылки на ботов.** Колонка `hub.bots.username`; бот сам сообщает username при старте (`PUT /v1/bots/self`), ссылка = `https://t.me/<username>`.
   Конфиг не нужен, ручной настройки нет, ссылка на хаб доступна всем ботам через реестр.
5. **Рейт-лимиты** на пользователя и на токен: фиксированное окно в Redis (общее для нескольких экземпляров API), при недоступном Redis пропускаем и логируем.
6. **Подписочные апдейты Telegram.** Документация описывает апдейт `subscription` (`canceled`, `active`, `failed`): бот-хаб переводит его в
   `PUT /v1/payments/subscription/auto-renew`. Возврат и отмена вызывают Telegram из бота-хаба, API только фиксирует результат.
7. **Что не документировано Telegram** (проверяется ручным чек-листом): payload при продлении, pre-checkout на продление, какой charge id принимает
   `editUserStarSubscription`. API отдаёт все известные charge id подписки, бот пробует от нового к старому.
8. Бот-хаб обязан поддерживать `/paysupport` и `/terms` (требование Telegram для платежей).
9. Миграция схемы одна, `0008_hub_domain.sql`; список изменений в README и итоговом отчёте.

### Внешний вид сайта (праздник, сезон, эффекты)

Один выбор на всех: таблица `hub.site_appearance` (одна строка, миграция 0029). Администратор меняет его `PUT /v1/admin/site/appearance` (scope `admin`; все три значения целиком, повтор безопасен; до и после пишутся в `hub.audit_log`, действие `site.appearance.put`), читает `GET /v1/admin/site/appearance`. Сайт читает `GET /v1/site/appearance` по сессии: `holiday` — `auto` (по календарю сайта), `off` или ключ праздника (`newyear`, `defender`, `women`, `victory`, `halloween`; список в `services/site.rs`, новый праздник добавляется там и в оформлении сайта), `season` — `auto` или принудительный сезон для всех, `fx` — разрешены ли сезонные эффекты. Личный выбор пользователя (тема, свой сезон, свои эффекты, праздничное оформление) хранится на его устройстве: он сильнее сезона администратора, но не сильнее запрета эффектов. Что и как рисует праздник, решает сайт; API хранит только выбор владельца. Интерфейса админки поверх ручки пока нет (ею пользуется владелец через curl).
