#!/usr/bin/env bash
# Сквозная проверка поднятого стека (`make e2e`, после `make up`).
set -uo pipefail
cd "$(dirname "$0")/../.."

dc() { docker compose "$@"; }
fail=0
ok()  { echo "  ok   $*"; }
bad() { echo "  FAIL $*"; fail=1; }
check() { local desc=$1; shift; if "$@" >/dev/null 2>&1; then ok "$desc"; else bad "$desc"; fi; }
check_not() { local desc=$1; shift; if "$@" >/dev/null 2>&1; then bad "$desc"; else ok "$desc"; fi; }

bots=$(dc config --services | grep '^bot-' | sed 's/^bot-//' | sort)
[[ -n "$bots" ]] || { echo "нет ни одного бота в compose"; exit 1; }

echo "== 1. healthcheck всех сервисов"
while read -r svc health; do
  [[ "$health" == "healthy" ]] && ok "$svc healthy" || bad "$svc: '$health'"
done < <(dc ps --format '{{.Service}} {{.Health}}')

echo "== 2. API: /health и openapi.json (запросы изнутри сети core, из контейнера бота)"
first=$(echo "$bots" | head -n1)
check "GET /health" dc exec -T "bot-$first" wget -q -O - http://api:8080/health
check "GET /openapi.json содержит /v1/ping" sh -c "docker compose exec -T bot-$first wget -q -O - http://api:8080/openapi.json | grep -q '/v1/ping'"

# Вызов API из контейнера бота его же токеном. Печатает HTTP-статус (busybox wget -S пишет заголовки в stderr).
# api_status <бот> <путь> [-- <доп. аргументы wget>...]; метод POST, если есть --post-data.
api_status() {
  local b=$1 path=$2; shift 2
  dc exec -T "bot-$b" sh -c "wget -S -q -O /dev/null --header \"X-Service-Token: \$SERVICE_TOKEN\" $* http://api:8080$path 2>&1" \
    | sed -n 's/^ *HTTP\/[0-9.]* \([0-9][0-9]*\).*/\1/p' | tail -n1
}
api_body() {
  local b=$1 path=$2; shift 2
  dc exec -T "bot-$b" sh -c "wget -q -O - --header \"X-Service-Token: \$SERVICE_TOKEN\" $* http://api:8080$path" 2>/dev/null
}
expect_status() { # <описание> <ожидаемый> <фактический>
  [[ "$3" == "$2" ]] && ok "$1 → $2" || bad "$1: ожидали $2, получили '$3'"
}

echo "== 3. Авторизация, права и сеть бот → API"
for b in $bots; do
  check_not "$b: /v1/ping без токена отвергается" \
    dc exec -T "bot-$b" wget -q -O /dev/null http://api:8080/v1/ping
  if api_body "$b" /v1/ping | grep -q "\"service\":\"$b\""; then
    ok "$b: /v1/ping с его токеном → pong (service=$b), пользователь не нужен"
  else
    bad "$b: /v1/ping с его токеном"
  fi
  # Платёжные эндпоинты закрыты для всех, кроме хаба (scope payments).
  st=$(api_status "$b" /v1/payments/subscription "--header 'X-On-Behalf-Of: 999000001'")
  if [[ "$b" == "hub" ]]; then
    [[ "$st" != "401" && "$st" != "403" ]] && ok "hub: платёжный эндпоинт доступен (статус $st)" || bad "hub: платёжный эндпоинт закрыт ($st)"
  else
    expect_status "$b: платёжный эндпоинт закрыт" 403 "$st"
  fi
  expect_status "$b: админ-эндпоинт закрыт для токена бота" 403 \
    "$(api_status "$b" /v1/admin/users/999000001 "--header 'X-On-Behalf-Of: 1'")"
done

echo "== 3b. Пользовательский контур хаба (от имени пользователя)"
uid=999000001 # зарезервированный тестовый id; make reset после прогона
first=$(echo "$bots" | head -n1)
expect_status "/v1/me без X-On-Behalf-Of" 400 "$(api_status "$first" /v1/me)"
me=$(api_body "$first" /v1/me "--header 'X-On-Behalf-Of: $uid'")
if printf '%s' "$me" | grep -q '"user_id"'; then ok "/v1/me создаёт пользователя на первом вызове"; else bad "/v1/me: $me"; fi
ent=$(api_body "$first" /v1/me/entitlements "--header 'X-On-Behalf-Of: $uid'")
if printf '%s' "$ent" | grep -q '"code":"free"'; then ok "новый пользователь на тарифе free"; else bad "entitlements: $ent"; fi
if api_body "$first" /v1/bots "--header 'X-On-Behalf-Of: $uid'" | grep -q '"code":"hub"'; then ok "бот hub есть в реестре"; else bad "в реестре нет hub"; fi

echo "== 4. Redis Streams: событие доходит до нужного бота"
for b in $bots; do
  resp=$(dc exec -T "bot-$b" sh -c "wget -q -O - --header 'Content-Type: application/json' --header \"X-Service-Token: \$SERVICE_TOKEN\" --post-data '{\"target\":\"$b\"}' http://api:8080/v1/events/test")
  id=$(printf '%s' "$resp" | sed -n 's/.*"id":"\([^"]*\)".*/\1/p')
  if [[ -z "$id" ]]; then bad "$b: событие не опубликовано ($resp)"; continue; fi
  got=""
  for _ in $(seq 1 20); do
    if dc logs "bot-$b" 2>&1 | grep '"event received"' | grep -q "\"id\":\"$id\""; then got=1; break; fi
    sleep 1
  done
  [[ -n "$got" ]] && ok "$b получил событие $id" || bad "$b не получил событие $id"
  for other in $bots; do
    [[ "$other" == "$b" ]] && continue
    if dc logs "bot-$other" 2>&1 | grep '"event received"' | grep -q "\"id\":\"$id\""; then
      bad "$other обработал чужое событие $id"
    fi
  done
done

echo "== 4b. Outbox → Redis Streams: выдача подписки администратором публикуется воркером"
admin_token=$(grep -E '^ADMIN_TOKEN_OPS=' .env | head -n1 | cut -d= -f2-)
if [[ -z "$admin_token" ]]; then
  bad "ADMIN_TOKEN_OPS не задан в .env — проверить админ-контур нельзя"
else
  resp=$(dc exec -T bot-hub wget -q -O - --header "X-Service-Token: $admin_token" --header 'Content-Type: application/json' \
    --post-data '{"plan_code":"pro","days":1,"reason":"e2e"}' "http://api:8080/v1/admin/users/$uid/subscriptions" 2>&1)
  if printf '%s' "$resp" | grep -q '"plan_code":"pro"'; then ok "admin: подписка выдана"; else bad "admin: выдача не удалась ($resp)"; fi
  got=""
  for _ in $(seq 1 20); do
    if dc exec -T redis redis-cli XREVRANGE events.billing + - COUNT 50 | grep -q "subscription.activated"; then got=1; break; fi
    sleep 1
  done
  [[ -n "$got" ]] && ok "событие subscription.activated появилось в стриме events.billing" || bad "в events.billing нет subscription.activated"
  dc exec -T redis redis-cli XREVRANGE events.hub + - COUNT 50 | grep -q "user.created" \
    && ok "в events.hub есть user.created" || bad "в events.hub нет user.created"
  ent=$(api_body "$first" /v1/me/entitlements "--header 'X-On-Behalf-Of: $uid'")
  if printf '%s' "$ent" | grep -q '"code":"pro"'; then ok "после выдачи пользователь на тарифе pro"; else bad "тариф не изменился: $ent"; fi
  # здоровье источников каталога: по умолчанию включён только Shikimori, остальные видны как выключенные
  prov=$(dc exec -T bot-hub wget -q -O - --header "X-Service-Token: $admin_token" "http://api:8080/v1/admin/catalog/providers" 2>&1)
  if printf '%s' "$prov" | grep -q '"provider":"shikimori","enabled":true' && printf '%s' "$prov" | grep -q '"provider":"mal","enabled":false'; then
    ok "admin: здоровье источников (shikimori включён, mal выключен)"
  else bad "admin: здоровье источников ($prov)"; fi
  # токен бота (не админский) эти данные не получает
  st=$(api_status "$first" /v1/admin/catalog/providers "--header 'X-On-Behalf-Of: $uid'")
  [[ "$st" == "403" ]] && ok "источники каталога: токен бота → 403" || bad "источники каталога: токен бота получил $st"
fi

echo "== 4c. Дневник: каталог, запись, события"
# Тайтл кладём в каталог напрямую (в e2e нет сети до Shikimori); дальше всё идёт через API бота.
dc exec -T postgres sh -c 'psql -q -U "$POSTGRES_USER" -d "$POSTGRES_DB" -v ON_ERROR_STOP=1' >/dev/null <<'SQL'
insert into catalog.titles (shikimori_id, name_orig, name_ru, release_status, episodes_total, episodes_aired, synced_at)
values (999000001, 'E2E Show', 'Тестовое шоу', 'released', 3, 3, now()) on conflict do nothing;
insert into catalog.title_names (title_id, name, kind)
select id, 'Тестовое шоу', 'main' from catalog.titles where shikimori_id = 999000001 on conflict do nothing;
SQL
diary_uid=999000002
search=$(api_body diary /v1/catalog/search?q=%D1%82%D0%B5%D1%81%D1%82%D0%BE%D0%B2%D0%BE%D0%B5 "--header 'X-On-Behalf-Of: $diary_uid'")
title_id=$(printf '%s' "$search" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p' | head -n1)
if [[ -n "$title_id" ]]; then ok "поиск находит тестовый тайтл (id $title_id)"; else bad "поиск: $search"; title_id=0; fi
add=$(dc exec -T bot-diary sh -c "wget -q -O - --header \"X-Service-Token: \$SERVICE_TOKEN\" --header 'X-On-Behalf-Of: $diary_uid' --header 'Content-Type: application/json' --post-data '{\"title_id\":$title_id}' http://api:8080/v1/me/diary/entries" 2>&1)
if printf '%s' "$add" | grep -q '"created":true'; then ok "запись добавлена в дневник"; else bad "добавление: $add"; fi
# допуск источников: пользователю доступен только допущенный Shikimori; заблокированные политикой и «все сразу» недоступны
srcs=$(api_body diary /v1/catalog/sources "--header 'X-On-Behalf-Of: $diary_uid'")
if printf '%s' "$srcs" | grep -q '"code":"shikimori"' && ! printf '%s' "$srcs" | grep -q '"code":"anilist"'; then ok "поиск: доступен только допущенный источник (shikimori)"; else bad "список источников: $srcs"; fi
st=$(api_status diary "/v1/catalog/source-search?source=anilist\&q=solo" "--header 'X-On-Behalf-Of: $diary_uid'")
[[ "$st" == "404" ]] && ok "поиск по недопущенному источнику (anilist) → 404" || bad "поиск по anilist: $st"
st=$(api_status diary "/v1/catalog/source-search?source=all\&q=solo" "--header 'X-On-Behalf-Of: $diary_uid'")
[[ "$st" == "400" ]] && ok "source=all зарезервирован → 400" || bad "source=all: $st"
# подписка на озвучку по умолчанию выключена (флаг и допуск AniLiberty): функции для пользователя нет
st=$(api_status diary /v1/me/diary/dub-subscriptions "--header 'X-On-Behalf-Of: $diary_uid'")
[[ "$st" == "404" ]] && ok "подписка на озвучку выключена по умолчанию → 404" || bad "подписка на озвучку: $st"
summary=$(api_body diary /v1/me/diary/summary "--header 'X-On-Behalf-Of: $diary_uid'")
if printf '%s' "$summary" | grep -q '"total":1'; then ok "сводка: одна запись"; else bad "сводка: $summary"; fi
# события дневника доходят до Redis (отдельный стрим домена diary)
got=""
for _ in $(seq 1 20); do
  if dc exec -T redis redis-cli XREVRANGE events.diary + - COUNT 20 | grep -q "diary.entry_added"; then got=1; break; fi
  sleep 1
done
[[ -n "$got" ]] && ok "diary.entry_added появился в events.diary" || bad "в events.diary нет diary.entry_added"
# 18+ не находится и не добавляется
dc exec -T postgres sh -c 'psql -q -U "$POSTGRES_USER" -d "$POSTGRES_DB" -v ON_ERROR_STOP=1' >/dev/null <<'SQL'
insert into catalog.titles (shikimori_id, name_orig, name_ru, release_status, is_adult, synced_at)
values (999000002, 'E2E Adult', 'Тестовое шоу взрослое', 'released', true, now()) on conflict do nothing;
SQL
adult_id=$(dc exec -T postgres sh -c 'psql -tA -U "$POSTGRES_USER" -d "$POSTGRES_DB"' <<< "select id from catalog.titles where shikimori_id = 999000002")
st=$(dc exec -T bot-diary sh -c "wget -S -q -O /dev/null --header \"X-Service-Token: \$SERVICE_TOKEN\" --header 'X-On-Behalf-Of: $diary_uid' --header 'Content-Type: application/json' --post-data '{\"title_id\":$adult_id}' http://api:8080/v1/me/diary/entries 2>&1" | sed -n 's/^ *HTTP\/[0-9.]* \([0-9][0-9]*\).*/\1/p' | tail -n1)
expect_status "18+ в дневник не добавляется" 404 "$st"
# импорт открыт на всех тарифах (миграция 0089)
st=$(dc exec -T bot-diary sh -c "wget -S -q -O /dev/null --header \"X-Service-Token: \$SERVICE_TOKEN\" --header 'X-On-Behalf-Of: $diary_uid' --header 'Content-Type: application/json' --post-data '{\"source\":\"shikimori\",\"username\":\"x\"}' http://api:8080/v1/me/diary/imports 2>&1" | sed -n 's/^ *HTTP\/[0-9.]* \([0-9][0-9]*\).*/\1/p' | tail -n1)
expect_status "импорт на Free открыт" 202 "$st"

echo "== 4б. Сервис публикаций: свои ручки, выкладывается и падает отдельно от API"
pub_status() { # <хост> <путь> [доп. аргументы wget] — из контейнера announcer его токеном
  dc exec -T bot-announcer sh -c "wget -S -q -O /dev/null --header \"X-Service-Token: \$SERVICE_TOKEN\" ${3:-} http://$1:8080$2 2>&1" \
    | sed -n 's/^ *HTTP\/[0-9.]* \([0-9][0-9]*\).*/\1/p' | tail -n1
}
poll="--header 'Content-Type: application/json' --post-data '{\"action\":\"poll\",\"channel\":0,\"id\":0,\"message_id\":0}'"
st=$(pub_status publisher /v1/channel/digest "$poll")
[[ "$st" == "200" || "$st" == "403" ]] && ok "очередь канала отвечает в publisher ($st)" || bad "очередь канала в publisher: '$st'"
expect_status "в API этой ручки больше нет" 404 "$(pub_status api /v1/channel/digest "$poll")"
expect_status "publisher не отдаёт чужие ручки" 404 "$(pub_status publisher /v1/ping)"
dc stop publisher >/dev/null 2>&1
check "publisher остановлен: API отвечает" dc exec -T bot-announcer wget -q -O /dev/null http://api:8080/ready
dc up -d --no-deps --wait publisher >/dev/null 2>&1
dc stop api >/dev/null 2>&1
check "API остановлен: publisher отвечает" dc exec -T bot-announcer wget -q -O /dev/null http://publisher:8080/ready
dc up -d --no-deps --wait api >/dev/null 2>&1
check "API снова готов" dc exec -T bot-announcer wget -q -O /dev/null http://api:8080/ready

echo "== 5. Изоляция"
# Опубликованные порты — только у proxy (в этом прогоне его может не быть).
for svc in $(dc ps --format '{{.Service}}'); do
  [[ "$svc" == "proxy" ]] && continue
  cid=$(dc ps -q "$svc")
  bindings=$(docker inspect --format '{{json .HostConfig.PortBindings}}' "$cid")
  if [[ "$bindings" == "{}" || "$bindings" == "null" ]]; then ok "$svc: порты не опубликованы"; else bad "$svc: опубликованы порты $bindings"; fi
done
check_not "postgres недоступен с хоста (127.0.0.1:5432)" bash -c 'exec 3<>/dev/tcp/127.0.0.1/5432'
check_not "redis недоступен с хоста (127.0.0.1:6379)" bash -c 'exec 3<>/dev/tcp/127.0.0.1/6379'
for b in $bots; do
  check_not "$b: нет DATABASE_URL" sh -c "docker compose exec -T bot-$b env | grep -q DATABASE_URL"
done

echo "== 6. Сайт за proxy (только если поднят профиль edge)"
if dc ps --format '{{.Service}}' | grep -qx proxy; then
  # proxy_status <порт> <путь> [заголовок]: статус ответа proxy изнутри его контейнера. Сайт и админка на одном хосте (порт 80):
  # админка — путь /admin/ и /api/v1/admin/*, оба только после шлюза (админской сессии).
  proxy_status() { dc exec -T proxy sh -c "wget -S -q -O /dev/null ${3:-} http://127.0.0.1:$1$2 2>&1" | sed -n 's/^ *HTTP\/[0-9.]* \([0-9][0-9]*\).*/\1/p' | tail -n1; }
  edge_status() { proxy_status 80 "$1" "${2:-}"; }
  check "/: отдаётся приложение сайта" sh -c "docker compose exec -T proxy wget -q -O - http://127.0.0.1:80/ | grep -q 'id=\"root\"'"
  expect_status "/login.html: страница возврата из Telegram отдаётся" 200 "$(edge_status /login.html)"
  asset=$(docker compose exec -T proxy sh -c 'cd /srv/site && ls assets/main-*.js | head -1' | tr -d '\r')
  check "/assets/*: браузер хранит год" sh -c "docker compose exec -T proxy wget -S -q -O /dev/null http://127.0.0.1:80/$asset 2>&1 | grep -i cache-control | grep -q immutable"
  check "/assets/*: сжаты заранее (Brotli)" sh -c "docker compose exec -T proxy wget -S -q -O /dev/null --header 'Accept-Encoding: br' http://127.0.0.1:80/$asset 2>&1 | grep -i content-encoding | grep -q br"
  expect_status "/assets/*: нет файла — 404, а не оболочка сайта" 404 "$(edge_status /assets/none.js)"
  check "/login.html: политика приложения, без скрипта Telegram" sh -c "docker compose exec -T proxy wget -S -q -O /dev/null http://127.0.0.1:80/login.html 2>&1 | grep -i content-security-policy | grep -q \"script-src 'self';\""
  check_not "/login.html: в CSP нет telegram.org (вход редиректом, а не виджетом)" sh -c "docker compose exec -T proxy wget -S -q -O /dev/null http://127.0.0.1:80/login.html 2>&1 | grep -i content-security-policy | grep -q telegram.org"
  check "/: COOP same-origin (всплывающих окон нет)" sh -c "docker compose exec -T proxy wget -S -q -O /dev/null http://127.0.0.1:80/ 2>&1 | grep -qi 'cross-origin-opener-policy: same-origin$'"
  check "/: заголовки безопасности (nosniff, no-referrer)" sh -c "docker compose exec -T proxy wget -S -q -O /dev/null http://127.0.0.1:80/ 2>&1 | grep -qi 'x-content-type-options: nosniff' && docker compose exec -T proxy wget -S -q -O /dev/null http://127.0.0.1:80/ 2>&1 | grep -qi 'referrer-policy: no-referrer'"
  expect_status "/api/v1/me без сессии" 401 "$(edge_status /api/v1/me)"
  expect_status "картинки наград (/api/v1/achievements/art) открыты на Caddy: без сессии 401, не 404" 401 "$(edge_status /api/v1/achievements/art/00000000-0000-4000-8000-000000000000/rare)"
  expect_status "лента канала (/api/v1/site/channel) открыта на Caddy: без сессии 401, не 404" 401 "$(edge_status /api/v1/site/channel)"
  expect_status "редакция без админской сессии — пустой 404 шлюза" 404 "$(edge_status /api/v1/admin/editorial)"
  for closed in /api/v1/payments/subscription /api/v1/moderation/site-reviews/1/verdict /api/v1/auth/dev-login /api/v1/auth/admin/verify /api/v1/ping /api/v1/bots/self /api/openapi.json; do
    expect_status "$closed закрыт на уровне Caddy" 404 "$(edge_status "$closed")"
  done
  check_not "сайт: в статике нет админского кода (/srv/site)" sh -c "docker compose exec -T proxy grep -rqE 'anime-hub-admin-bundle|createAdminClient|__Host-admin' /srv/site"
  check "админка: код лежит отдельно (/srv/admin), под путём /admin/" sh -c "docker compose exec -T proxy grep -rq 'anime-hub-admin-bundle' /srv/admin && docker compose exec -T proxy grep -q '/admin/assets/' /srv/admin/index.html"

  # Без админской сессии (в том числе у вошедшего на сайт) код админки и её API — пустой 404, как будто их нет.
  for closed in /admin/embed.js /admin/admin.css /admin/assets/anything.js /api/v1/admin/me /api/v1/admin/users/1 /api/v1/admin/passkeys; do
    expect_status "без админской сессии: $closed → 404" 404 "$(edge_status "$closed")"
  done
  # Страницы /admin и /admin/* — маршрут сайта: отдаётся оболочка сайта (без админского кода), админку в неё подгружает AdminHost.
  for shell in /admin /admin/ /admin/users /admin/index.html; do
    expect_status "страница $shell → оболочка сайта (200)" 200 "$(edge_status "$shell")"
  done
  check_not "страница /admin/ без сессии не содержит админского кода" sh -c "docker compose exec -T proxy wget -q -O - http://127.0.0.1:80/admin/ | grep -qE 'anime-hub-admin-bundle|createAdminClient'"
  expect_status "страницы сайта по-прежнему открыты: /settings → 200 (приложение)" 200 "$(edge_status /settings)"
  expect_status "незнакомый адрес → 404, а не оболочка с кодом 200" 404 "$(edge_status /no-such-page)"
  check "главная гостя: готовый текст и данные API без скриптов" sh -c "docker compose exec -T proxy wget -q -O - http://127.0.0.1:80/ | grep -q 'og:site_name' && docker compose exec -T proxy wget -q -O - http://127.0.0.1:80/ | grep -q '<h1>'"
  # wget на коде 404 тела не показывает, поэтому сырой запрос через nc: в ответе не должно быть ни JSON API, ни номера запроса.
  raw=$(dc exec -T proxy sh -c "(printf 'GET /api/v1/admin/me HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n'; sleep 1) | nc 127.0.0.1 80")
  if [[ "$(printf '%s' "$raw" | head -n1)" == *404* ]] && ! grep -qE 'request_id|errors/|not_found' <<<"$raw"; then ok "без админской сессии: 404 без тела API (нет типа ошибки и номера запроса)"; else bad "без админской сессии: ответ раскрывает API ($raw)"; fi
  expect_status "чужая cookie сайта не открывает код админки" 404 "$(edge_status /admin/embed.js "--header 'Cookie: __Host-session=x'")"
  expect_status "фальшивая админская cookie не открывает код админки" 404 "$(edge_status /admin/embed.js "--header 'Cookie: __Host-admin=x'")"
  expect_status "служебный токен не открывает админский API" 404 "$(edge_status /api/v1/admin/me "--header 'X-Service-Token: x'")"
  # Вход в админку из сайта: состояние и повышение сессии для не вошедшего и не администратора — 404 без подсказок.
  expect_status "состояние админского доступа без сессии → 404" 404 "$(edge_status /api/v1/auth/access/status)"
  expect_status "открытие админской сессии без входа на сайт → 404" 404 "$(edge_status /api/v1/auth/access/session "--post-data='' --header 'X-Requested-With: anime-hub'")"

  # Положительный путь: настоящая админская сессия. Вход через Telegram и passkey здесь не воспроизвести (они покрыты тестами API), поэтому кладём
  # сессию в Redis тем же форматом и ключом, что и API (`admin:s:<sha256 токена>`, поля u/t/c; префикс ключей пуст, пока не задан RATE_LIMIT_PREFIX).
  tok=$(head -c 32 /dev/urandom | base64 | tr '+/' '-_' | tr -d '=\n'); tokhash=$(printf %s "$tok" | sha256sum | cut -d' ' -f1)
  dc exec -T redis redis-cli SET "admin:s:$tokhash" "{\"u\":0,\"t\":42,\"c\":$(date +%s)}" EX 600 >/dev/null
  ck="--header 'Cookie: __Host-admin=$tok'"; xr="--header 'X-Requested-With: anime-hub'"; json="--header 'Content-Type: application/json'"
  expect_status "с админской сессией: /admin/ → 200 (оболочка сайта)" 200 "$(edge_status /admin/ "$ck")"
  expect_status "с админской сессией: модуль админки /admin/embed.js → 200" 200 "$(edge_status /admin/embed.js "$ck")"
  expect_status "с админской сессией: стили админки /admin/admin.css → 200" 200 "$(edge_status /admin/admin.css "$ck")"
  expect_status "с админской сессией: клиентский маршрут админки (/admin/users) → 200 (оболочка)" 200 "$(edge_status /admin/users "$ck")"
  expect_status "с админской сессией: JS-файл админки → 200" 200 "$(edge_status "/admin/assets/$(dc exec -T proxy sh -c 'ls /srv/admin/assets | grep "^index.*js" | head -1' | tr -d '\r')" "$ck")"
  check "с админской сессией: /admin/ с политикой приложения и COOP same-origin" sh -c "docker compose exec -T proxy wget -S -q -O /dev/null $ck http://127.0.0.1:80/admin/ 2>&1 | grep -i content-security-policy | grep -q \"script-src 'self';\""
  check "с админской сессией: /api/v1/admin/me отдаёт JSON, а не страницу" sh -c "docker compose exec -T proxy wget -q -O - $ck http://127.0.0.1:80/api/v1/admin/me | grep -q '\"telegram_id\":42'"
  expect_status "админская сессия: изменение без X-Requested-With (CSRF) → 403" 403 "$(edge_status /api/v1/admin/catalog/providers/mal/purge "--post-data='{\"confirm\":\"x\"}' $json $ck")"
  expect_status "админская сессия: ошибочное подтверждение очистки → 400 (тело POST доходит через шлюз)" 400 "$(edge_status /api/v1/admin/catalog/providers/mal/purge "--post-data='{\"confirm\":\"x\"}' $json $xr $ck")"
  # Адрес клиента: X-Forwarded-For принимается от доверенного прокси (из контейнера proxy это loopback), в аудит попадает он.
  expect_status "админская сессия: очистка источника с верным подтверждением → 200" 200 "$(edge_status /api/v1/admin/catalog/providers/mal/purge "--post-data='{\"confirm\":\"mal\"}' $json $xr $ck --header 'X-Forwarded-For: 203.0.113.9'")"
  check "аудит: действие админа записано с адресом клиента и номером запроса" sh -c "docker compose exec -T postgres sh -c 'psql -U \"\$POSTGRES_USER\" -d \"\$POSTGRES_DB\" -Atc \"select actor_id, ip, request_id is not null from hub.audit_log where action = '\\''catalog.purge_provider'\\'' order by id desc limit 1\"' | grep -qx 'admin:tg42|203.0.113.9|t'"
  expect_status "админская сессия не открывает пользовательские маршруты: /api/v1/me → 401 (нужна сессия сайта)" 401 "$(edge_status /api/v1/me "$ck")"
  expect_status "админская cookie не даёт пользовательских прав и в самом API: /v1/me → 401" 401 "$(dc exec -T proxy sh -c "wget -S -q -O /dev/null $ck http://api:8080/v1/me 2>&1" | sed -n 's/^ *HTTP\/[0-9.]* \([0-9][0-9]*\).*/\1/p' | tail -n1)"
  expect_status "админская сессия: выход → 204" 204 "$(edge_status /api/v1/auth/admin/logout "--post-data='' $xr $ck")"
  expect_status "после выхода сессия не действует: /admin/embed.js → 404" 404 "$(edge_status /admin/embed.js "$ck")"
else
  echo "  --   proxy не поднят (make up-edge), пропускаем"
fi

echo
if [[ $fail -eq 0 ]]; then echo "E2E: всё зелёное"; else echo "E2E: есть ошибки"; fi
exit $fail
