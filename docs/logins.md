# Способы входа: Telegram, Google, Discord

Решение владельца от 01.01.2027: войти на сайт можно не только через Telegram. Telegram остаётся связующим звеном с ботами. Код: `api/src/auth/oauth.rs` (сервисы), `api/src/routes/auth_oauth.rs` (ручки), `api/src/services/logins.rs` (привязка), `web/apps/site/src/features/login`.

## Как устроено

* У человека один аккаунт (`hub.users`) и несколько способов войти (`hub.identities`), не больше одного на сервис. Новый способ — новая строка, дневник и тариф не трогаются.
* Аккаунты не связываются сами, например по почте: чужая или неподтверждённая почта открыла бы чужой дневник. Человек привязывает способ из настроек, уже войдя.
* **Telegram не отвязывается.** Боты узнают человека по Telegram id, и без привязки бот при следующем сообщении завёл бы второй аккаунт. Последний способ входа тоже не отвязывается.
* У вошедшего через Google или Discord Telegram id в сессии нет. Поэтому ему недоступна админка, а вместо «Откройте бота» сайт предлагает привязать Telegram (`bot_reachable = not_linked`).
* Админка называет человека ключом `key`: это Telegram id, а без Telegram — минус `user_id` (`services::logins::by_admin_key`). Ручки `/v1/admin/users/{telegram_id}/…` принимают оба вида.
* У сервисов просим минимум: номер и имя, без почты. У Google берём имя без фамилии, потому что его видят друзья. Токены сервисов не хранятся.

## Ход входа

1. `GET /v1/auth/providers` — какие кнопки показать. Сервис включён, когда заданы оба его ключа и известен адрес сайта.
2. `POST /v1/auth/oauth/{provider}/start` `{language, link}` — адрес страницы сервиса. Метка уходит в cookie `__Host-oauth`. Секрет PKCE, сервис и аккаунт для привязки лежат в Redis 10 минут и читаются один раз.
3. Сервис возвращает на `/login.html?code=…&state=…`. Страница убирает их из адреса и шлёт в `POST /v1/auth/oauth/finish`.
4. API сверяет метку с cookie, меняет код на токен, спрашивает номер и заводит обычную сессию сайта либо привязывает сервис.

Отказ — `401 login_rejected` с причиной в `extra.reason`; список причин — в описании ручки. Telegram привязывает `POST /v1/auth/telegram/link` с теми же полями, что и вход.

## Ключи

Их создаёт владелец сайта. Адрес возврата у обоих сервисов один: `https://<домен сайта>/login.html`, где домен — тот же, что в `SITE_PUBLIC_URL` (или `SITE_ADDRESS`).

| Сервис | Где | Что вписать | Переменные |
|---|---|---|---|
| Google | [Google Cloud Console](https://console.cloud.google.com/auth/clients), клиент типа Web application | Authorized redirect URI; приложение перевести из Testing в Production | `OAUTH_GOOGLE_CLIENT_ID`, `OAUTH_GOOGLE_CLIENT_SECRET` |
| Discord | [Developer Portal](https://discord.com/developers/applications), раздел OAuth2 | Redirects | `OAUTH_DISCORD_CLIENT_ID`, `OAUTH_DISCORD_CLIENT_SECRET` |

Код и профиль API запрашивает у сервиса сам, поэтому с сервера должны открываться `oauth2.googleapis.com`, `openidconnect.googleapis.com` и `discord.com`.

**Reddit** не подключён: по сторонним обзорам, новые заявки на API он не принимает с 31.10.2026, а публичный API закрывает в марте 2027.

## Новый сервис

Вариант в `oauth::Provider` (адреса, права, разбор профиля), пара ключей в `OauthConfig`, `.env.example` и `docker-compose.yml`, новая миграция с `identities_provider_check`, название в `login.service` обоих словарей сайта и `make gen`.

## Осталось

* Слияние двух аккаунтов одного человека (старый через Telegram и новый через Google). Сейчас такая привязка отклоняется (`taken`).
* Уведомления о сериях без Telegram.
* Живая проверка с настоящими ключами: в тестах сервисы заменяет заглушка.
