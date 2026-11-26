# BACKLOG

Формат: `[ ]` открыто, `[x]` сделано. Новые задачи добавляем сверху своего раздела.

## Сделано (этап «подготовка окружения»)

- [x] Монорепозиторий: `api/`, `bots/`, `libs/go/`, `deploy/`, `contracts/`
- [x] API на Rust: `/health`, `/openapi.json`, `/v1/ping`, `/v1/events/test`, миграции sqlx, graceful shutdown, JSON-логи
- [x] Авторизация `X-Service-Token` (токен на бота), `telegram_id` через `X-Telegram-Id`, заглушка веб-входа
- [x] Worker (пустой цикл + heartbeat healthcheck)
- [x] Шаблон Go-бота, общие библиотеки, генератор `make new-bot`
- [x] Боты-заглушки: announcer, subs, calendar, diary, whatanime, moderation
- [x] Redis Streams: публикация в API, консьюмер с группой на бота
- [x] Кодоген `make gen`: openapi.yaml → Go-клиент
- [x] docker-compose (core/edge, профиль `edge`), dev-режим (cargo-watch, air), бэкапы `pg_dump`
- [x] CI: fmt, clippy, test, go vet, проверка контракта, docker build + e2e
- [x] README, `.claude/SPECS.md`
- [x] Схема БД: `hub`, `billing`, `catalog`, `diary`, seed, тесты (`make test-db`), `db/README.md`

## Дальше — окружение

- [ ] Реальная проверка `/start → pong` с настоящими токенами BotFather (в e2e Telegram недоступен)
- [ ] e2e для `/start` с фейковым Telegram-сервером в compose (`TELEGRAM_API_URL` уже поддержан ботами)
- [ ] Ретрай pending-событий в консьюмере (`XAUTOCLAIM`) и dead-letter stream; сейчас упавшее событие ждёт рестарта бота
- [ ] Закрыть или спрятать за флагом `/v1/events/test` и запись пользователя в `/v1/ping` перед реальной эксплуатацией
- [ ] Hot-reload api: проверить `make dev` на чистой машине (первая сборка долгая)
- [ ] Dependabot/renovate для cargo, go modules, Docker-образов и GitHub Actions
- [ ] Метрики и алерты (Prometheus/Grafana или Loki) — по необходимости
- [ ] Проверить восстановление из бэкапа по README; вынос бэкапов за пределы хоста (S3/rsync)
- [ ] Закрепить образы по digest, когда определимся с политикой обновлений
- [ ] Ротация токенов сервисов без простоя (сейчас токены читаются при старте api)
- [ ] Решить, какие скиллы из `.skills/` подключать в `.claude/skills/`; для архитектуры — найти пакет под Rust/Go (сейчас примеры на Python)
- [ ] Закрепить версию modern-web-guidance, если понадобится `npx`-режим (сейчас в SKILL.md `@latest`)

## Дальше — БД

- [ ] Решения по ревью схемы (`db/REVIEW.md`): запрет удаления тарифа `free`, роли `migrator`/`app`/`backup` вместо суперпользователя, CHECK на код бота, индексы и хранение `audit_log`, `when (old.* is distinct from new.*)` у триггеров `updated_at`
- [ ] Решить до запуска заглушки из seed: лимит Free (300), цена Pro (299 Stars), период Pro (30 дней), импорт на Free (выключен) — список в `db/README.md`
- [ ] API: маппинг SQLSTATE `23503` и `23001` (RESTRICT, код зависит от версии Postgres), `23505`, `23514` в понятные ответы
- [ ] Воркер outbox: читать `where published_at is null ... for update skip locked`, не курсором по id (`db/README.md`)
- [ ] API: после `hub.ensure_user` проверять `users.status` (`deleted`/`blocked`)
- [ ] Фоновая задача удаления аккаунта (`status='deleted'` → `DELETE` после периода ожидания) и выбор периода
- [ ] Воркер: публикация `hub.outbox` в Redis Streams и очистка опубликованного
- [ ] Фоновый пересчёт `subscriptions.status` в `expired` (view и так считает по датам)
- [ ] Очистка/партиционирование `hub.audit_log`, `diary.events` при росте
- [ ] Ограничить число активных `diary.import_jobs` на пользователя (сейчас только индекс по активным)

## Дальше — продукт (вне текущего объёма)

- [ ] Боты «сейю», «манга», «VTuber», «японский» через `make new-bot`
- [ ] Клиент и парсинг Shikimori (`SHIKIMORI_BASE_URL`), кеш в Redis
- [ ] Бизнес-схема БД и миграции (подписки, дневник, календарь, модерация)
- [ ] Очередь отправки сообщений (Redis) и обработчики событий в `announcer`/`subs`
- [ ] Вход с сайта: Telegram Login / initData (`api/src/auth/web.rs`), публичные маршруты в Caddy
- [ ] Оплата
- [ ] Сайт
